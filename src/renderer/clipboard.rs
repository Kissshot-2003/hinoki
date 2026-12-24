//! Clipboard read/write: OS clipboard on desktop (arboard + in-memory
//! fallback), `navigator.clipboard` mirror on wasm.

use super::*;

pub(super) static CLIP_FALLBACK: OnceLock<Mutex<String>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn clipboard_write(text: &str) {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_owned());
    }
    match CLIP_FALLBACK.get() {
        Some(m) => *m.lock().unwrap() = text.to_owned(),
        None => {
            let _ = CLIP_FALLBACK.set(Mutex::new(text.to_owned()));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn clipboard_read() -> String {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        if let Ok(s) = cb.get_text() {
            return s;
        }
    }
    CLIP_FALLBACK
        .get()
        .map(|m| m.lock().unwrap().clone())
        .unwrap_or_default()
}

// Browser clipboard: `navigator.clipboard` is async and gesture-gated, so the
// synchronous copy path mirrors into CLIP_FALLBACK and asks the browser to
// update the real clipboard in the background; paste returns the mirror and
// refreshes it asynchronously for the next paste (browser-read content lands
// one paste later).
#[cfg(target_arch = "wasm32")]
pub(super) fn clipboard_write(text: &str) {
    match CLIP_FALLBACK.get() {
        Some(m) => *m.lock().unwrap() = text.to_owned(),
        None => {
            let _ = CLIP_FALLBACK.set(Mutex::new(text.to_owned()));
        }
    }
    if let Some(clip) = browser_clipboard() {
        let t = text.to_owned();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(clip.write_text(&t)).await;
        });
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn clipboard_read() -> String {
    if let Some(clip) = browser_clipboard() {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(js) = wasm_bindgen_futures::JsFuture::from(clip.read_text()).await {
                if let Some(s) = js.as_string() {
                    if let Some(m) = CLIP_FALLBACK.get() {
                        *m.lock().unwrap() = s;
                    }
                }
            }
        });
    }
    CLIP_FALLBACK
        .get()
        .map(|m| m.lock().unwrap().clone())
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn browser_clipboard() -> Option<web_sys::Clipboard> {
    web_sys::window().map(|w| w.navigator().clipboard())
}
