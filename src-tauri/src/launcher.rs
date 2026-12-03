//! Window lifecycle and global-shortcut handling for the resident launcher.
//!
//! The window is created hidden by `tauri.conf.json`. All show/hide/toggle logic
//! lives in Rust so the global shortcut keeps working regardless of frontend
//! state, and the frontend never needs window-management permissions.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, WebviewWindow};

/// Timestamp (ms) of the most recent intentional show. Focus-loss events that
/// arrive within the transition guard window just after a show are ignored, so
/// the act of showing/activating the window cannot immediately hide it.
static LAST_SHOW_MS: AtomicU64 = AtomicU64::new(0);

/// How long after a show to ignore focus-loss hide requests.
const FOCUS_GUARD_MS: u64 = 250;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Resolve the main window, returning a readable error rather than panicking.
fn main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window("main")
        .ok_or_else(|| "main window not found".to_owned())
}

/// Center, show and focus the launcher. Centering happens before the window is
/// made visible so it does not visibly jump.
pub fn show_launcher(app: &AppHandle) -> Result<(), String> {
    let window = main_window(app)?;
    let _ = window.center();
    window.show().map_err(|e| e.to_string())?;
    let _ = window.set_focus();
    LAST_SHOW_MS.store(now_ms(), Ordering::SeqCst);
    Ok(())
}

/// Hide the launcher without destroying the WebView (preserving its state).
pub fn hide_launcher(app: &AppHandle) -> Result<(), String> {
    let window = main_window(app)?;
    window.hide().map_err(|e| e.to_string())
}

/// Toggle visibility based on the window's current visible state.
pub fn toggle_launcher(app: &AppHandle) -> Result<(), String> {
    let window = main_window(app)?;
    if window.is_visible().unwrap_or(false) {
        hide_launcher(app)
    } else {
        show_launcher(app)
    }
}

/// True if a focus-loss hide should be suppressed because we just showed the
/// window (the activation itself can momentarily report focus loss).
pub fn within_focus_guard() -> bool {
    now_ms().saturating_sub(LAST_SHOW_MS.load(Ordering::SeqCst)) < FOCUS_GUARD_MS
}

/// Frontend-callable command used by the bridge to dismiss after a successful
/// link launch or on Escape.
#[tauri::command]
pub fn hide_launcher_command(app: AppHandle) -> Result<(), String> {
    hide_launcher(&app)
}
