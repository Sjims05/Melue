//! Desktop: the tray icon (show the window, play / pause, next, previous, quit), closing the window (hidden, the music keeps playing; or quit), starting with the system
//! (in the tray, without the window; or with it), and one Melue at a time. The Display settings "Start Melue with
//! Windows", "When Windows starts it" and "Closing the window".

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::plugin::TauriPlugin;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, CloseRequestApi, Manager, Window, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use crate::library::Library;

/// The library setting for closing the window: "tray" (the default: hidden, the music keeps playing) or "quit".
const CLOSE_SETTING: &str = "close_window";
/// Set once Melue has switched starting with the system on (its default), so switching it off sticks.
const AUTOSTART_SET: &str = "autostart_set";
/// What the system starts Melue with: it starts in the tray, without its window.
const HIDDEN: &str = "--hidden";
/// The library setting for starting with the system: "tray" (the default: no window) or "window" (shown).
const AUTOSTART_WINDOW_SETTING: &str = "autostart_window";

/// Starting with the system (the frontend switches it with @tauri-apps/plugin-autostart).
pub fn autostart() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![HIDDEN]))
}

/// One Melue at a time: opening it again shows the one that's running (it may be in the tray).
pub fn single_instance() -> TauriPlugin<Wry> {
    tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app))
}

/// The window waits to be shown until the UI is ready (see [`ui_ready`]).
static SHOW_WHEN_READY: AtomicBool = AtomicBool::new(false);
/// The longest the window waits for the UI (a slow start, or the UI failing to load: never a Melue without a window).
const READY_AT_MOST: Duration = Duration::from_secs(5);

/// First thing at start: the window, unless the system started Melue (then it stays in the tray). The window starts
/// hidden (tauri.windows.conf.json) and shows once the UI has drawn itself, not as a white window before that.
pub fn show_at_start(app: &AppHandle) {
    if !std::env::args().any(|a| a == HIDDEN) {
        show_when_ready(app);
    }
}

fn show_when_ready(app: &AppHandle) {
    SHOW_WHEN_READY.store(true, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_AT_MOST);
        ui_ready(&app);
    });
}

/// The UI has drawn itself (main.ts): the window shows, if it's waiting to.
pub fn ui_ready(app: &AppHandle) {
    if SHOW_WHEN_READY.swap(false, Ordering::SeqCst) {
        show_window(app);
    }
}

/// At start, after the rest: the tray, and starting with the system the first time.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    // Left-click: the window; right-click: the tray's player (tray.rs: the player's buttons, Open Melue and Quit, in
    // place of a menu).
    let mut tray = TrayIconBuilder::with_id("main").tooltip("Melue").on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, rect, .. } = event {
            match button {
                MouseButton::Left => show_window(tray.app_handle()),
                MouseButton::Right => crate::tray::toggle(tray.app_handle(), rect),
                _ => {}
            }
        }
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    first_autostart(app);
    // The tray's player, ready for the first right-click: unless Melue neither starts with Windows nor stays in the tray
    // when closed (then it's most likely not used from the tray).
    let quits = app.state::<Library>().setting(CLOSE_SETTING).ok().flatten().as_deref() == Some("quit");
    if !quits || app.autolaunch().is_enabled().unwrap_or(false) {
        crate::tray::preload(app);
    }
    // Started by the system, set to start with its window: shown now (show_at_start couldn't read the setting yet).
    let with_window = app.state::<Library>().setting(AUTOSTART_WINDOW_SETTING).ok().flatten();
    if std::env::args().any(|a| a == HIDDEN) && with_window.as_deref() == Some("window") {
        show_when_ready(app);
    }
    Ok(())
}

/// Closing the window: hidden in the tray (the music keeps playing) unless "Quit" is picked. True when it was hidden.
pub fn on_close(window: &Window, api: &CloseRequestApi) -> bool {
    let mode = window.app_handle().state::<Library>().setting(CLOSE_SETTING).ok().flatten();
    if mode.as_deref() == Some("quit") {
        return false;
    }
    api.prevent_close();
    let _ = window.hide();
    true
}

pub(crate) fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        for (what, done) in [("unminimize", window.unminimize()), ("show", window.show()), ("focus", window.set_focus())] {
            if let Err(e) = done {
                eprintln!("melue: window: can't {what}: {e}");
            }
        }
    }
}

/// A player key from anywhere (shortcuts.rs): "next", "previous", or play / pause (the window follows: the player
/// tells it, as with media keys). Off the caller's thread (the main one): the player waits for a song to open, up to
/// half a second (longer with its file on a drive that's asleep), and the window stood still meanwhile.
pub(crate) fn player(app: &AppHandle, action: &str) {
    use tauri_plugin_native_audio::NativeAudioExt;
    let (app, action) = (app.clone(), action.to_string());
    std::thread::spawn(move || {
        let audio = app.native_audio();
        let done = match action.as_str() {
            "next" => audio.next(),
            "previous" => audio.previous(),
            _ if audio.get_state().is_ok_and(|s| s.is_playing) => audio.pause(),
            _ => audio.play(),
        };
        if let Err(e) = done {
            eprintln!("melue: shortcut: can't {action}: {e}");
        }
    });
}

/// Quit from the tray: where the song is now goes to the share first (like closing the window).
pub(crate) fn quit(app: &AppHandle) {
    crate::leaving(app);
    app.exit(0);
}

/// Starting with the system is on by default: switched on the first time Melue runs (then it's the user's choice).
/// Not in dev builds, which would start the dev build.
fn first_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let library = app.state::<Library>();
    if library.setting(AUTOSTART_SET).ok().flatten().is_some() {
        return;
    }
    match app.autolaunch().enable() {
        Ok(()) => {
            let _ = library.set_setting(AUTOSTART_SET, "1");
        }
        Err(e) => eprintln!("melue: can't start with the system: {e}"),
    }
}
