//! Smartwatch mode configuration, touch keyboard event bridge, and runtime helpers
//! (Microwear ULTRA Ai 3 5G / AsteroidOS, 412x502 AMOLED).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Native logical width of the AI35G AMOLED panel (pixels at scale 1.0).
pub const SCREEN_WIDTH: f32 = 412.0;
/// Native logical height of the AI35G AMOLED panel (pixels at scale 1.0).
pub const SCREEN_HEIGHT: f32 = 502.0;

/// Width ceiling below which the interface switches to watch-tuned density,
/// touch ergonomics, and compact chrome even if launched without `--watch`.
pub const COMPACT_WIDTH: f32 = 460.0;

/// Decoded image pixel cache budget in watch mode (16 MiB vs 48 MiB on desktop)
/// to stay light inside the watch's 1.78 GiB RAM.
pub const IMAGE_CACHE_BUDGET: usize = 16 * 1024 * 1024;

static RUNTIME_WATCH: AtomicBool = AtomicBool::new(false);
static PENDING_EVENTS: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());
static PENDING_REFOCUS: Mutex<Option<egui::Id>> = Mutex::new(None);

/// Enables watch mode from CLI (`--watch`) or environment (`ZAPFAST_WATCH=1`).
pub fn init(cli_watch: bool) {
    let env_watch = std::env::var("ZAPFAST_WATCH")
        .map(|v| matches!(v.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false);
    if cfg!(feature = "watch") || cli_watch || env_watch {
        RUNTIME_WATCH.store(true, Ordering::Relaxed);
    }
}

/// Whether ZapFast is running in smartwatch mode.
#[inline]
pub fn enabled() -> bool {
    cfg!(feature = "watch") || RUNTIME_WATCH.load(Ordering::Relaxed)
}

/// Whether the current viewport should use compact watch layout adjustments.
#[inline]
pub fn active(ctx: &egui::Context) -> bool {
    enabled() || ctx.content_rect().width() <= COMPACT_WIDTH
}

/// Queues text from the on-screen watch keyboard to be delivered into `RawInput`
/// on the next frame, keeping the target `TextEdit` focused.
pub fn push_text(target: egui::Id, text: impl Into<String>) {
    if let Ok(mut queue) = PENDING_EVENTS.lock() {
        queue.push(egui::Event::Text(text.into()));
    }
    request_refocus(target);
}

/// Queues a synthetic key press/release (Backspace, Enter, etc.) from the watch
/// keyboard to be delivered into `RawInput` on the next frame.
pub fn push_key(target: egui::Id, key: egui::Key) {
    if let Ok(mut queue) = PENDING_EVENTS.lock() {
        queue.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        queue.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    request_refocus(target);
}

/// Requests that `target` retain keyboard focus at the start of the next frame
/// (before `TextEdit` runs) so tapping virtual keys never drops focus.
pub fn request_refocus(target: egui::Id) {
    if let Ok(mut slot) = PENDING_REFOCUS.lock() {
        *slot = Some(target);
    }
}

/// Returns and clears the pending refocus target, if any.
pub fn take_refocus() -> Option<egui::Id> {
    PENDING_REFOCUS.lock().ok().and_then(|mut slot| slot.take())
}

/// Drains queued virtual keyboard events into `raw_input` at the start of a frame.
pub fn drain_events(input: &mut egui::RawInput) {
    if let Ok(mut queue) = PENDING_EVENTS.lock()
        && !queue.is_empty()
    {
        input.events.append(&mut *queue);
    }
}
