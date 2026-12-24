//! wgpu surface, pipelines, shaders and per-frame GPU submission.

use super::*;

/// Single-pass instanced SDF uber-quad + glyph atlas shader (shared part).
/// Subpixel text coverage needs per-channel blending: the fragment shader then
/// writes two outputs (`@blend_src(0/1)`) and the pipeline blends with
/// `One / OneMinusSrc1`. Adapters without dual-source blending use `FS_SINGLE`,
/// which folds the RGB coverage into one alpha value.
pub(super) const SHADER_HEAD: &str = r#"
struct Prim {
  rect: vec4<f32>,
  color: vec4<f32>,
  params: vec4<f32>,
  seg: vec4<f32>,
  uv: vec4<f32>,
};
struct Uniforms {
  viewport: vec2<f32>,
  _pad: vec2<f32>,
};
@group(0) @binding(0) var atlas_tex: texture_2d<f32>;
@group(0) @binding(1) var atlas_samp: sampler;
@group(0) @binding(2) var<uniform> u: Uniforms;
@group(0) @binding(3) var color_tex: texture_2d<f32>;
@group(0) @binding(4) var color_samp: sampler;

struct VO {
  @builtin(position) pos: vec4<f32>,
  @location(0) local: vec2<f32>,
  @location(1) rect: vec4<f32>,
  @location(2) color: vec4<f32>,
  @location(3) params: vec4<f32>,
  @location(4) seg: vec4<f32>,
  @location(5) uv: vec4<f32>,
};

@vertex fn vs(
  @builtin(vertex_index) vi: u32,
  @location(0) rect: vec4<f32>,
  @location(1) color: vec4<f32>,
  @location(2) params: vec4<f32>,
  @location(3) seg: vec4<f32>,
  @location(4) uv: vec4<f32>,
) -> VO {
  var corners = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
    vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
  // Only SDF shapes (rounded rects and lines) need a 2px skirt to evaluate
  // their analytic coverage outside the rect. Textured prims (glyph masks,
  // colour/subpixel glyphs, images) must cover exactly their rect: any skirt
  // clamps the texture to the cell edge and smears the outermost AA texel
  // row/column outward, which shows up as fuzzy glyph tops/bottoms.
  let margin = select(0.0, 2.0, params.y < 1.5);
  let c = corners[vi];
  let lp = rect.xy - vec2<f32>(margin) + (rect.zw + vec2<f32>(margin * 2.0)) * c;
  let ndc = vec2<f32>(lp.x / u.viewport.x * 2.0 - 1.0, 1.0 - lp.y / u.viewport.y * 2.0);
  var o: VO;
  o.pos = vec4<f32>(ndc, 0.0, 1.0);
  o.local = lp;
  o.rect = rect;
  o.color = color;
  o.params = params;
  o.seg = seg;
  o.uv = uv;
  return o;
}

fn sdf_cov(i: VO) -> f32 {
  let kind = i.params.y;
  if (kind < 0.5) {
    let r = min(i.params.x, min(i.rect.z, i.rect.w) * 0.5);
    let q = abs(i.local - (i.rect.xy + i.rect.zw * 0.5)) - (i.rect.zw * 0.5 - vec2<f32>(r));
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    return clamp(0.5 - d, 0.0, 1.0);
  }
  if (kind < 1.5) {
    let a = i.params.zw;
    let b = i.seg.xy;
    let pa = i.local - a;
    let ba = b - a;
    let t = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    let d = length(pa - ba * t) - i.seg.z * 0.5;
    return clamp(0.5 - d, 0.0, 1.0);
  }
  if (kind < 2.5) {
    let t = clamp((i.local - i.rect.xy) / max(i.rect.zw, vec2<f32>(0.001)), vec2<f32>(0.0), vec2<f32>(1.0));
    let uv = mix(i.uv.xy, i.uv.zw, t);
    return textureSample(atlas_tex, atlas_samp, uv).r;
  }
  return 0.0;
}

fn atlas_uv(i: VO) -> vec2<f32> {
  let t = clamp((i.local - i.rect.xy) / max(i.rect.zw, vec2<f32>(0.001)), vec2<f32>(0.0), vec2<f32>(1.0));
  return mix(i.uv.xy, i.uv.zw, t);
}
"#;

/// Dual-source variant: output 0 is premultiplied color, output 1 is the
/// per-channel alpha used by `OneMinusSrc1`.
pub(super) const FS_DUAL: &str = r#"
struct FragOut {
  @location(0) @blend_src(0) color: vec4<f32>,
  @location(0) @blend_src(1) alpha: vec4<f32>,
};
@fragment fn fs(i: VO) -> FragOut {
  let kind = i.params.y;
  var out: FragOut;
  if (kind < 4.5) {
    let a = sdf_cov(i) * i.color.a;
    let c = i.color.rgb * a;
    let t = clamp((i.local - i.rect.xy) / max(i.rect.zw, vec2<f32>(0.001)), vec2<f32>(0.0), vec2<f32>(1.0));
    if (kind > 2.5 && kind < 3.5) {
      // Color glyph (emoji): texture alpha modulates the prim alpha.
      let tc = textureSample(color_tex, color_samp, mix(i.uv.xy, i.uv.zw, t));
      let ca = tc.a * i.color.a;
      out.color = vec4<f32>(tc.rgb * ca, ca);
      out.alpha = vec4<f32>(ca, ca, ca, ca);
      return out;
    }
    out.color = vec4<f32>(c, a);
    out.alpha = vec4<f32>(a, a, a, a);
    return out;
  }
  if (kind < 5.5) {
    // Subpixel glyph: RGB coverage from the RGBA atlas.
    let cov = textureSample(color_tex, color_samp, atlas_uv(i)).rgb;
    let a = max(cov.r, max(cov.g, cov.b)) * i.color.a;
    out.color = vec4<f32>(i.color.rgb * cov * i.color.a, a);
    out.alpha = vec4<f32>(cov * i.color.a, a);
    return out;
  }
  // Image: RGBA atlas, prim alpha modulates.
  let tc = textureSample(color_tex, color_samp, atlas_uv(i));
  let ca = tc.a * i.color.a;
  out.color = vec4<f32>(tc.rgb * ca, ca);
  out.alpha = vec4<f32>(ca, ca, ca, ca);
  return out;
}
"#;

/// Fallback without dual-source blending: standard source-over alpha; subpixel
/// coverage collapses to its average.
pub(super) const FS_SINGLE: &str = r#"
@fragment fn fs(i: VO) -> @location(0) vec4<f32> {
  let kind = i.params.y;
  if (kind < 4.5) {
    let t = clamp((i.local - i.rect.xy) / max(i.rect.zw, vec2<f32>(0.001)), vec2<f32>(0.0), vec2<f32>(1.0));
    if (kind > 2.5 && kind < 3.5) {
      let tc = textureSample(color_tex, color_samp, mix(i.uv.xy, i.uv.zw, t));
      return vec4<f32>(tc.rgb, tc.a * i.color.a);
    }
    return vec4<f32>(i.color.rgb, sdf_cov(i) * i.color.a);
  }
  if (kind < 5.5) {
    let cov = textureSample(color_tex, color_samp, atlas_uv(i)).rgb;
    let a = (cov.r + cov.g + cov.b) / 3.0 * i.color.a;
    return vec4<f32>(i.color.rgb, a);
  }
  let tc = textureSample(color_tex, color_samp, atlas_uv(i));
  return vec4<f32>(tc.rgb, tc.a * i.color.a);
}
"#;

/// Upload the dirty texel region of an atlas (rows keep their full stride).
pub(super) fn upload_atlas(queue: &wgpu::Queue, texture: &wgpu::Texture, atlas: &mut Atlas) {
    let Some([x0, y0, x1, y1]) = atlas.take_dirty() else {
        return;
    };
    let ch = atlas.channels as usize;
    let stride = ATLAS_SIZE as usize * ch;
    let offset = y0 as usize * stride + x0 as usize * ch;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        &atlas.data[offset..],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(ATLAS_SIZE * atlas.channels),
            rows_per_image: Some(ATLAS_SIZE),
        },
        wgpu::Extent3d {
            width: x1 - x0,
            height: y1 - y0,
            depth_or_array_layers: 1,
        },
    );
}

/// Last window configuration applied to the live OS window (diffed on wake).
#[derive(Clone)]
pub(super) struct AppliedWindow {
    pub(super) title: String,
    pub(super) size: (u32, u32),
    pub(super) min: Option<(u32, u32)>,
    pub(super) resizable: bool,
    pub(super) decorations: bool,
    pub(super) topmost: bool,
    pub(super) center: u64,
    pub(super) icon: u64,
}

pub(super) struct Gpu {
    pub(super) window: Arc<Window>,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) surface: wgpu::Surface<'static>,
    pub(super) config: wgpu::SurfaceConfiguration,
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) atlas_texture: wgpu::Texture,
    pub(super) atlas: Atlas,
    pub(super) color_texture: wgpu::Texture,
    pub(super) color_atlas: Atlas,
    pub(super) instance_buffer: wgpu::Buffer,
    pub(super) instance_capacity: usize,
    pub(super) uniform_buffer: wgpu::Buffer,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) font_system: FontSystem,
    pub(super) glyph_raster: crate::display::GlyphRasterizer,
    pub(super) shape_cache: ShapeCache,
    pub(super) ax: accesskit_winit::Adapter,
    /// Reused instance buffer (capacity kept across frames).
    pub(super) prim_buf: Vec<Prim>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) applied: AppliedWindow,
    /// Center again once a pending size request has been applied.
    pub(super) pending_center: bool,
}

impl Gpu {
    pub(super) async fn new(
        window: Arc<Window>,
        ax: accesskit_winit::Adapter,
        state: &AppState,
    ) -> Result<Self, String> {
        let mut idesc = wgpu::InstanceDescriptor::new_without_display_handle();
        if let Ok(b) = std::env::var("HINOKI_BACKEND") {
            idesc.backends = wgpu::Backends::from_comma_list(&b);
        }
        let instance = wgpu::Instance::new(idesc);
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: cfg!(target_os = "windows")
                    && std::env::var("HINOKI_GPU").as_deref() != Ok("hardware"),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        {
            let info = adapter.get_info();
            let dual_src = adapter
                .features()
                .contains(wgpu::Features::DUAL_SOURCE_BLENDING);
            *state.gpu_info.lock().unwrap() = format!(
                "{} · {:?} · {:?}{}",
                info.name,
                info.backend,
                info.device_type,
                if dual_src {
                    ""
                } else {
                    " · no dual-source blending"
                }
            );
        }
        // Dual-source blending gives ClearType-style per-channel alpha for
        // subpixel glyph coverage. Supported by DX12/Vulkan/Metal adapters
        // (WARP included); WebGPU in browsers and some software adapters lack
        // it and fall back to the single-source shader.
        vdbg(&format!("adapter: {:?}", adapter.get_info()));
        let mut dual = adapter
            .features()
            .contains(wgpu::Features::DUAL_SOURCE_BLENDING);
        if std::env::var_os("HINOKI_NO_DUAL").is_some() {
            dual = false;
        }
        vdbg(&format!("request_device dual={dual}..."));
        let desc = wgpu::DeviceDescriptor {
            required_features: if dual {
                wgpu::Features::DUAL_SOURCE_BLENDING
            } else {
                wgpu::Features::empty()
            },
            ..Default::default()
        };
        let (device, queue) = match adapter.request_device(&desc).await {
            Ok(pair) => pair,
            Err(e) if dual => {
                let _ = e;
                dual = false;
                adapter
                    .request_device(&wgpu::DeviceDescriptor::default())
                    .await
                    .map_err(|e| e.to_string())?
            }
            Err(e) => return Err(e.to_string()),
        };
        vdbg("device ok");
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or("no surface config")?;
        // Keep sRGB color values untouched so GPU output matches the headless rasterizer exactly.
        config.format = match config.format {
            wgpu::TextureFormat::Bgra8UnormSrgb => wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb => wgpu::TextureFormat::Rgba8Unorm,
            other => other,
        };
        surface.configure(&device, &config);

        let shader_src = format!(
            "{}{}{}",
            if dual {
                "enable dual_source_blending;\n"
            } else {
                ""
            },
            SHADER_HEAD,
            if dual { FS_DUAL } else { FS_SINGLE },
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hinoki-sdf-uberquad"),
            source: wgpu::ShaderSource::Wgsl(shader_src.into()),
        });
        let attributes = &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 16,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 32,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 48,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 64,
                shader_location: 4,
            },
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hinoki-sdf-uberquad"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Prim>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(if dual {
                        // out = S0 + D * (1 - S1) per channel: S0 is premultiplied color.
                        wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrc1,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrc1Alpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }
                    } else {
                        wgpu::BlendState::ALPHA_BLENDING
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        vdbg("pipeline ok");
        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hinoki-glyph-atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let color_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hinoki-color-atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hinoki-atlas-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hinoki-uniforms"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hinoki-atlas-bg"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas_texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &color_texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let instance_capacity = 4 * 1024;
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hinoki-prims"),
            size: instance_capacity as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        vdbg("Gpu::new done");
        let cfg = state.win_cfg.lock().unwrap().clone();
        let applied = AppliedWindow {
            title: cfg.title,
            size: (cfg.width, cfg.height),
            min: cfg.min_width.zip(cfg.min_height),
            resizable: cfg.resizable,
            decorations: cfg.decorations,
            topmost: cfg.topmost,
            center: cfg.center_gen,
            icon: cfg.icon.as_ref().map(|i| i.generation).unwrap_or(0),
        };
        Ok(Self {
            window,
            device,
            queue,
            surface,
            config,
            pipeline,
            atlas_texture,
            atlas: Atlas::new(),
            color_texture,
            color_atlas: Atlas::new_rgba(),
            instance_buffer,
            instance_capacity,
            uniform_buffer,
            bind_group,
            font_system: new_font_system(state),
            glyph_raster: crate::display::GlyphRasterizer::new(),
            shape_cache: ShapeCache::new(),
            prim_buf: Vec::with_capacity(256),
            ax,
            width,
            height,
            applied,
            pending_center: false,
        })
    }

    /// First-frame window setup (before the window becomes visible): icon and
    /// initial centering requested before `start()`.
    pub(super) fn finish_init(&mut self, state: &AppState) {
        let icon = state.win_cfg.lock().unwrap().icon.clone();
        if let Some(ic) = icon {
            if let Ok(ic) = Icon::from_rgba(ic.rgba.clone(), ic.width, ic.height) {
                self.window.set_window_icon(Some(ic));
            }
        }
        if self.applied.center > 0 {
            center_on_monitor(&self.window);
            self.pending_center = false;
        }
        sync_win_state(&self.window, state);
    }

    /// Apply any declarative window-config changes since the last pass.
    pub(super) fn apply_window_config(&mut self, state: &AppState) {
        let cfg = state.win_cfg.lock().unwrap().clone();
        if cfg.title != self.applied.title {
            self.window.set_title(&cfg.title);
            self.applied.title = cfg.title;
        }
        let mut size_changed = false;
        if (cfg.width, cfg.height) != self.applied.size {
            if !self.window.is_maximized() && !self.window.is_minimized().unwrap_or(false) {
                let _ = self
                    .window
                    .request_inner_size(LogicalSize::new(cfg.width as f64, cfg.height as f64));
            }
            self.applied.size = (cfg.width, cfg.height);
            size_changed = true;
        }
        let min = cfg.min_width.zip(cfg.min_height);
        if min != self.applied.min {
            self.window
                .set_min_inner_size(min.map(|(w, h)| LogicalSize::new(w as f64, h as f64)));
            self.applied.min = min;
        }
        if cfg.resizable != self.applied.resizable {
            self.window.set_resizable(cfg.resizable);
            self.applied.resizable = cfg.resizable;
        }
        if cfg.decorations != self.applied.decorations {
            self.window.set_decorations(cfg.decorations);
            self.applied.decorations = cfg.decorations;
        }
        if cfg.topmost != self.applied.topmost {
            self.window.set_window_level(if cfg.topmost {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
            self.applied.topmost = cfg.topmost;
        }
        let icon_gen = cfg.icon.as_ref().map(|i| i.generation).unwrap_or(0);
        if icon_gen != self.applied.icon {
            let icon = cfg
                .icon
                .as_ref()
                .and_then(|i| Icon::from_rgba(i.rgba.clone(), i.width, i.height).ok());
            self.window.set_window_icon(icon);
            self.applied.icon = icon_gen;
        }
        if cfg.center_gen != self.applied.center {
            self.applied.center = cfg.center_gen;
            if size_changed {
                self.pending_center = true;
            } else {
                center_on_monitor(&self.window);
            }
        }
    }

    /// Run queued window commands; returns true when the window should close.
    pub(super) fn apply_window_cmds(&mut self, state: &AppState) -> bool {
        let cmds: Vec<String> = std::mem::take(&mut *state.win_cmds.lock().unwrap());
        let mut closed = false;
        for cmd in cmds {
            match cmd.as_str() {
                "minimize" => self.window.set_minimized(true),
                "maximize" => {
                    self.window.set_minimized(false);
                    self.window.set_maximized(true);
                }
                "restore" => {
                    self.window.set_minimized(false);
                    self.window.set_maximized(false);
                }
                "toggle_maximize" => {
                    if self.window.is_maximized() {
                        self.window.set_maximized(false);
                    } else {
                        self.window.set_minimized(false);
                        self.window.set_maximized(true);
                    }
                }
                "close" => closed = true,
                _ => {}
            }
        }
        sync_win_state(&self.window, state);
        closed
    }

    pub(super) fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    pub(super) fn draw(&mut self, state: &AppState, hover: Option<&str>, pointer: (f32, f32)) {
        *state.viewport.write().unwrap() = (self.width, self.height);
        *state.ax_scale.lock().unwrap() = self.window.scale_factor();
        // Dirty-frame gating: idle windows do zero CPU work and zero GPU submission.
        if !state.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        let scale = self.window.scale_factor() as f32;
        let focus = state.focus.lock().unwrap().clone();
        let ime = state.ime.lock().unwrap().clone();
        // Hover/tooltip repaints reuse the layout computed for the current tree
        // version: only prim emission runs, not the full measure/layout pass.
        let mut prims = std::mem::take(&mut self.prim_buf);
        let bg = {
            let mut tree = state.tree.write().unwrap();
            state.ensure_layout(&mut tree, self.width, self.height, scale);
            build_prims(
                &tree,
                self.width,
                self.height,
                scale,
                &mut self.font_system,
                &mut self.glyph_raster,
                &mut self.atlas,
                &mut self.color_atlas,
                &mut self.shape_cache,
                focus.as_deref(),
                Some(&ime),
                hover,
                Some(pointer),
                &mut prims,
            )
        };
        state.draw_count.fetch_add(1, Ordering::SeqCst);
        state.prim_count.store(prims.len(), Ordering::SeqCst);

        // Upload only the atlas regions touched by new glyphs (full-stride rows).
        upload_atlas(&self.queue, &self.atlas_texture, &mut self.atlas);
        upload_atlas(&self.queue, &self.color_texture, &mut self.color_atlas);
        self.queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::cast_slice(&[self.width as f32, self.height as f32, 0.0f32, 0.0f32]),
        );

        let bytes = bytemuck::cast_slice(&prims);
        if bytes.len() > self.instance_capacity {
            self.instance_capacity = (bytes.len() * 2).max(4 * 1024);
            self.instance_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hinoki-prims"),
                size: self.instance_capacity as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.queue.write_buffer(&self.instance_buffer, 0, bytes);
        self.prim_buf = prims;

        let current = self.surface.get_current_texture();
        let tex = match current {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                state.dirty.store(true, Ordering::SeqCst);
                self.resize(self.width, self.height);
                self.window.request_redraw();
                return;
            }
            _ => return,
        };
        let view = tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0] as f64,
                            g: bg[1] as f64,
                            b: bg[2] as f64,
                            a: bg[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
            pass.draw(0..6, 0..self.prim_buf.len() as u32);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(tex);
    }
}
