//! Declarative OS-window configuration: title, size, decorations, stacking,
//! icon, center/action queue and frameless drag/resize helpers.

use super::*;

/// Raw RGBA icon supplied through `App.set_window_icon`; `generation` lets the
/// window loop notice a replacement without comparing pixel buffers.
#[derive(Clone)]
pub struct WindowIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub generation: u64,
}

/// Everything the framework owns about the OS window. Frameless apps draw
/// their own title bar/resize band; the framework still owns title, icon,
/// size/min size, stacking and window commands so no native calls are needed.
#[derive(Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub min_width: Option<u32>,
    pub min_height: Option<u32>,
    pub resizable: bool,
    pub decorations: bool,
    pub topmost: bool,
    /// Bumped by every `center_window()` request (one-shot per value).
    pub center_gen: u64,
    pub icon: Option<Arc<WindowIcon>>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Hinoki · Rust wgpu + Python".into(),
            width: 960,
            height: 640,
            min_width: None,
            min_height: None,
            resizable: true,
            decorations: true,
            topmost: false,
            center_gen: 0,
            icon: None,
        }
    }
}

pub(super) static NEXT_ICON_GEN: AtomicU64 = AtomicU64::new(1);

/// Window commands accepted by `App.window_action`.
pub const WINDOW_ACTIONS: [&str; 5] = [
    "minimize",
    "maximize",
    "restore",
    "toggle_maximize",
    "close",
];

pub fn set_window_title(state: &AppState, title: String) {
    state.win_cfg.lock().unwrap().title = title;
    state.notify();
}

pub fn set_window_size(state: &AppState, width: u32, height: u32) {
    let mut cfg = state.win_cfg.lock().unwrap();
    cfg.width = width.max(1);
    cfg.height = height.max(1);
    drop(cfg);
    state.notify();
}

pub fn set_window_min_size(state: &AppState, width: Option<u32>, height: Option<u32>) {
    let mut cfg = state.win_cfg.lock().unwrap();
    cfg.min_width = width.filter(|v| *v > 0);
    cfg.min_height = height.filter(|v| *v > 0);
    drop(cfg);
    state.notify();
}

pub fn set_window_decorations(state: &AppState, enabled: bool) {
    state.win_cfg.lock().unwrap().decorations = enabled;
    state.notify();
}

pub fn set_window_resizable(state: &AppState, enabled: bool) {
    state.win_cfg.lock().unwrap().resizable = enabled;
    state.notify();
}

pub fn set_window_topmost(state: &AppState, enabled: bool) {
    state.win_cfg.lock().unwrap().topmost = enabled;
    state.notify();
}

pub fn center_window_now(state: &AppState) {
    state.win_cfg.lock().unwrap().center_gen += 1;
    state.notify();
}

/// Queue a window command (minimize/maximize/restore/toggle_maximize/close).
pub fn queue_window_action(state: &AppState, action: &str) -> Result<(), String> {
    if !WINDOW_ACTIONS.contains(&action) {
        return Err(format!("unknown window action: {action}"));
    }
    state.win_cmds.lock().unwrap().push(action.to_owned());
    state.notify();
    Ok(())
}

/// Decode a PNG into tightly packed RGBA8 (window icons).
pub fn decode_png_rgba(data: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("bad png: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("png too large")?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("bad png: {e}"))?;
    let src = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => src
            .chunks(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => src
            .chunks(2)
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed png not supported".into()),
    };
    Ok((info.width, info.height, rgba))
}

pub fn set_window_icon(state: &AppState, path: &str) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| format!("cannot read icon {path}: {e}"))?;
    let (width, height, rgba) = decode_png_rgba(&data)?;
    let gen = NEXT_ICON_GEN.fetch_add(1, Ordering::SeqCst);
    state.win_cfg.lock().unwrap().icon = Some(Arc::new(WindowIcon {
        width,
        height,
        rgba,
        generation: gen,
    }));
    state.notify();
    Ok(())
}

/// Center the window (with its current outer size) on its current monitor.
pub(super) fn center_on_monitor(window: &Window) {
    let Some(mon) = window
        .current_monitor()
        .or_else(|| window.primary_monitor())
    else {
        return;
    };
    let msize = mon.size();
    let mpos = mon.position();
    let outer = window.outer_size();
    let x = mpos.x + (msize.width.saturating_sub(outer.width)) as i32 / 2;
    let y = mpos.y + (msize.height.saturating_sub(outer.height)) as i32 / 2;
    window.set_outer_position(PhysicalPosition::new(x, y));
}

pub(super) fn sync_win_state(window: &Window, state: &AppState) {
    let s = if window.is_minimized().unwrap_or(false) {
        "minimized"
    } else if window.is_maximized() {
        "maximized"
    } else {
        "normal"
    };
    *state.win_state.lock().unwrap() = s.to_owned();
}

/// Resize edge under a pointer for a frameless, resizable window.
pub(super) fn edge_resize_dir(x: f32, y: f32, w: f32, h: f32, band: f32) -> Option<&'static str> {
    let left = x < band;
    let right = x > w - band;
    let top = y < band;
    let bottom = y > h - band;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some("nw"),
        (_, true, true, _) => Some("ne"),
        (true, _, _, true) => Some("sw"),
        (_, true, _, true) => Some("se"),
        (true, _, _, _) => Some("w"),
        (_, true, _, _) => Some("e"),
        (_, _, true, _) => Some("n"),
        (_, _, _, true) => Some("s"),
        _ => None,
    }
}

pub(super) fn resize_direction(dir: &str) -> Option<ResizeDirection> {
    Some(match dir {
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

pub(super) fn resize_cursor(dir: &str) -> CursorIcon {
    match dir {
        "e" => CursorIcon::EResize,
        "w" => CursorIcon::WResize,
        "n" => CursorIcon::NResize,
        "s" => CursorIcon::SResize,
        "ne" => CursorIcon::NeResize,
        "nw" => CursorIcon::NwResize,
        "se" => CursorIcon::SeResize,
        "sw" => CursorIcon::SwResize,
        _ => CursorIcon::Default,
    }
}

/// Stage diagnostics for GPU/backend debugging; silent unless HINOKI_DEBUG is set.
#[inline]
pub fn vdbg(msg: &str) {
    if std::env::var_os("HINOKI_DEBUG").is_some() {
        eprintln!("[hinoki] {msg}");
    }
}

/// Pointer feedback per hovered role: text caret over inputs, hand over clickables.
pub(super) fn cursor_icon_for(role: Option<&str>) -> CursorIcon {
    match role {
        Some("input") => CursorIcon::Text,
        Some("button" | "link" | "checkbox" | "switch" | "radio" | "slider" | "tab") => {
            CursorIcon::Pointer
        }
        _ => CursorIcon::Default,
    }
}

/// OS window attributes for a first-time window, from the app's window config.
pub(super) fn window_attributes(cfg: &WindowConfig) -> winit::window::WindowAttributes {
    let mut attrs = Window::default_attributes()
        .with_title(cfg.title.clone())
        .with_inner_size(LogicalSize::new(cfg.width as f64, cfg.height as f64))
        .with_resizable(cfg.resizable)
        .with_decorations(cfg.decorations)
        .with_visible(false);
    if let (Some(mw), Some(mh)) = (cfg.min_width, cfg.min_height) {
        attrs = attrs.with_min_inner_size(LogicalSize::new(mw as f64, mh as f64));
    }
    if cfg.topmost {
        attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
    }
    attrs
}
