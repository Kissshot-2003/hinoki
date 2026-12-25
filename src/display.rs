//! Unified display list: SDF uber-quad + R8 glyph atlas instances.
//! Both the GPU pass and the headless CPU rasterizer consume the same `DisplayList`.

use std::collections::HashMap;
use std::rc::Rc;

use bytemuck::{Pod, Zeroable};
use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, Wrap,
};

use crate::model::{
    byte_to_char, char_len, char_to_byte, effective_sel, find, inner_bounds, layout, line_starts,
    scrollbar_geometry, ImeState, Node,
};

pub const KIND_ROUNDRECT: f32 = 0.0;
pub const KIND_LINE: f32 = 1.0;
pub const KIND_GLYPH: f32 = 2.0;
pub const KIND_COLOR_GLYPH: f32 = 3.0;
pub const KIND_IMAGE: f32 = 4.0;
/// Subpixel (RGB) coverage glyph: 3-channel coverage lives in the RGBA atlas,
/// blended per channel by the GPU (dual-source blend) or the CPU rasterizer.
pub const KIND_SUBPIXEL_GLYPH: f32 = 5.0;

pub const ATLAS_SIZE: u32 = 1024;

/// 80-byte GPU instance. Five vec4 slots, one draw call for the entire frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Prim {
    /// rect: x, y, w, h in logical pixels
    pub rect: [f32; 4],
    /// rgba color
    pub color: [f32; 4],
    /// radius, kind, border_width, unused
    pub params: [f32; 4],
    /// kind=line: x1, y1, thickness, 0 | kind=glyph: atlas_x, atlas_y, 0, 0
    pub seg: [f32; 4],
    /// glyph atlas uv: u0, v0, u1, v1
    pub uv: [f32; 4],
}

impl Prim {
    pub fn quad(x: f32, y: f32, w: f32, h: f32, radius: f32, color: [f32; 4]) -> Self {
        Self {
            rect: [x, y, w, h],
            color,
            params: [radius, KIND_ROUNDRECT, 0.0, 0.0],
            seg: [0.0; 4],
            uv: [0.0; 4],
        }
    }

    pub fn line(x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, color: [f32; 4]) -> Self {
        let pad = thickness * 0.5 + 2.0;
        let x = x0.min(x1) - pad;
        let y = y0.min(y1) - pad;
        let w = (x0 - x1).abs() + pad * 2.0;
        let h = (y0 - y1).abs() + pad * 2.0;
        Self {
            rect: [x, y, w, h],
            color,
            params: [0.0, KIND_LINE, x0, y0],
            seg: [x1, y1, thickness, 0.0],
            uv: [0.0; 4],
        }
    }
}

/// Glyph atlas with shelf allocation and persistent cross-frame glyph caching.
/// One channel for R8 masks, four for RGBA color glyphs (emoji).
pub struct Atlas {
    pub data: Vec<u8>,
    pub channels: u32,
    pub map: HashMap<CacheKey, (u32, u32, u32, u32)>,
    /// Image allocations keyed by path (share the RGBA atlas with color glyphs).
    image_map: HashMap<String, (u32, u32, u32, u32)>,
    cursor_x: u32,
    cursor_y: u32,
    row_h: u32,
    /// Texel region written since the last GPU upload: [x0, y0, x1, y1].
    dirty: Option<[u32; 4]>,
    /// Atlas ran out of space mid-frame; reset at the next frame boundary so
    /// prims already emitted this frame keep valid atlas coordinates.
    exhausted: bool,
    /// Bumped on every reset; cached glyph prims with an older generation are stale.
    pub generation: u64,
}

impl Atlas {
    pub fn new() -> Self {
        Self::with_channels(1)
    }

    /// RGBA atlas for color glyphs (emoji).
    pub fn new_rgba() -> Self {
        Self::with_channels(4)
    }

    fn with_channels(channels: u32) -> Self {
        // Unique generation per atlas instance: headless `render_png` creates
        // fresh atlases while the process-wide ShapeCache persists, so two
        // atlases both starting at 0 would make cached glyph prims look valid
        // and sample stale UVs (garbled glyphs on the 2nd+ headless render).
        static NEXT_ATLAS_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let generation = NEXT_ATLAS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            data: vec![0u8; (ATLAS_SIZE * ATLAS_SIZE * channels) as usize],
            channels,
            map: HashMap::new(),
            image_map: HashMap::new(),
            cursor_x: 1,
            cursor_y: 1,
            row_h: 0,
            dirty: None,
            exhausted: false,
            generation,
        }
    }

    fn mark_dirty(&mut self, x: u32, y: u32, w: u32, h: u32) {
        let (x1, y1) = ((x + w).min(ATLAS_SIZE), (y + h).min(ATLAS_SIZE));
        self.dirty = Some(match self.dirty {
            Some([dx0, dy0, dx1, dy1]) => [dx0.min(x), dy0.min(y), dx1.max(x1), dy1.max(y1)],
            None => [x, y, x1, y1],
        });
    }

    /// Take the pending upload region (x0, y0, x1, y1), if any.
    pub fn take_dirty(&mut self) -> Option<[u32; 4]> {
        self.dirty.take()
    }

    /// Reset a full atlas at a frame boundary (never mid-frame).
    pub fn begin_frame(&mut self) {
        if !self.exhausted {
            return;
        }
        self.data.fill(0);
        self.map.clear();
        self.image_map.clear();
        self.cursor_x = 1;
        self.cursor_y = 1;
        self.row_h = 0;
        self.exhausted = false;
        self.generation += 1;
        // Old texels must be cleared on the GPU too.
        self.dirty = Some([0, 0, ATLAS_SIZE, ATLAS_SIZE]);
    }

    /// Allocate a glyph mask and copy its pixels; returns (ax, ay, width, height).
    pub fn alloc(
        &mut self,
        key: CacheKey,
        w: u32,
        h: u32,
        pixels: &[u8],
    ) -> Option<(u32, u32, u32, u32)> {
        if let Some(hit) = self.map.get(&key) {
            return Some(*hit);
        }
        let rect = self.alloc_rect(w, h, pixels)?;
        self.map.insert(key, rect);
        Some(rect)
    }

    /// Allocate an decoded image (keyed by path) in this atlas; deduplicated.
    pub fn alloc_image(
        &mut self,
        key: &str,
        w: u32,
        h: u32,
        pixels: &[u8],
    ) -> Option<(u32, u32, u32, u32)> {
        if let Some(hit) = self.image_map.get(key) {
            return Some(*hit);
        }
        let rect = self.alloc_rect(w, h, pixels)?;
        self.image_map.insert(key.to_owned(), rect);
        Some(rect)
    }

    fn alloc_rect(&mut self, w: u32, h: u32, pixels: &[u8]) -> Option<(u32, u32, u32, u32)> {
        let row_bytes = (w * self.channels) as usize;
        if w == 0
            || h == 0
            || w + 2 > ATLAS_SIZE
            || h + 2 > ATLAS_SIZE
            || pixels.len() < row_bytes * h as usize
        {
            return None;
        }
        if self.exhausted {
            return None;
        }
        if self.cursor_x + w + 2 > ATLAS_SIZE {
            self.cursor_x = 1;
            self.cursor_y += self.row_h + 2;
            self.row_h = 0;
        }
        if self.cursor_y + h + 2 > ATLAS_SIZE {
            // Atlas full: defer the reset to begin_frame() (next frame repopulates).
            self.exhausted = true;
            return None;
        }
        let ax = self.cursor_x;
        let ay = self.cursor_y;
        let stride = ATLAS_SIZE as usize * self.channels as usize;
        for yy in 0..h as usize {
            let dst = (ay as usize + yy) * stride + ax as usize * self.channels as usize;
            let src = yy * row_bytes;
            self.data[dst..dst + row_bytes].copy_from_slice(&pixels[src..src + row_bytes]);
        }
        self.mark_dirty(ax, ay, w, h);
        self.cursor_x += w + 2;
        self.row_h = self.row_h.max(h);
        Some((ax, ay, w, h))
    }

    /// Decode a PNG once per process and cache the RGBA pixels (Arc: cache is global).
    fn load_image(path: &str) -> Option<std::sync::Arc<(Vec<u8>, u32, u32)>> {
        use std::sync::{Arc, Mutex, OnceLock};
        type ImagePixels = Arc<(Vec<u8>, u32, u32)>;
        static IMAGES: OnceLock<Mutex<HashMap<String, ImagePixels>>> = OnceLock::new();
        let cache = IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(hit) = cache.lock().unwrap().get(path) {
            return Some(hit.clone());
        }
        let decoded = decode_png_rgba(path)?;
        let rc = Arc::new(decoded);
        cache.lock().unwrap().insert(path.to_owned(), rc.clone());
        Some(rc)
    }

    /// Exact texel-aligned UVs; shelf padding prevents linear bleeding between glyphs.
    pub fn uv(&self, ax: u32, ay: u32, w: u32, h: u32) -> [f32; 4] {
        let s = ATLAS_SIZE as f32;
        [
            ax as f32 / s,
            ay as f32 / s,
            (ax + w) as f32 / s,
            (ay + h) as f32 / s,
        ]
    }
}

impl Default for Atlas {
    fn default() -> Self {
        Self::new()
    }
}

/// Decode an 8-bit PNG into RGBA8 pixels.
fn decode_png_rgba(path: &str) -> Option<(Vec<u8>, u32, u32)> {
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().ok()?;
    if reader.info().bit_depth != png::BitDepth::Eight {
        return None; // 16-bit PNGs unsupported
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Indexed => {
            let palette = reader.info().palette.as_ref()?;
            let trns = reader.info().trns.as_ref();
            buf.iter()
                .flat_map(|&i| {
                    let p = i as usize * 3;
                    let a = trns.and_then(|t| t.get(i as usize).copied()).unwrap_or(255);
                    [palette[p], palette[p + 1], palette[p + 2], a]
                })
                .collect()
        }
    };
    Some((rgba, info.width, info.height))
}

pub struct DisplayList {
    pub prims: Vec<Prim>,
    pub bg: [f32; 4],
}

/// Everything that influences shaped output. f32s are keyed by bit pattern.
/// Stored only on cache misses; lookups go through a borrowed `ShapeQuery`.
#[derive(Clone, PartialEq, Eq)]
struct ShapeKey {
    text: String,
    size: u32,
    line_h: u32,
    width: Option<u32>,
    height: Option<u32>,
    wrap_none: bool,
    /// Rich-text spans: (start, end, fg bits, bold).
    spans: Vec<(u32, u32, Option<[u32; 4]>, bool)>,
    /// Base color, only part of the key for rich text (baked into glyph colors).
    base_fg: [u32; 4],
    /// Shape path: plain `set_text` vs rich `set_rich_text` (bakes glyph colors).
    rich: bool,
}

/// Borrowed view of a cache query: hash and compare without allocating the
/// key (the old code cloned the label string on every lookup, every frame).
struct ShapeQuery<'a> {
    text: &'a str,
    size: u32,
    line_h: u32,
    width: Option<u32>,
    height: Option<u32>,
    wrap_none: bool,
    spans: &'a [crate::model::TextSpan],
    base_fg: [u32; 4],
    rich: bool,
}

impl ShapeQuery<'_> {
    fn hash64(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.text.hash(&mut h);
        self.size.hash(&mut h);
        self.line_h.hash(&mut h);
        self.width.hash(&mut h);
        self.height.hash(&mut h);
        self.wrap_none.hash(&mut h);
        self.base_fg.hash(&mut h);
        self.rich.hash(&mut h);
        for s in self.spans {
            (s.start as u32).hash(&mut h);
            (s.end as u32).hash(&mut h);
            s.fg.map(color_bits).hash(&mut h);
            s.bold.hash(&mut h);
        }
        h.finish()
    }

    fn matches(&self, k: &ShapeKey) -> bool {
        k.rich == self.rich
            && k.size == self.size
            && k.line_h == self.line_h
            && k.width == self.width
            && k.height == self.height
            && k.wrap_none == self.wrap_none
            && k.base_fg == self.base_fg
            && k.text == self.text
            && k.spans.len() == self.spans.len()
            && k.spans.iter().zip(self.spans).all(|(a, s)| {
                a.0 == s.start as u32
                    && a.1 == s.end as u32
                    && a.2 == s.fg.map(color_bits)
                    && a.3 == s.bold
            })
    }

    fn to_key(&self) -> ShapeKey {
        ShapeKey {
            text: self.text.to_owned(),
            size: self.size,
            line_h: self.line_h,
            width: self.width,
            height: self.height,
            wrap_none: self.wrap_none,
            spans: self
                .spans
                .iter()
                .map(|s| (s.start as u32, s.end as u32, s.fg.map(color_bits), s.bold))
                .collect(),
            base_fg: self.base_fg,
            rich: self.rich,
        }
    }
}

fn color_bits(c: [f32; 4]) -> [u32; 4] {
    [
        c[0].to_bits(),
        c[1].to_bits(),
        c[2].to_bits(),
        c[3].to_bits(),
    ]
}

/// What a rasterized glyph contains.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RasterKind {
    Mask,
    Subpixel,
    Color,
}

/// One rasterized glyph image.
pub struct RasterGlyph {
    pub kind: RasterKind,
    pub data: Vec<u8>,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Glyph rasterizer with ClearType-style subpixel (RGB) antialiasing.
///
/// cosmic-text's stock `SwashCache` always renders `Format::Alpha` (1 byte per
/// pixel), which makes small text look soft next to native Windows UI. We drive
/// swash directly to get 3-channel subpixel coverage for outline glyphs while
/// color/bitmap glyphs (emoji) still come back as RGBA. The rasterizer itself is
/// stateless per glyph: coverage is cached in the glyph atlases by `CacheKey`.
pub struct GlyphRasterizer {
    ctx: swash::scale::ScaleContext,
}

impl GlyphRasterizer {
    pub fn new() -> Self {
        Self {
            ctx: swash::scale::ScaleContext::new(),
        }
    }

    pub fn rasterize(&mut self, fs: &mut FontSystem, key: CacheKey) -> Option<RasterGlyph> {
        let font = fs.get_font(key.font_id)?;
        let size = f32::from_bits(key.font_size_bits);
        let mut scaler = self
            .ctx
            .builder(font.as_swash())
            .size(size)
            .hint(true)
            .build();
        let offset = swash::zeno::Vector::new(key.x_bin.as_float(), key.y_bin.as_float());
        let sources = [
            swash::scale::Source::ColorOutline(0),
            swash::scale::Source::ColorBitmap(swash::scale::StrikeWith::BestFit),
            swash::scale::Source::Outline,
        ];
        let mut render = swash::scale::Render::new(&sources);
        render.format(swash::zeno::Format::Subpixel).offset(offset);
        if key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
            render.transform(Some(swash::zeno::Transform::skew(
                swash::zeno::Angle::from_degrees(14.0),
                swash::zeno::Angle::from_degrees(0.0),
            )));
        }
        let img = render.render(&mut scaler, key.glyph_id)?;
        let kind = match img.content {
            swash::scale::image::Content::Mask => RasterKind::Mask,
            swash::scale::image::Content::SubpixelMask => RasterKind::Subpixel,
            swash::scale::image::Content::Color => RasterKind::Color,
        };
        let p = img.placement;
        Some(RasterGlyph {
            kind,
            data: img.data,
            left: p.left,
            top: p.top,
            width: p.width,
            height: p.height,
        })
    }
}

impl Default for GlyphRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

/// ((mask atlas generation, color atlas generation), glyph prims relative to the text origin).
type GlyphQuads = Option<((u64, u64), Rc<Vec<Prim>>)>;

/// A shaped text block plus its cached rasterized glyph quads.
pub struct ShapedText {
    buffer: Buffer,
    /// ((mask atlas generation, color atlas generation), glyph prims relative to the text origin)
    glyphs: std::cell::RefCell<GlyphQuads>,
}

impl std::ops::Deref for ShapedText {
    type Target = Buffer;
    fn deref(&self) -> &Buffer {
        &self.buffer
    }
}

impl ShapedText {
    /// Glyph quads relative to the text origin, cached until an atlas is reset.
    /// Subpixel (RGB) masks and color glyphs share the RGBA atlas; plain masks
    /// (if a fallback face only yields alpha) go to the R8 atlas.
    pub fn glyphs(
        &self,
        atlas: &mut Atlas,
        color_atlas: &mut Atlas,
        raster: &mut GlyphRasterizer,
        fs: &mut FontSystem,
    ) -> Rc<Vec<Prim>> {
        let generation = (atlas.generation, color_atlas.generation);
        if let Some((g, prims)) = self.glyphs.borrow().as_ref() {
            if *g == generation {
                return prims.clone();
            }
        }
        let mut out = Vec::new();
        let mut complete = true;
        for run in self.buffer.layout_runs() {
            for glyph in run.glyphs.iter() {
                let pg = glyph.physical((0.0, 0.0), 1.0);
                let Some(img) = raster.rasterize(fs, pg.cache_key) else {
                    continue;
                };
                if img.data.is_empty() {
                    continue;
                }
                let (kind, target) = match img.kind {
                    RasterKind::Mask => (KIND_GLYPH, &mut *atlas),
                    RasterKind::Subpixel => (KIND_SUBPIXEL_GLYPH, &mut *color_atlas),
                    RasterKind::Color => (KIND_COLOR_GLYPH, &mut *color_atlas),
                };
                let (p_left, p_top, p_w, p_h) = (img.left, img.top, img.width, img.height);
                let Some((ax, ay, aw, ah)) = target.alloc(pg.cache_key, p_w, p_h, &img.data) else {
                    complete = false;
                    continue;
                };
                out.push(Prim {
                    // Integer glyph cells. The mask in the atlas was rasterized for
                    // the subpixel bin of `glyph.x`/`glyph.y` (physical() quantizes
                    // x into 1/4 bins and truncates y), so the quad must land on
                    // integer pixels with NO extra rounding at draw time: any
                    // fractional text origin or per-glyph rounding resamples the
                    // mask through the linear sampler and blurs every glyph.
                    rect: [
                        pg.x as f32 + p_left as f32,
                        run.line_y.trunc() + pg.y as f32 - p_top as f32,
                        aw as f32,
                        ah as f32,
                    ],
                    // Rich text bakes per-glyph colors here; plain text stays white
                    // and gets its color at emit time.
                    color: glyph
                        .color_opt
                        .map(|c| {
                            let [r, g, b, a] = c.as_rgba();
                            [
                                r as f32 / 255.0,
                                g as f32 / 255.0,
                                b as f32 / 255.0,
                                a as f32 / 255.0,
                            ]
                        })
                        .unwrap_or([1.0; 4]),
                    params: [0.0, kind, 0.0, 0.0],
                    seg: [ax as f32, ay as f32, 0.0, 0.0],
                    uv: target.uv(ax, ay, aw, ah),
                });
            }
        }
        let rc = Rc::new(out);
        // Never cache an incomplete set (atlas exhausted mid-frame).
        if complete {
            *self.glyphs.borrow_mut() = Some((generation, rc.clone()));
        }
        rc
    }
}

struct ShapeEntry {
    key: ShapeKey,
    shaped: Rc<ShapedText>,
    last_use: u64,
}

/// Cross-frame shaped-buffer cache: shaping (font lookup + shaping + line breaking)
/// is the dominant per-frame text cost and only depends on the fields in `ShapeQuery`.
/// Bucketed by a 64-bit hash of the query: hits cost one hash + field compare and
/// allocate nothing. When full, the least-recently-used 1/8 is evicted in one pass,
/// so a working set larger than `cap` stays mostly warm instead of thrashing.
pub struct ShapeCache {
    buckets: HashMap<u64, Vec<ShapeEntry>>,
    len: usize,
    clock: u64,
    cap: usize,
}

impl ShapeCache {
    pub fn new() -> Self {
        Self {
            buckets: HashMap::new(),
            len: 0,
            clock: 0,
            cap: 1024,
        }
    }

    fn lookup(&mut self, q: &ShapeQuery<'_>) -> Option<Rc<ShapedText>> {
        let bucket = self.buckets.get_mut(&q.hash64())?;
        for e in bucket.iter_mut() {
            if q.matches(&e.key) {
                self.clock += 1;
                e.last_use = self.clock;
                return Some(e.shaped.clone());
            }
        }
        None
    }

    fn insert(&mut self, q: &ShapeQuery<'_>, shaped: Rc<ShapedText>) {
        if self.len >= self.cap {
            self.evict();
        }
        self.clock += 1;
        let entry = ShapeEntry {
            key: q.to_key(),
            shaped,
            last_use: self.clock,
        };
        self.buckets.entry(q.hash64()).or_default().push(entry);
        self.len += 1;
    }

    fn evict(&mut self) {
        let mut ticks: Vec<u64> = self
            .buckets
            .values()
            .flat_map(|b| b.iter().map(|e| e.last_use))
            .collect();
        if ticks.is_empty() {
            return;
        }
        ticks.sort_unstable();
        let cutoff = ticks[ticks.len() / 8];
        let mut removed = 0usize;
        self.buckets.retain(|_, b| {
            b.retain(|e| {
                let keep = e.last_use > cutoff;
                if !keep {
                    removed += 1;
                }
                keep
            });
            !b.is_empty()
        });
        self.len = self.len.saturating_sub(removed);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shape(
        &mut self,
        fs: &mut FontSystem,
        text: &str,
        size: f32,
        line_h: f32,
        width: Option<f32>,
        height: Option<f32>,
        wrap_none: bool,
    ) -> Rc<ShapedText> {
        let q = ShapeQuery {
            text,
            size: size.to_bits(),
            line_h: line_h.to_bits(),
            width: width.map(f32::to_bits),
            height: height.map(f32::to_bits),
            wrap_none,
            spans: &[],
            base_fg: [0; 4],
            rich: false,
        };
        if let Some(hit) = self.lookup(&q) {
            return hit;
        }
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_h));
        {
            let mut b = buffer.borrow_with(fs);
            b.set_size(width, height);
            if wrap_none {
                b.set_wrap(Wrap::None);
            }
            b.set_text(
                text,
                Attrs::new().family(Family::SansSerif),
                Shaping::Advanced,
            );
            b.shape_until_scroll(true);
        }
        let rc = Rc::new(ShapedText {
            buffer,
            glyphs: std::cell::RefCell::new(None),
        });
        self.insert(&q, rc.clone());
        rc
    }

    /// Shape a label with span-based styling (per-range color and bold).
    #[allow(clippy::too_many_arguments)]
    pub fn shape_rich(
        &mut self,
        fs: &mut FontSystem,
        text: &str,
        spans: &[crate::model::TextSpan],
        base_fg: [f32; 4],
        size: f32,
        line_h: f32,
        width: Option<f32>,
        height: Option<f32>,
    ) -> Rc<ShapedText> {
        let q = ShapeQuery {
            text,
            size: size.to_bits(),
            line_h: line_h.to_bits(),
            width: width.map(f32::to_bits),
            height: height.map(f32::to_bits),
            wrap_none: false,
            spans,
            base_fg: color_bits(base_fg),
            rich: true,
        };
        if let Some(hit) = self.lookup(&q) {
            return hit;
        }
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_h));
        {
            let mut b = buffer.borrow_with(fs);
            b.set_size(width, height);
            let segs = rich_segments(text, spans, base_fg);
            b.set_rich_text(
                segs.iter().map(|(t, a)| (t.as_str(), *a)),
                Attrs::new().family(Family::SansSerif),
                Shaping::Advanced,
            );
            b.shape_until_scroll(true);
        }
        let rc = Rc::new(ShapedText {
            buffer,
            glyphs: std::cell::RefCell::new(None),
        });
        self.insert(&q, rc.clone());
        rc
    }
}

impl Default for ShapeCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Split `text` into styled segments at span boundaries; later spans win.
fn rich_segments(
    text: &str,
    spans: &[crate::model::TextSpan],
    base_fg: [f32; 4],
) -> Vec<(String, Attrs<'static>)> {
    let ranges: Vec<(usize, usize)> = spans
        .iter()
        .map(|s| {
            let a = char_to_byte(text, s.start);
            let b = char_to_byte(text, s.end);
            (a.min(b), b)
        })
        .collect();
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for (a, b) in &ranges {
        cuts.push(*a);
        cuts.push(*b);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = Vec::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b {
            continue;
        }
        let mut fg = base_fg;
        let mut bold = false;
        for (i, (s, e)) in ranges.iter().enumerate() {
            if *s <= a && b <= *e {
                if let Some(c) = spans[i].fg {
                    fg = c;
                }
                bold = spans[i].bold;
            }
        }
        let color = cosmic_text::Color::rgba(
            (fg[0] * 255.0).round() as u8,
            (fg[1] * 255.0).round() as u8,
            (fg[2] * 255.0).round() as u8,
            (fg[3] * 255.0).round() as u8,
        );
        let weight = if bold {
            cosmic_text::Weight::BOLD
        } else {
            cosmic_text::Weight::NORMAL
        };
        out.push((
            text[a..b].to_owned(),
            Attrs::new()
                .family(Family::SansSerif)
                .color(color)
                .weight(weight),
        ));
    }
    out
}

/// Emit cached glyph prims at an absolute origin. `fg` overrides the color for
/// plain text; rich text keeps the per-glyph colors baked into the prims.
/// Glyph rects are already integer pixel cells: only the block origin is snapped
/// to an integer pixel so every mask texel maps 1:1 onto a framebuffer pixel.
fn emit_glyphs(
    out: &mut Vec<Prim>,
    glyphs: &[Prim],
    ox: f32,
    oy: f32,
    fg: Option<[f32; 4]>,
    clip: Option<[f32; 4]>,
) {
    let ox = ox.round();
    let oy = oy.round();
    for p in glyphs {
        let mut q = *p;
        q.rect[0] += ox;
        q.rect[1] += oy;
        if let Some(c) = fg {
            q.color = c;
        }
        emit(out, q, clip);
    }
}

/// Intersect two clip rects (x0, y0, x1, y1). Returns None when disjoint.
fn intersect_clip(a: Option<[f32; 4]>, b: [f32; 4]) -> Option<[f32; 4]> {
    match a {
        None => Some(b),
        Some([ax0, ay0, ax1, ay1]) => {
            let x0 = ax0.max(b[0]);
            let y0 = ay0.max(b[1]);
            let x1 = ax1.min(b[2]);
            let y1 = ay1.min(b[3]);
            if x1 <= x0 || y1 <= y0 {
                None
            } else {
                Some([x0, y0, x1, y1])
            }
        }
    }
}

/// Liang-Barsky segment clipping against an axis-aligned rect.
fn clip_segment(x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 4]) -> Option<(f32, f32, f32, f32)> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let p = [-dx, dx, -dy, dy];
    let q = [x0 - c[0], c[2] - x0, y0 - c[1], c[3] - y0];
    let mut u1: f32 = 0.0;
    let mut u2: f32 = 1.0;
    for i in 0..4 {
        if p[i].abs() < 1e-6 {
            if q[i] < 0.0 {
                return None;
            }
        } else {
            let r = q[i] / p[i];
            if p[i] < 0.0 {
                u1 = u1.max(r);
            } else {
                u2 = u2.min(r);
            }
            if u1 > u2 {
                return None;
            }
        }
    }
    Some((x0 + u1 * dx, y0 + u1 * dy, x0 + u2 * dx, y0 + u2 * dy))
}

/// Clip a display-list primitive on the CPU so the GPU pass stays a single draw call.
fn clip_prim(p: &Prim, clip: Option<[f32; 4]>) -> Option<Prim> {
    let Some(c) = clip else { return Some(*p) };
    let kind = p.params[1];
    if kind == KIND_LINE {
        let (x0, y0, x1, y1) = clip_segment(p.params[2], p.params[3], p.seg[0], p.seg[1], c)?;
        return Some(Prim::line(x0, y0, x1, y1, p.seg[2], p.color));
    }
    let [px, py, pw, ph] = p.rect;
    let x0 = px.max(c[0]);
    let y0 = py.max(c[1]);
    let x1 = (px + pw).min(c[2]);
    let y1 = (py + ph).min(c[3]);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    if x0 == px && y0 == py && x1 == px + pw && y1 == py + ph {
        return Some(*p);
    }
    let mut out = *p;
    if kind == KIND_GLYPH || kind == KIND_SUBPIXEL_GLYPH || kind == KIND_COLOR_GLYPH {
        // Re-map UVs to the surviving sub-rectangle of the glyph quad.
        let u = |t: f32| p.uv[0] + (p.uv[2] - p.uv[0]) * t;
        let v = |t: f32| p.uv[1] + (p.uv[3] - p.uv[1]) * t;
        out.uv = [
            u((x0 - px) / pw.max(1.0)),
            v((y0 - py) / ph.max(1.0)),
            u((x1 - px) / pw.max(1.0)),
            v((y1 - py) / ph.max(1.0)),
        ];
    }
    out.rect = [x0, y0, x1 - x0, y1 - y0];
    Some(out)
}

fn emit(out: &mut Vec<Prim>, p: Prim, clip: Option<[f32; 4]>) {
    if let Some(c) = clip_prim(&p, clip) {
        out.push(c);
    }
}

fn push_decoration(
    node: &Node,
    scale: f32,
    focused: bool,
    clip: Option<[f32; 4]>,
    out: &mut Vec<Prim>,
) {
    let [x, y, w, h] = node.bounds;
    let border = if focused {
        [0.13, 0.43, 0.92, 1.0]
    } else {
        [0.78, 0.82, 0.89, 1.0]
    };
    let white = [1.0, 1.0, 1.0, 1.0];
    match node.role.as_str() {
        "input" => {
            let r = node.radius.max(6.0) * scale;
            emit(out, Prim::quad(x, y, w, h, r, border), clip);
            emit(
                out,
                Prim::quad(x + 1.0, y + 1.0, w - 2.0, h - 2.0, r, white),
                clip,
            );
        }
        "scroll" => {}
        "checkbox" => {
            let s = 18.0 * scale;
            let bx = x + 1.0;
            let by = y + (h - s) * 0.5;
            let checked = node.value == "1";
            let col = if checked {
                [0.13, 0.43, 0.92, 1.0]
            } else {
                border
            };
            emit(out, Prim::quad(bx, by, s, s, 4.0 * scale, col), clip);
            if !checked {
                emit(
                    out,
                    Prim::quad(bx + 2.0, by + 2.0, s - 4.0, s - 4.0, 3.0 * scale, white),
                    clip,
                );
            } else {
                emit(
                    out,
                    Prim::line(
                        bx + 4.5 * scale,
                        by + 9.5 * scale,
                        bx + 8.0 * scale,
                        by + 13.0 * scale,
                        2.0 * scale,
                        white,
                    ),
                    clip,
                );
                emit(
                    out,
                    Prim::line(
                        bx + 8.0 * scale,
                        by + 13.0 * scale,
                        bx + 14.0 * scale,
                        by + 5.5 * scale,
                        2.0 * scale,
                        white,
                    ),
                    clip,
                );
            }
        }
        "radio" => {
            let s = 18.0 * scale;
            let bx = x + 1.0;
            let by = y + (h - s) * 0.5;
            let checked = node.value == "1";
            let col = if checked {
                [0.13, 0.43, 0.92, 1.0]
            } else {
                border
            };
            emit(out, Prim::quad(bx, by, s, s, s * 0.5, col), clip);
            emit(
                out,
                Prim::quad(bx + 2.0, by + 2.0, s - 4.0, s - 4.0, (s - 4.0) * 0.5, white),
                clip,
            );
            if checked {
                let d = s - 10.0;
                emit(
                    out,
                    Prim::quad(bx + 5.0, by + 5.0, d, d, d * 0.5, [0.13, 0.43, 0.92, 1.0]),
                    clip,
                );
            }
        }
        "progress" => {
            let pct = node.value.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
            let ty = y + h * 0.5 - 4.0 * scale;
            let track = node.bg.unwrap_or([0.87, 0.90, 0.95, 1.0]);
            let fill = node.fg.unwrap_or([0.13, 0.43, 0.92, 1.0]);
            emit(
                out,
                Prim::quad(x, ty, w, 8.0 * scale, 4.0 * scale, track),
                clip,
            );
            emit(
                out,
                Prim::quad(x, ty, w * pct, 8.0 * scale, 4.0 * scale, fill),
                clip,
            );
        }
        "spark" => {
            let vals: Vec<f32> = node
                .value
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            if vals.len() >= 2 {
                let mn = vals.iter().copied().fold(f32::MAX, f32::min);
                let mx = vals.iter().copied().fold(f32::MIN, f32::max);
                let span = (mx - mn).max(0.0001);
                let step = w / (vals.len() - 1) as f32;
                let col = node.fg.unwrap_or([0.13, 0.43, 0.92, 1.0]);
                for i in 0..vals.len() - 1 {
                    let x0 = x + i as f32 * step;
                    let y0 = y + h - (vals[i] - mn) / span * h;
                    let x1 = x + (i + 1) as f32 * step;
                    let y1 = y + h - (vals[i + 1] - mn) / span * h;
                    emit(out, Prim::line(x0, y0, x1, y1, 1.5 * scale, col), clip);
                }
            }
        }
        "switch" => {
            let tw = 36.0 * scale;
            let th = 18.0 * scale;
            let bx = x + 1.0;
            let by = y + (h - th) * 0.5;
            let on = node.value == "1";
            let track = if on {
                [0.13, 0.43, 0.92, 1.0]
            } else {
                [0.78, 0.82, 0.89, 1.0]
            };
            emit(out, Prim::quad(bx, by, tw, th, th * 0.5, track), clip);
            let d = th - 4.0;
            let kx = if on { bx + tw - d - 2.0 } else { bx + 2.0 };
            emit(out, Prim::quad(kx, by + 2.0, d, d, d * 0.5, white), clip);
        }
        "slider" => {
            let pct = node.value.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
            let ty = y + h * 0.5 - 2.0 * scale;
            let tw = w - 16.0 * scale;
            emit(
                out,
                Prim::quad(
                    x + 8.0 * scale,
                    ty,
                    tw,
                    4.0 * scale,
                    2.0 * scale,
                    [0.87, 0.90, 0.95, 1.0],
                ),
                clip,
            );
            emit(
                out,
                Prim::quad(
                    x + 8.0 * scale,
                    ty,
                    tw * pct,
                    4.0 * scale,
                    2.0 * scale,
                    [0.13, 0.43, 0.92, 1.0],
                ),
                clip,
            );
            let cx = x + 8.0 * scale + tw * pct;
            let d = 14.0 * scale;
            emit(
                out,
                Prim::quad(
                    cx - d * 0.5,
                    y + (h - d) * 0.5,
                    d,
                    d,
                    d * 0.5,
                    if focused {
                        [0.08, 0.30, 0.72, 1.0]
                    } else {
                        [0.13, 0.43, 0.92, 1.0]
                    },
                ),
                clip,
            );
        }
        _ => {}
    }
    // Keyboard focus ring for non-input widgets (inputs draw their own border).
    if focused && node.role != "input" {
        let ring = [0.13, 0.43, 0.92, 1.0];
        let t = 1.5;
        emit(out, Prim::quad(x, y - 1.0, w, t, 0.0, ring), clip);
        emit(out, Prim::quad(x, y + h - t + 1.0, w, t, 0.0, ring), clip);
        emit(out, Prim::quad(x - 1.0, y, t, h, 0.0, ring), clip);
        emit(out, Prim::quad(x + w - t + 1.0, y, t, h, 0.0, ring), clip);
    }
}

/// Caret position (relative x to text origin, line top relative to text block top).
/// Picks the glyph edge closest to `byte_off` by byte distance instead of assuming
/// logical order == visual order, so RTL runs place the caret correctly.
/// One caret position on the visual grid: x relative to the text origin, top of
/// its visual line, line index, and global byte offset into the shaped text.
#[derive(Clone, Copy, Debug)]
pub struct CaretStop {
    pub x: f32,
    pub line_top: f32,
    pub line: usize,
    pub byte: usize,
}

fn line_base(text: &str, line: usize) -> usize {
    crate::model::line_starts(text)
        .get(line)
        .copied()
        .unwrap_or(text.len())
}

/// Caret stops in visual reading order: visual lines top-to-bottom, glyphs left
/// to right (cosmic-text lays RTL clusters out in visual order, reversed from
/// the logical string). An RTL glyph's left edge is its logical end and its
/// right edge its logical start, so bidi boundaries land at the right x.
pub fn caret_stops(buffer: &Buffer, text: &str) -> Vec<CaretStop> {
    let mut out: Vec<CaretStop> = Vec::new();
    let push = |s: CaretStop, out: &mut Vec<CaretStop>| {
        if let Some(last) = out.last() {
            if last.byte == s.byte
                && (last.x - s.x).abs() < 0.01
                && (last.line_top - s.line_top).abs() < 0.01
            {
                return;
            }
        }
        out.push(s);
    };
    for run in buffer.layout_runs() {
        let base = line_base(text, run.line_i);
        if run.glyphs.is_empty() {
            push(
                CaretStop {
                    x: 0.0,
                    line_top: run.line_top,
                    line: run.line_i,
                    byte: base,
                },
                &mut out,
            );
            continue;
        }
        // cosmic-text emits an RTL paragraph's glyphs in descending x order, so
        // collect both edges per glyph and sort the line by x (visual order).
        let mut line_stops: Vec<CaretStop> = Vec::with_capacity(run.glyphs.len() * 2);
        for g in run.glyphs.iter() {
            let start = (base + g.start).min(text.len());
            let end = (base + g.end).min(text.len());
            if g.level.is_rtl() {
                line_stops.push(CaretStop {
                    x: g.x,
                    line_top: run.line_top,
                    line: run.line_i,
                    byte: end,
                });
                line_stops.push(CaretStop {
                    x: g.x + g.w,
                    line_top: run.line_top,
                    line: run.line_i,
                    byte: start,
                });
            } else {
                line_stops.push(CaretStop {
                    x: g.x,
                    line_top: run.line_top,
                    line: run.line_i,
                    byte: start,
                });
                line_stops.push(CaretStop {
                    x: g.x + g.w,
                    line_top: run.line_top,
                    line: run.line_i,
                    byte: end,
                });
            }
        }
        line_stops.sort_by(|a, b| a.x.total_cmp(&b.x));
        for s in line_stops {
            push(s, &mut out);
        }
    }
    out
}

/// Caret (x, line_top) for a global byte offset, tolerant of mid-cluster offsets.
pub fn caret_xy(buffer: &Buffer, text: &str, byte_off: usize) -> (f32, f32) {
    let stops = caret_stops(buffer, text);
    if let Some(s) = stops.iter().find(|s| s.byte == byte_off) {
        return (s.x, s.line_top);
    }
    stops
        .iter()
        .min_by_key(|s| s.byte.abs_diff(byte_off))
        .map(|s| (s.x, s.line_top))
        .unwrap_or((0.0, 0.0))
}

/// Per-run pixel highlight rectangles for a global byte range [start, end).
fn highlight_rects(
    buffer: &Buffer,
    text: &str,
    start: usize,
    end: usize,
    ox: f32,
    oy: f32,
    line_h: f32,
) -> Vec<[f32; 4]> {
    let mut rects = Vec::new();
    if start >= end {
        return rects;
    }
    for run in buffer.layout_runs() {
        let base = line_base(text, run.line_i);
        let mut span: Option<(f32, f32)> = None;
        for g in run.glyphs.iter() {
            let gs = base + g.start;
            let ge = base + g.end;
            if ge > start && gs < end {
                let gx0 = ox + g.x;
                let gx1 = ox + g.x + g.w.max(1.0);
                span = Some(match span {
                    Some((a, b)) => (a.min(gx0), b.max(gx1)),
                    None => (gx0, gx1),
                });
            }
        }
        if let Some((sx, ex)) = span {
            if ex > sx {
                rects.push([
                    sx,
                    oy + run.line_top + 1.0,
                    ex - sx,
                    (line_h - 2.0).max(2.0),
                ]);
            }
        }
    }
    rects
}

thread_local! {
    /// Per-thread shaper for bidi/visual caret navigation (editing paths run
    /// without a renderer-owned FontSystem).
    static NAV_FONT: std::cell::RefCell<Option<FontSystem>> =
        const { std::cell::RefCell::new(None) };
}

/// Bidi-aware visual caret movement for an input's text. `dir` is one of
/// `left` | `right` | `up` | `down` | `home` | `end`; `caret` is a char index.
/// Left/right step through visual order (so in RTL runs they move across the
/// logical string in reverse); up/down keep the visual column on adjacent
/// visual lines (soft-wrapped lines included); home/end go to the visual line
/// ends. Returns the new char index, or None when the caret cannot be located.
pub fn visual_caret_move(
    value: &str,
    caret: usize,
    dir: &str,
    multiline: bool,
    width: f32,
    font_size: f32,
) -> Option<usize> {
    let byte = char_to_byte(value, caret);
    let size = font_size.max(1.0);
    let line_h = (size * 1.35).round().max(1.0);
    let stops = NAV_FONT.with(|f| {
        let mut f = f.borrow_mut();
        let fs = f.get_or_insert_with(FontSystem::new);
        let mut buf = Buffer::new_empty(Metrics::new(size, line_h));
        {
            let mut b = buf.borrow_with(fs);
            b.set_size(Some(if multiline { width.max(1.0) } else { 1.0e6 }), None);
            if !multiline {
                b.set_wrap(Wrap::None);
            }
            b.set_text(
                value,
                Attrs::new().family(Family::SansSerif),
                Shaping::Advanced,
            );
        }
        buf.shape_until_scroll(fs, true);
        caret_stops(&buf, value)
    });
    if stops.is_empty() {
        return None;
    }
    let idx = stops
        .iter()
        .position(|s| s.byte == byte)
        .unwrap_or_else(|| {
            stops
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.byte.abs_diff(byte))
                .map(|(i, _)| i)
                .unwrap_or(0)
        });
    let cur = stops[idx];
    let on_line = |t: f32| (t - cur.line_top).abs() < 0.5;
    let target = match dir {
        "left" => {
            if idx > 0 {
                stops[idx - 1]
            } else {
                stops[0]
            }
        }
        "right" => {
            if idx + 1 < stops.len() {
                stops[idx + 1]
            } else {
                stops[stops.len() - 1]
            }
        }
        "home" => stops
            .iter()
            .find(|s| on_line(s.line_top))
            .copied()
            .unwrap_or(cur),
        "end" => stops
            .iter()
            .rev()
            .find(|s| on_line(s.line_top))
            .copied()
            .unwrap_or(cur),
        "up" | "down" => {
            let want_above = dir == "up";
            let line_tops = stops.iter().map(|s| s.line_top);
            let target_top = if want_above {
                line_tops
                    .filter(|&t| t < cur.line_top - 0.5)
                    .fold(f32::NEG_INFINITY, f32::max)
            } else {
                line_tops
                    .filter(|&t| t > cur.line_top + 0.5)
                    .fold(f32::INFINITY, f32::min)
            };
            if !target_top.is_finite() {
                // Clamp to the first / last visual line, nearest to the current column.
                let edge_top = if want_above {
                    stops
                        .iter()
                        .map(|s| s.line_top)
                        .fold(f32::INFINITY, f32::min)
                } else {
                    stops
                        .iter()
                        .map(|s| s.line_top)
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                stops
                    .iter()
                    .filter(|s| (s.line_top - edge_top).abs() < 0.5)
                    .min_by(|a, b| (a.x - cur.x).abs().total_cmp(&(b.x - cur.x).abs()))
                    .copied()
                    .unwrap_or(cur)
            } else {
                stops
                    .iter()
                    .filter(|s| (s.line_top - target_top).abs() < 0.5)
                    .min_by(|a, b| (a.x - cur.x).abs().total_cmp(&(b.x - cur.x).abs()))
                    .copied()
                    .unwrap_or(cur)
            }
        }
        _ => cur,
    };
    Some(byte_to_char(value, target.byte))
}

/// Shared text layout plan for `input` nodes so rendering, IME candidate placement and
/// mouse hit-testing all read identical offsets.
pub struct InputTextPlan {
    pub buffer: Rc<ShapedText>,
    pub x_origin: f32,
    pub y_origin: f32,
    pub line_h: f32,
    pub caret_x: f32,
    pub caret_y: f32,
    pub highlights: Vec<[f32; 4]>,
    pub underline: Option<(f32, f32, f32)>,
}

pub fn plan_input_text(
    node: &Node,
    focused: bool,
    ime: Option<&ImeState>,
    scale: f32,
    fs: &mut FontSystem,
    cache: &mut ShapeCache,
) -> InputTextPlan {
    let [x, y, rw, rh] = node.bounds;
    let size = node.font_size * scale;
    // Integer line height keeps every visual line on the pixel grid, matching
    // the glyph masks' 1:1 texel placement (see ShapedText::glyphs).
    let line_h = (size * 1.35).round();
    let x_off = 10.0 * scale;
    let sel = effective_sel(node);
    // Password inputs shape the masked text; char indices map 1:1 to the value.
    let shown = crate::model::shown_value(node);
    let b0 = char_to_byte(&shown, sel[0].min(sel[1]));
    let b1 = char_to_byte(&shown, sel[0].max(sel[1]));
    let caret_vbyte = char_to_byte(&shown, sel[1]);
    let preedit = if focused {
        ime.map(|i| i.preedit.as_str()).unwrap_or("")
    } else {
        ""
    };
    let ime_sel = if preedit.is_empty() {
        None
    } else {
        ime.and_then(|i| i.selection)
    };

    let (display, caret_byte, hl_range, preedit_span) = if !preedit.is_empty() {
        let d = format!("{}{}{}", &shown[..b0], preedit, &shown[b1..]);
        let cb = b0 + preedit.len();
        let hl = ime_sel
            .filter(|(s, e)| s != e)
            .map(|(s, e)| (b0 + s, b0 + e));
        (d, cb, hl, Some((b0, b0 + preedit.len())))
    } else {
        let hl = if b0 < b1 { Some((b0, b1)) } else { None };
        (shown.into_owned(), caret_vbyte, hl, None)
    };

    let buffer = cache.shape(
        fs,
        &display,
        size,
        line_h,
        Some((rw - x_off - 6.0 * scale).max(1.0)),
        Some(rh.max(1.0)),
        !node.multiline,
    );
    let lines = buffer.layout_runs().count() as f32;
    let y_off = if !node.multiline {
        (rh - lines.max(1.0) * line_h).max(0.0) * 0.5
    } else {
        6.0 * scale
    };
    let (caret_rel_x, caret_rel_y) = caret_xy(&buffer, &display, caret_byte);
    let visible_w = (rw - x_off - 8.0 * scale).max(1.0);
    let scroll_dx = if !node.multiline {
        (caret_rel_x - visible_w).max(0.0)
    } else {
        0.0
    };
    let x_origin = (x + x_off - scroll_dx).round();
    let y_origin = (y + y_off).round();

    let mut highlights = Vec::new();
    if let Some((hs, he)) = hl_range {
        highlights = highlight_rects(&buffer, &display, hs, he, x_origin, y_origin, line_h);
    } else if !focused {
        highlights.clear();
    }
    let underline = preedit_span.and_then(|(s, e)| {
        let r = highlight_rects(&buffer, &display, s, e, x_origin, y_origin, line_h);
        r.iter()
            .fold(None, |acc: Option<(f32, f32)>, q| {
                Some(match acc {
                    Some((a, b)) => (a.min(q[0]), b.max(q[0] + q[2])),
                    None => (q[0], q[0] + q[2]),
                })
            })
            .map(|(a, b)| (a, y_origin + line_h - 2.0 * scale, b))
    });

    InputTextPlan {
        buffer,
        x_origin,
        y_origin,
        line_h,
        caret_x: x_origin + caret_rel_x,
        caret_y: y_origin + caret_rel_y,
        highlights,
        underline,
    }
}

/// Hit-test a screen point on an `input` to a char index in `node.value`.
pub fn hit_input_char_index(
    node: &Node,
    px: f32,
    py: f32,
    scale: f32,
    fs: &mut FontSystem,
    cache: &mut ShapeCache,
) -> usize {
    let plan = plan_input_text(node, true, None, scale, fs, cache);
    let lx = px - plan.x_origin;
    let ly = py - plan.y_origin;
    let shown = crate::model::shown_value(node);
    let Some(cur) = plan.buffer.hit(lx, ly) else {
        return if ly < 0.0 { 0 } else { char_len(&shown) };
    };
    let starts = line_starts(&shown);
    let line = cur.line.min(starts.len().saturating_sub(1));
    let start = starts[line];
    let mut end = starts.get(line + 1).copied().unwrap_or(shown.len());
    if end > start && shown.as_bytes()[end - 1] == b'\n' {
        end -= 1;
    }
    let global = (start + cur.index.min(end - start)).clamp(start, end);
    byte_to_char(&shown, global)
}

/// Built-in vector icons, drawn as SDF strokes centred in `bounds`.
///
/// Window controls used to draw Unicode glyphs (`─ □ ×`) whose size, weight
/// and baseline shift with font fallback; vector strokes are identical across
/// fonts and sit exactly in the middle of the button.
fn push_icon(
    name: &str,
    bounds: [f32; 4],
    fg: [f32; 4],
    scale: f32,
    clip: Option<[f32; 4]>,
    out: &mut Vec<Prim>,
) {
    let [x, y, w, h] = bounds;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let s = 10.0 * scale; // nominal icon box (logical px)
    let lw = (1.25 * scale).max(1.0); // stroke thickness
    let line = |x0: f32, y0: f32, x1: f32, y1: f32| Prim::line(x0, y0, x1, y1, lw, fg);
    match name {
        "min" => {
            let half = s * 0.5;
            emit(
                out,
                Prim::quad(cx - half, cy - lw * 0.5, s, lw, lw * 0.5, fg),
                clip,
            );
        }
        "max" => {
            let half = s * 0.5 - lw * 0.5;
            let (x0, y0, x1, y1) = (cx - half, cy - half, cx + half, cy + half);
            for p in [
                line(x0, y0, x1, y0),
                line(x0, y1, x1, y1),
                line(x0, y0, x0, y1),
                line(x1, y0, x1, y1),
            ] {
                emit(out, p, clip);
            }
        }
        "restore" => {
            // Two overlapping frames: the back one (top-right) is clipped where
            // the front one (bottom-left) would cover it.
            let bs = s * 0.62;
            let gap = s * 0.32;
            let total = bs + gap;
            let (ox, oy) = (cx - total * 0.5, cy - total * 0.5);
            let (bx, by) = (ox + gap, oy);
            let (fx, fy) = (ox, oy + gap);
            for p in [
                // back frame: top/right plus the exposed stubs
                line(bx, by, bx + bs, by),
                line(bx + bs, by, bx + bs, by + bs),
                line(bx, by, bx, fy),
                line(fx + bs, by + bs, bx + bs, by + bs),
                // front frame
                line(fx, fy, fx + bs, fy),
                line(fx + bs, fy, fx + bs, fy + bs),
                line(fx, fy + bs, fx + bs, fy + bs),
                line(fx, fy, fx, fy + bs),
            ] {
                emit(out, p, clip);
            }
        }
        "close" => {
            let d = s * 0.42;
            for p in [
                line(cx - d, cy - d, cx + d, cy + d),
                line(cx + d, cy - d, cx - d, cy + d),
            ] {
                emit(out, p, clip);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn push_node(
    node: &Node,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    focus: Option<&str>,
    ime: Option<&ImeState>,
    hover: Option<&str>,
    clip: Option<[f32; 4]>,
    out: &mut Vec<Prim>,
) {
    if let Some(bg) = node.bg {
        emit(
            out,
            Prim::quad(
                node.bounds[0],
                node.bounds[1],
                node.bounds[2],
                node.bounds[3],
                node.radius * scale,
                bg,
            ),
            clip,
        );
    }
    let focused = focus == Some(node.id.as_str()) && node.enabled;
    push_decoration(node, scale, focused, clip, out);
    // Bitmap image (decoded once per process, allocated in the RGBA atlas).
    if let Some(path) = &node.image {
        if let Some(img) = Atlas::load_image(path) {
            if let Some((ax, ay, aw, ah)) = color_atlas.alloc_image(path, img.1, img.2, &img.0) {
                let [ix, iy, iw, ih] = node.bounds;
                emit(
                    out,
                    Prim {
                        rect: [ix, iy, iw, ih],
                        color: [1.0; 4],
                        params: [0.0, KIND_IMAGE, 0.0, 0.0],
                        seg: [ax as f32, ay as f32, 0.0, 0.0],
                        uv: color_atlas.uv(ax, ay, aw, ah),
                    },
                    clip,
                );
            }
        }
    }
    // Hover feedback for interactive widgets.
    let hovered = node.enabled
        && hover == Some(node.id.as_str())
        && matches!(
            node.role.as_str(),
            "button" | "checkbox" | "slider" | "radio" | "link" | "switch"
        );
    if hovered {
        let [hx, hy, hw, hh] = node.bounds;
        // Explicit `hover_bg` wins (e.g. red close button); otherwise adapt a
        // scrim to the widget background so feedback stays visible on light
        // and dark themes alike (a plain white scrim vanishes on light).
        let scrim = node.hover_bg.unwrap_or_else(|| {
            let lum = node
                .bg
                .map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])
                .unwrap_or(1.0);
            if lum > 0.55 {
                [0.0, 0.0, 0.0, 0.07]
            } else {
                [1.0, 1.0, 1.0, 0.10]
            }
        });
        emit(
            out,
            Prim::quad(hx, hy, hw, hh, node.radius * scale, scrim),
            clip,
        );
    }

    if node.role == "input" {
        // Preedit is only shown while focused, so "has value or focused" covers it.
        if !node.value.is_empty() || focused {
            let plan = plan_input_text(node, focused, ime, scale, fs, cache);
            let [bx, by, bw, bh] = node.bounds;
            let text_clip =
                intersect_clip(clip, [bx + 1.0, by + 1.0, bx + bw - 1.0, by + bh - 1.0]);
            let fg = node.fg.unwrap_or([0.08, 0.11, 0.16, 1.0]);
            for r in &plan.highlights {
                emit(
                    out,
                    Prim::quad(r[0], r[1], r[2], r[3], 2.0, [0.58, 0.76, 1.0, 0.65]),
                    text_clip,
                );
            }
            let glyphs = plan.buffer.glyphs(atlas, color_atlas, sc, fs);
            emit_glyphs(
                out,
                &glyphs,
                plan.x_origin,
                plan.y_origin,
                Some(fg),
                text_clip,
            );
            if let Some((px0, py0, px1)) = plan.underline {
                emit(
                    out,
                    Prim::line(px0, py0, px1, py0, 1.5 * scale, [0.13, 0.43, 0.92, 1.0]),
                    text_clip,
                );
            }
            if focused {
                emit(
                    out,
                    Prim::quad(
                        plan.caret_x,
                        plan.caret_y + 2.0 * scale,
                        1.6 * scale,
                        (plan.line_h - 4.0 * scale).max(6.0),
                        0.0,
                        [0.13, 0.43, 0.92, 1.0],
                    ),
                    text_clip,
                );
            }
        }
    } else if let Some(icon) = node.icon.as_deref().filter(|s| !s.is_empty()) {
        // Icon replaces the label text: tooltip / label stay for AX and AI.
        let fg = hovered
            .then_some(node.hover_fg)
            .flatten()
            .or(node.fg)
            .unwrap_or([0.08, 0.11, 0.16, 1.0]);
        push_icon(icon, node.bounds, fg, scale, clip, out);
    } else {
        let text = if !node.label.is_empty() {
            &node.label
        } else if !node.value.is_empty() {
            &node.value
        } else {
            ""
        };
        let show_text = matches!(
            node.role.as_str(),
            "text" | "button" | "checkbox" | "link" | "switch" | "tag" | "avatar" | "tab"
        );
        if !text.is_empty() && show_text {
            let [x, y, rw, rh] = node.bounds;
            let size = node.font_size * scale;
            let line_h = (size * 1.35).round();
            let default_fg = if node.role == "link" {
                [0.13, 0.43, 0.92, 1.0]
            } else {
                [0.08, 0.11, 0.16, 1.0]
            };
            let fg = if hovered {
                node.hover_fg.or(node.fg).unwrap_or(default_fg)
            } else {
                node.fg.unwrap_or(default_fg)
            };
            let tw = (rw - 10.0 * scale).max(1.0);
            let th = rh.max(1.0);
            let buffer = if node.spans.is_empty() {
                cache.shape(fs, text, size, line_h, Some(tw), Some(th), false)
            } else {
                cache.shape_rich(fs, text, &node.spans, fg, size, line_h, Some(tw), Some(th))
            };
            let lines = buffer.layout_runs().count() as f32;
            let centered = matches!(
                node.role.as_str(),
                "button" | "checkbox" | "tag" | "avatar" | "tab"
            );
            let y_off = if centered {
                (rh - lines * line_h).max(0.0) * 0.5
            } else {
                1.0 * scale
            };
            let glyphs = buffer.glyphs(atlas, color_atlas, sc, fs);
            let glyph_w = glyphs
                .iter()
                .map(|p| p.rect[0] + p.rect[2])
                .fold(0.0, f32::max);
            let base_x = match node.role.as_str() {
                "checkbox" | "radio" => x + 26.0 * scale,
                "switch" => x + 46.0 * scale,
                "avatar" | "tag" | "tab" => x + ((rw - glyph_w) * 0.5).max(0.0),
                _ => x + 10.0 * scale,
            };
            let y_origin = y + y_off;
            let override_fg = if node.spans.is_empty() {
                Some(fg)
            } else {
                None
            };
            emit_glyphs(out, &glyphs, base_x, y_origin, override_fg, clip);
            if node.role == "link" {
                let right = glyphs
                    .iter()
                    .map(|p| p.rect[0] + p.rect[2])
                    .fold(0.0, f32::max)
                    + base_x;
                if right > base_x {
                    let uy = y_origin + line_h - 1.0;
                    emit(out, Prim::line(base_x, uy, right, uy, 1.0, fg), clip);
                }
            }
        }
    }

    // Culled subtree: descendants were not laid out, nothing below is drawable.
    if node.culled {
        return;
    }
    // Children: scroll containers clip and cull to their inner viewport.
    let child_clip = if node.role == "scroll" {
        let ib = inner_bounds(node);
        intersect_clip(clip, [ib[0], ib[1], ib[0] + ib[2], ib[1] + ib[3]])
    } else {
        clip
    };
    if node.role == "scroll" && child_clip.is_none() {
        return;
    }
    for c in &node.children {
        if c.overlay {
            continue;
        } // drawn by push_overlays after all normal content
        if node.role == "scroll" {
            if let Some([x0, y0, x1, y1]) = child_clip {
                let [cx, cy, cw, ch] = c.bounds;
                if cx + cw <= x0 || cx >= x1 || cy + ch <= y0 || cy >= y1 {
                    continue;
                }
            }
        }
        push_node(
            c,
            scale,
            fs,
            sc,
            atlas,
            color_atlas,
            cache,
            focus,
            ime,
            hover,
            child_clip,
            out,
        );
    }

    // Scrollbar overlays scrolled content, clipped only by ancestor viewports.
    if node.role == "scroll" {
        if let Some([tx, ty, tw, th, thy, thh]) = scrollbar_geometry(node) {
            emit(
                out,
                Prim::quad(tx, ty, tw, th, 4.0, [0.90, 0.92, 0.96, 0.92]),
                clip,
            );
            let thumb = if node.scroll_y > 0.0 {
                [0.42, 0.55, 0.80, 1.0]
            } else {
                [0.64, 0.71, 0.84, 1.0]
            };
            emit(
                out,
                Prim::quad(tx + 1.0, thy, tw - 2.0, thh, 4.0, thumb),
                clip,
            );
        }
    }
}

/// The single frame source: same prims feed the GPU pass and the headless CPU rasterizer.
#[allow(clippy::too_many_arguments)]
pub fn build_display_list(
    root: &mut Node,
    w: u32,
    h: u32,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    focus: Option<&str>,
    ime: Option<&ImeState>,
    hover: Option<&str>,
    pointer: Option<(f32, f32)>,
) -> DisplayList {
    let mut prims = Vec::with_capacity(128);
    let bg = build_display_list_into(
        root,
        w,
        h,
        scale,
        fs,
        sc,
        atlas,
        color_atlas,
        cache,
        focus,
        ime,
        hover,
        pointer,
        &mut prims,
    );
    DisplayList { prims, bg }
}

/// Layout + prim emission into a caller-owned buffer (reused across frames).
#[allow(clippy::too_many_arguments)]
pub fn build_display_list_into(
    root: &mut Node,
    w: u32,
    h: u32,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    focus: Option<&str>,
    ime: Option<&ImeState>,
    hover: Option<&str>,
    pointer: Option<(f32, f32)>,
    out: &mut Vec<Prim>,
) -> [f32; 4] {
    let w = w.max(1);
    let h = h.max(1);
    layout(root, 0.0, 0.0, w as f32, h as f32, scale);
    build_prims(
        root,
        w,
        h,
        scale,
        fs,
        sc,
        atlas,
        color_atlas,
        cache,
        focus,
        ime,
        hover,
        pointer,
        out,
    )
}

/// Emit prims for an already-laid-out tree into `out` (cleared first, capacity kept).
/// Hover-only frames reuse the previous layout and only redo prim emission.
#[allow(clippy::too_many_arguments)]
pub fn build_prims(
    root: &Node,
    w: u32,
    h: u32,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    focus: Option<&str>,
    ime: Option<&ImeState>,
    hover: Option<&str>,
    pointer: Option<(f32, f32)>,
    out: &mut Vec<Prim>,
) -> [f32; 4] {
    let w = w.max(1);
    let h = h.max(1);
    atlas.begin_frame();
    color_atlas.begin_frame();
    out.clear();
    let bg = root.bg.unwrap_or([0.96, 0.97, 0.99, 1.0]);
    push_node(
        root,
        scale,
        fs,
        sc,
        atlas,
        color_atlas,
        cache,
        focus,
        ime,
        hover,
        None,
        out,
    );
    // Overlay layer: no clip, after all normal content, before the tooltip.
    push_overlays(
        root,
        scale,
        fs,
        sc,
        atlas,
        color_atlas,
        cache,
        focus,
        ime,
        hover,
        out,
    );
    // Tooltip overlay: drawn above everything, unclipped.
    if let (Some(hid), Some((px, py))) = (hover, pointer) {
        if let Some(tip) = find(root, hid).and_then(|n| n.tooltip.clone()) {
            draw_tooltip(
                &tip,
                px,
                py,
                w as f32,
                h as f32,
                scale,
                fs,
                sc,
                atlas,
                color_atlas,
                cache,
                out,
            );
        }
    }
    bg
}

/// Emit overlay subtrees after the normal content (later siblings on top).
#[allow(clippy::too_many_arguments)]
fn push_overlays(
    node: &Node,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    focus: Option<&str>,
    ime: Option<&ImeState>,
    hover: Option<&str>,
    out: &mut Vec<Prim>,
) {
    for c in &node.children {
        if c.overlay {
            push_node(
                c,
                scale,
                fs,
                sc,
                atlas,
                color_atlas,
                cache,
                focus,
                ime,
                hover,
                None,
                out,
            );
            push_overlays(
                c,
                scale,
                fs,
                sc,
                atlas,
                color_atlas,
                cache,
                focus,
                ime,
                hover,
                out,
            );
        } else {
            push_overlays(
                c,
                scale,
                fs,
                sc,
                atlas,
                color_atlas,
                cache,
                focus,
                ime,
                hover,
                out,
            );
        }
    }
}

/// Floating tooltip box for the hovered node (opt-in via `tooltip`).
#[allow(clippy::too_many_arguments)]
fn draw_tooltip(
    text: &str,
    px: f32,
    py: f32,
    vw: f32,
    vh: f32,
    scale: f32,
    fs: &mut FontSystem,
    sc: &mut GlyphRasterizer,
    atlas: &mut Atlas,
    color_atlas: &mut Atlas,
    cache: &mut ShapeCache,
    out: &mut Vec<Prim>,
) {
    let size = 12.0 * scale;
    let line_h = (16.0 * scale).round();
    let buffer = cache.shape(fs, text, size, line_h, None, None, true);
    let tw = buffer
        .layout_runs()
        .map(|r| r.line_w)
        .fold(0.0f32, f32::max);
    let lines = buffer.layout_runs().count().max(1) as f32;
    let pad = 6.0 * scale;
    let bw = tw + pad * 2.0;
    let bh = lines * line_h + pad * 2.0;
    let x = (px + 14.0).min((vw - bw - 4.0).max(0.0)).max(0.0);
    let y = (py + 20.0).min((vh - bh - 4.0).max(0.0)).max(0.0);
    emit(
        out,
        Prim::quad(x, y, bw, bh, 6.0 * scale, [0.10, 0.13, 0.18, 0.95]),
        None,
    );
    let glyphs = buffer.glyphs(atlas, color_atlas, sc, fs);
    emit_glyphs(
        out,
        &glyphs,
        x + pad,
        y + pad,
        Some([1.0, 1.0, 1.0, 1.0]),
        None,
    );
}

fn coverage(p: &Prim, px: f32, py: f32, atlas: &Atlas) -> f32 {
    let kind = p.params[1];
    if kind == KIND_GLYPH {
        let aw = p.rect[2] as usize;
        let ah = p.rect[3] as usize;
        let lx = (px - p.rect[0]).floor() as isize;
        let ly = (py - p.rect[1]).floor() as isize;
        if lx < 0 || ly < 0 || lx >= aw as isize || ly >= ah as isize {
            return 0.0;
        }
        let ax = p.seg[0] as usize + lx as usize;
        let ay = p.seg[1] as usize + ly as usize;
        return atlas.data[ay * ATLAS_SIZE as usize + ax] as f32 / 255.0;
    }
    if kind == KIND_LINE {
        let ax = p.params[2];
        let ay = p.params[3];
        let bx = p.seg[0];
        let by = p.seg[1];
        let pax = px - ax;
        let pay = py - ay;
        let bax = bx - ax;
        let bay = by - ay;
        let t = (pax * bax + pay * bay) / (bax * bax + bay * bay).max(0.0001);
        let t = t.clamp(0.0, 1.0);
        let d = (pax - bax * t).hypot(pay - bay * t) - p.seg[2] * 0.5;
        return (0.5 - d).clamp(0.0, 1.0);
    }
    // Rounded rectangle SDF (identical to the WGSL fragment shader).
    let [x, y, w, h] = p.rect;
    let r = p.params[0].min(w * 0.5).min(h * 0.5);
    let qx = (px - (x + w * 0.5)).abs() - (w * 0.5 - r);
    let qy = (py - (y + h * 0.5)).abs() - (h * 0.5 - r);
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    (0.5 - d).clamp(0.0, 1.0)
}

/// RGBA texel of a color-glyph prim at a screen point, as unmultiplied [r, g, b, a].
fn color_glyph_texel(p: &Prim, px: f32, py: f32, color_atlas: &Atlas) -> [f32; 4] {
    let aw = p.rect[2] as usize;
    let ah = p.rect[3] as usize;
    let lx = (px - p.rect[0]).floor() as isize;
    let ly = (py - p.rect[1]).floor() as isize;
    if lx < 0 || ly < 0 || lx >= aw as isize || ly >= ah as isize {
        return [0.0; 4];
    }
    let ax = p.seg[0] as usize + lx as usize;
    let ay = p.seg[1] as usize + ly as usize;
    let i = (ay * ATLAS_SIZE as usize + ax) * 4;
    let d = &color_atlas.data[i..i + 4];
    [
        d[0] as f32 / 255.0,
        d[1] as f32 / 255.0,
        d[2] as f32 / 255.0,
        d[3] as f32 / 255.0,
    ]
}

/// Headless CPU rasterizer consuming the exact same display list as the GPU pass.
pub fn rasterize_display_list(
    dl: &DisplayList,
    w: u32,
    h: u32,
    atlas: &Atlas,
    color_atlas: &Atlas,
) -> Vec<u8> {
    let w = w.max(1) as usize;
    let h = h.max(1) as usize;
    let mut pixels = vec![0u8; w * h * 4];
    for p in &dl.prims {
        let [x, y, rw, rh] = p.rect;
        if rw <= 0.0 || rh <= 0.0 || p.color[3] <= 0.0 {
            continue;
        }
        let x0 = x.max(0.0).floor() as usize;
        let y0 = y.max(0.0).floor() as usize;
        let x1 = (x + rw).min(w as f32).ceil() as usize;
        let y1 = (y + rh).min(h as f32).ceil() as usize;
        for py in y0..y1 {
            for px in x0..x1 {
                if p.params[1] == KIND_SUBPIXEL_GLYPH {
                    // ClearType-style subpixel text: per-channel coverage blended
                    // against the destination (mirrors the GPU dual-source pass).
                    let t = color_glyph_texel(p, px as f32 + 0.5, py as f32 + 0.5, color_atlas);
                    let fa = p.color[3];
                    let a = t[0].max(t[1]).max(t[2]) * fa;
                    if a <= 0.0 {
                        continue;
                    }
                    let idx = (py * w + px) * 4;
                    let da = pixels[idx + 3] as f32 / 255.0;
                    let oa = a + da * (1.0 - a);
                    for c in 0..3 {
                        let cov = t[c] * fa;
                        let src = p.color[c] * 255.0;
                        let dst = pixels[idx + c] as f32;
                        pixels[idx + c] =
                            ((src * cov + dst * da * (1.0 - cov)) / oa.max(1e-6)) as u8;
                    }
                    pixels[idx + 3] = (oa * 255.0) as u8;
                    continue;
                }
                // Source color + alpha per pixel: solid prims use SDF coverage,
                // color glyphs sample the RGBA atlas.
                let (src_rgb, sa) = if p.params[1] == KIND_COLOR_GLYPH || p.params[1] == KIND_IMAGE
                {
                    let t = color_glyph_texel(p, px as f32 + 0.5, py as f32 + 0.5, color_atlas);
                    ([t[0], t[1], t[2]], t[3] * p.color[3])
                } else {
                    let cov = coverage(p, px as f32 + 0.5, py as f32 + 0.5, atlas);
                    ([p.color[0], p.color[1], p.color[2]], p.color[3] * cov)
                };
                if sa <= 0.0 {
                    continue;
                }
                let idx = (py * w + px) * 4;
                let da = pixels[idx + 3] as f32 / 255.0;
                let oa = sa + da * (1.0 - sa);
                if oa <= 0.0 {
                    continue;
                }
                for c in 0..3 {
                    let src = src_rgb[c] * 255.0;
                    let dst = pixels[idx + c] as f32;
                    pixels[idx + c] = ((src * sa + dst * da * (1.0 - sa)) / oa) as u8;
                }
                pixels[idx + 3] = (oa * 255.0) as u8;
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_render_as_centred_vectors_and_hover_overrides_apply() {
        let mut root = Node {
            id: "root".into(),
            role: "row".into(),
            width: Some(120.0),
            height: Some(30.0),
            ..Default::default()
        };
        root.children.push(Node {
            id: "close".into(),
            role: "button".into(),
            label: "关闭".into(),
            width: Some(42.0),
            height: Some(30.0),
            icon: Some("close".into()),
            fg: Some([0.1, 0.1, 0.1, 1.0]),
            hover_bg: Some([0.9, 0.0, 0.0, 1.0]),
            hover_fg: Some([1.0, 1.0, 1.0, 1.0]),
            ..Default::default()
        });
        let mut fs = FontSystem::new();
        let mut sc = GlyphRasterizer::new();
        let mut atlas = Atlas::new();
        let mut color_atlas = Atlas::new_rgba();
        let mut cache = ShapeCache::new();
        let dl = build_display_list(
            &mut root,
            120,
            30,
            1.0,
            &mut fs,
            &mut sc,
            &mut atlas,
            &mut color_atlas,
            &mut cache,
            None,
            None,
            None,
            None,
        );
        let lines: Vec<&Prim> = dl
            .prims
            .iter()
            .filter(|p| p.params[1] == KIND_LINE)
            .collect();
        assert_eq!(lines.len(), 2, "close icon is two diagonal strokes");
        assert!(
            dl.prims.iter().all(|p| p.params[1] != KIND_GLYPH),
            "icon replaces the label text"
        );
        let xs: Vec<f32> = lines.iter().flat_map(|p| [p.params[2], p.seg[0]]).collect();
        let ys: Vec<f32> = lines.iter().flat_map(|p| [p.params[3], p.seg[1]]).collect();
        let (minx, maxx) = (
            xs.iter().copied().fold(f32::MAX, f32::min),
            xs.iter().copied().fold(f32::MIN, f32::max),
        );
        let (miny, maxy) = (
            ys.iter().copied().fold(f32::MAX, f32::min),
            ys.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!((minx + maxx) * 0.5 == 21.0, "icon is horizontally centred");
        assert!((miny + maxy) * 0.5 == 15.0, "icon is vertically centred");
        assert!(lines.iter().all(|p| p.color == [0.1, 0.1, 0.1, 1.0]));

        let dlh = build_display_list(
            &mut root,
            120,
            30,
            1.0,
            &mut fs,
            &mut sc,
            &mut atlas,
            &mut color_atlas,
            &mut cache,
            None,
            None,
            Some("close"),
            None,
        );
        let hover = dlh
            .prims
            .iter()
            .find(|p| p.params[1] == KIND_ROUNDRECT && p.color == [0.9, 0.0, 0.0, 1.0])
            .expect("hover_bg quad drawn");
        assert_eq!(hover.rect, [0.0, 0.0, 42.0, 30.0]);
        assert!(
            dlh.prims
                .iter()
                .filter(|p| p.params[1] == KIND_LINE)
                .all(|p| p.color == [1.0, 1.0, 1.0, 1.0]),
            "hover_fg recolors the icon strokes"
        );
    }

    #[test]
    fn intersect_clip_works() {
        assert_eq!(
            intersect_clip(None, [0.0, 0.0, 10.0, 10.0]),
            Some([0.0, 0.0, 10.0, 10.0])
        );
        assert_eq!(
            intersect_clip(Some([5.0, 5.0, 20.0, 20.0]), [0.0, 0.0, 10.0, 10.0]),
            Some([5.0, 5.0, 10.0, 10.0])
        );
        assert_eq!(
            intersect_clip(Some([50.0, 50.0, 60.0, 60.0]), [0.0, 0.0, 10.0, 10.0]),
            None
        );
    }

    #[test]
    fn liang_barsky_clips() {
        let c = [0.0, 0.0, 100.0, 100.0];
        assert!(clip_segment(-10.0, 50.0, 10.0, 50.0, c).is_some());
        assert!(clip_segment(-10.0, 50.0, -5.0, 50.0, c).is_none());
        let (x0, _, x1, _) = clip_segment(-10.0, 50.0, 110.0, 50.0, c).unwrap();
        assert_eq!((x0, x1), (0.0, 100.0));
    }

    #[test]
    fn clip_prim_remaps_glyph_uv() {
        let p = Prim {
            rect: [10.0, 10.0, 8.0, 8.0],
            color: [1.0; 4],
            params: [0.0, KIND_GLYPH, 0.0, 0.0],
            seg: [0.0, 0.0, 0.0, 0.0],
            uv: [0.0, 0.0, 1.0, 1.0],
        };
        let out = clip_prim(&p, Some([12.0, 10.0, 18.0, 18.0])).unwrap();
        assert_eq!(out.rect, [12.0, 10.0, 6.0, 8.0]);
        assert!(
            (out.uv[0] - 0.25).abs() < 1e-6,
            "u0 remapped to the surviving half"
        );
        assert!((out.uv[2] - 1.0).abs() < 1e-6);
        assert!(clip_prim(&p, Some([50.0, 50.0, 60.0, 60.0])).is_none());
    }

    fn sample_query<'a>(
        text: &'a str,
        spans: &'a [crate::model::TextSpan],
        rich: bool,
        base_fg: [u32; 4],
    ) -> ShapeQuery<'a> {
        ShapeQuery {
            text,
            size: 14f32.to_bits(),
            line_h: 18f32.to_bits(),
            width: Some(100f32.to_bits()),
            height: None,
            wrap_none: false,
            spans,
            base_fg,
            rich,
        }
    }

    #[test]
    fn emit_glyphs_snaps_origin_only() {
        // Subpixel masks are rasterized for the fractional glyph position; the
        // block origin must snap to an integer pixel while glyph cells keep their
        // integer offsets (rounding per glyph would shift the mask phase).
        let g = [
            Prim {
                rect: [3.0, 5.0, 8.0, 10.0],
                color: [1.0; 4],
                params: [0.0, KIND_SUBPIXEL_GLYPH, 0.0, 0.0],
                seg: [0.0; 4],
                uv: [0.0, 0.0, 0.1, 0.1],
            },
            Prim {
                rect: [13.0, 5.0, 8.0, 10.0],
                color: [1.0; 4],
                params: [0.0, KIND_SUBPIXEL_GLYPH, 0.0, 0.0],
                seg: [0.0; 4],
                uv: [0.0, 0.0, 0.1, 0.1],
            },
        ];
        let mut out = Vec::new();
        emit_glyphs(&mut out, &g, 10.4, 20.6, Some([0.5; 4]), None);
        assert_eq!(out[0].rect, [13.0, 26.0, 8.0, 10.0]);
        assert_eq!(out[1].rect, [23.0, 26.0, 8.0, 10.0], "spacing unchanged");
        assert_eq!(out[0].color, [0.5; 4]);
    }

    #[test]
    fn cpu_rasterizer_blends_subpixel_channels() {
        // RGB coverage (1, 0.5, 0) over a gray background must tint channels
        // independently (mirrors the GPU dual-source blend).
        let mut color = Atlas::new_rgba();
        let data = vec![255u8, 128, 0, 0]; // r, g, b coverage, unused
        let (ax, ay, w, h) = color.alloc_image("subpx", 1, 1, &data).unwrap();
        let p = Prim {
            rect: [0.0, 0.0, 1.0, 1.0],
            color: [1.0, 1.0, 1.0, 1.0],
            params: [0.0, KIND_SUBPIXEL_GLYPH, 0.0, 0.0],
            seg: [ax as f32, ay as f32, 0.0, 0.0],
            uv: color.uv(ax, ay, w, h),
        };
        let bg = Prim::quad(0.0, 0.0, 1.0, 1.0, 0.0, [0.2, 0.2, 0.2, 1.0]);
        let dl = DisplayList {
            prims: vec![bg, p],
            bg: [0.2, 0.2, 0.2, 1.0],
        };
        let px = rasterize_display_list(&dl, 1, 1, &Atlas::new(), &color);
        // bg 0.2 = 51; out = 255*c + 51*(1-c) -> r=255, g=153, b=51
        assert_eq!(&px[0..3], &[255, 153, 51]);
    }

    #[test]
    fn visual_nav_follows_bidi_visual_order() {
        // Pure RTL "אבג" displays left-to-right as גבא, so visual-order caret
        // stops run logical boundaries 3, 2, 1, 0.
        let stops = NAV_FONT.with(|f| {
            let mut f = f.borrow_mut();
            let fs = f.get_or_insert_with(FontSystem::new);
            let mut buf = Buffer::new_empty(Metrics::new(14.0, 19.0));
            {
                let mut b = buf.borrow_with(fs);
                b.set_size(Some(300.0), None);
                b.set_text(
                    "אבג",
                    Attrs::new().family(Family::SansSerif),
                    Shaping::Advanced,
                );
            }
            buf.shape_until_scroll(fs, true);
            caret_stops(&buf, "אבג")
        });
        let chars: Vec<usize> = stops.iter().map(|s| byte_to_char("אבג", s.byte)).collect();
        assert_eq!(chars, vec![3, 2, 1, 0], "visual stops for RTL run");
        assert!(
            stops.windows(2).all(|w| w[0].x <= w[1].x + 0.01),
            "stops are left-to-right"
        );

        // Left from the logical start moves visually left = logically forward.
        assert_eq!(
            visual_caret_move("אבג", 0, "left", false, 300.0, 14.0),
            Some(1)
        );
        assert_eq!(
            visual_caret_move("אבג", 3, "right", false, 300.0, 14.0),
            Some(2)
        );
        // Visual-left clamp at the logical end, visual-right clamp at logical start.
        assert_eq!(
            visual_caret_move("אבג", 3, "left", false, 300.0, 14.0),
            Some(3)
        );
        assert_eq!(
            visual_caret_move("אבג", 0, "right", false, 300.0, 14.0),
            Some(0)
        );

        // LTR text keeps ordinary left/right stepping and home/end.
        assert_eq!(
            visual_caret_move("hello", 2, "left", false, 300.0, 14.0),
            Some(1)
        );
        assert_eq!(
            visual_caret_move("hello", 2, "right", false, 300.0, 14.0),
            Some(3)
        );
        assert_eq!(
            visual_caret_move("hello", 2, "home", false, 300.0, 14.0),
            Some(0)
        );
        assert_eq!(
            visual_caret_move("hello", 2, "end", false, 300.0, 14.0),
            Some(5)
        );
    }

    #[test]
    fn visual_up_down_tracks_visual_column_across_wrapped_lines() {
        // Two hard lines; up/down keeps the visual column, not the logical column.
        let value = "abcdefgh\n12345678";
        assert_eq!(
            visual_caret_move(value, 12, "up", true, 400.0, 14.0),
            Some(3)
        );
        assert_eq!(
            visual_caret_move(value, 3, "down", true, 400.0, 14.0),
            Some(12)
        );
        // Home/end are visual line ends.
        assert_eq!(
            visual_caret_move(value, 12, "home", true, 400.0, 14.0),
            Some(9)
        );
        assert_eq!(
            visual_caret_move(value, 3, "end", true, 400.0, 14.0),
            Some(8)
        );
        // Soft wrap: a long single line wraps into visual lines at the text width.
        let long = "word ".repeat(30);
        let down = visual_caret_move(&long, 0, "down", true, 120.0, 14.0).unwrap();
        assert!(
            down > 0 && down < 30,
            "down lands on next wrapped visual line: {down}"
        );
        assert_eq!(
            visual_caret_move(&long, down, "up", true, 120.0, 14.0),
            Some(0)
        );
    }

    #[test]
    fn highlight_rects_map_multiline_offsets_to_their_own_line() {
        // A selection on the second paragraph must highlight only that line's glyphs.
        let text = "first line\nsecond line";
        let (buf, rects) = NAV_FONT.with(|f| {
            let mut f = f.borrow_mut();
            let fs = f.get_or_insert_with(FontSystem::new);
            let mut buf = Buffer::new_empty(Metrics::new(14.0, 19.0));
            {
                let mut b = buf.borrow_with(fs);
                b.set_size(Some(400.0), None);
                b.set_text(
                    text,
                    Attrs::new().family(Family::SansSerif),
                    Shaping::Advanced,
                );
            }
            buf.shape_until_scroll(fs, true);
            let r = highlight_rects(&buf, text, 11, 17, 0.0, 0.0, 19.0);
            (buf, r)
        });
        assert_eq!(rects.len(), 1, "second line only: {rects:?}");
        assert!(
            (rects[0][1] - 1.0).abs() < 0.01 || rects[0][1] > 19.0,
            "on line 2: {:?}",
            rects[0]
        );
        assert!(rects[0][1] >= 19.0, "highlight on the second visual line");
        drop(buf);
    }

    #[test]
    fn fresh_atlases_have_unique_generations() {
        // Headless render_png builds new atlases each call while the process-wide
        // ShapeCache persists; every new atlas must invalidate cached glyph prims.
        let a = Atlas::new();
        let b = Atlas::new();
        let c = Atlas::new_rgba();
        let d = Atlas::new_rgba();
        let mut gens = vec![a.generation, b.generation, c.generation, d.generation];
        gens.sort_unstable();
        gens.dedup();
        assert_eq!(
            gens.len(),
            4,
            "each atlas instance needs a unique generation"
        );
    }

    #[test]
    fn shape_query_matches_its_stored_key_fieldwise() {
        let spans = [crate::model::TextSpan {
            start: 0,
            end: 2,
            fg: Some([1.0, 0.0, 0.0, 1.0]),
            bold: true,
        }];
        let q = sample_query("Hello", &spans, true, [9, 8, 7, 6]);
        let k = q.to_key();
        assert!(
            q.matches(&k),
            "the stored key must match the query that made it"
        );

        let mut changed = k.clone();
        changed.text = "Hellp".into();
        assert!(!q.matches(&changed), "text is part of the identity");
        let mut changed = k.clone();
        changed.size += 1;
        assert!(!q.matches(&changed));
        let mut changed = k.clone();
        changed.width = None;
        assert!(!q.matches(&changed));
        let mut changed = k.clone();
        changed.spans[0].3 = false;
        assert!(!q.matches(&changed), "bold is part of the identity");
        let mut changed = k.clone();
        changed.spans[0].2 = None;
        assert!(!q.matches(&changed), "span color is part of the identity");
        let mut changed = k.clone();
        changed.base_fg[0] = 0;
        assert!(
            !q.matches(&changed),
            "rich base color is part of the identity"
        );
        let mut changed = k.clone();
        changed.rich = false;
        assert!(
            !q.matches(&changed),
            "plain vs rich shaping must never alias"
        );

        // Same fields -> same bucket hash; plain text with no spans is distinct.
        let q2 = sample_query("Hello", &spans, true, [9, 8, 7, 6]);
        assert_eq!(q.hash64(), q2.hash64());
        let plain = sample_query("Hello", &[], false, [9, 8, 7, 6]);
        assert!(plain.matches(&plain.to_key()));
        assert!(!plain.matches(&k));
    }
}
