//! Tauri application setup: resident lifecycle, global shortcut, tray menu and
//! command registration.

mod browser;
mod launcher;

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    WindowEvent,
};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

/// The global toggle shortcut: Command+Option+L on macOS (Super+Alt+KeyL in
/// Tauri terms). Documented in the README; change it here and rebuild to rebind.
fn toggle_shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::SUPER | Modifiers::ALT), Code::KeyL)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    // Single instance MUST be registered before other plugins. A second launch
    // simply shows/focuses the existing instance instead of starting a duplicate.
    builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        let _ = launcher::show_launcher(app);
    }));

    let toggle = toggle_shortcut();

    builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcut(toggle)
                .expect("failed to build global shortcut")
                .with_handler(move |app, shortcut, event| {
                    // Only react to the key press; ignore release and auto-repeat
                    // so a held key cannot produce multiple toggles.
                    if shortcut == &toggle_shortcut() && event.state() == ShortcutState::Pressed {
                        let _ = launcher::toggle_launcher(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            browser::open_link,
            launcher::hide_launcher_command
        ])
        .setup(|app| {
            // Accessory activation policy: no permanent Dock icon and no ordinary
            // app-switcher entry, while still allowing the window to take focus.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Menu-bar (tray) item: an always-available way to show or quit the
            // resident process, independent of the global shortcut.
            let show_item = MenuItem::with_id(app, "show", "Show Launcher", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::with_id("launcher-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        let _ = launcher::show_launcher(app);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Clicking outside the launcher hides it, except during the brief
            // transition guard right after a show/activate.
            WindowEvent::Focused(false) => {
                if window.label() == "main" && !launcher::within_focus_guard() {
                    let _ = window.hide();
                }
            }
            // The window close button (if ever shown) hides rather than destroys,
            // preserving the WebView state. Explicit Quit uses app.exit().
            WindowEvent::CloseRequested { api, .. } => {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}
