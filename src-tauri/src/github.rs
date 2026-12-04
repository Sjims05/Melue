//! Signing in to GitHub (Settings: Connections), so bug reports go to Sjims05/Melue as issues from the user's own
//! account: the kit's (kael_kit::github: GitHub's device flow for Melue's GitHub App, Issues: read and write,
//! installed on Melue only), with Melue's commands. The token is kept in the system's secure store, and reaches only
//! the issues of the repositories the app is installed on. Signing in or out on one device does so on all of them
//! (connections.rs). The client ID is public; there is no secret in the app.

use kael_kit::github::{GitHub, SignInCode, SIGNED_OUT};
use tauri::{AppHandle, Manager};

use crate::library::Library;
use crate::share::secrets::{Secrets, SystemSecrets};

pub(crate) use kael_kit::github::TOKEN_KEY;
/// The account's name (this device's library setting), shown in Connections.
pub(crate) const LOGIN_SETTING: &str = "github_login";

/// Melue on GitHub: its GitHub App (public: it says which app is asking, not who) and where bug reports go.
pub(crate) fn github() -> GitHub {
    GitHub::new("Iv23linuFkI5J6T149A3", "Sjims05/Melue", concat!("Melue/", env!("CARGO_PKG_VERSION")))
}

/// Starts signing in: the code for the user to enter on GitHub (then [`github_sign_in_wait`]).
#[tauri::command(async)]
pub fn github_sign_in_start() -> Result<SignInCode, String> {
    github().sign_in_start()
}

/// Waits for the user to approve on GitHub, then keeps the token and returns the account's name. Err: "expired"
/// (the code ran out), "denied" (the user said no), "cancelled" (another sign-in, or [`github_sign_in_cancel`]).
#[tauri::command(async)]
pub fn github_sign_in_wait(app: AppHandle) -> Result<String, String> {
    let signed_in = github().sign_in_wait()?;
    SystemSecrets::new(&app).set(TOKEN_KEY, &signed_in.token)?;
    app.state::<Library>().set_setting(LOGIN_SETTING, &signed_in.login).map_err(|e| e.to_string())?;
    // Your other devices too.
    crate::connections::changed(&app, "github");
    Ok(signed_in.login)
}

/// Stops a sign-in under way.
#[tauri::command]
pub fn github_sign_in_cancel() {
    kael_kit::github::sign_in_cancel();
}

/// The GitHub account this device is signed in to (None: not signed in).
#[tauri::command(async)]
pub fn github_account(app: AppHandle) -> Result<Option<String>, String> {
    let login = app.state::<Library>().setting(LOGIN_SETTING).map_err(|e| e.to_string())?;
    Ok(login.filter(|l| !l.is_empty()))
}

/// Signs out, on every device: the token is forgotten. (The app stays authorized on GitHub until the user revokes it
/// there: github.com/settings/apps/authorizations.)
#[tauri::command(async)]
pub fn github_sign_out(app: AppHandle) -> Result<(), String> {
    SystemSecrets::new(&app).delete(TOKEN_KEY)?;
    app.state::<Library>().set_setting(LOGIN_SETTING, "").map_err(|e| e.to_string())?;
    crate::connections::changed(&app, "github");
    Ok(())
}

/// Sends a bug report as an issue on Melue's GitHub, from the account signed in; its address. Err("signed out"): no
/// account here, or GitHub no longer takes its token (signed out: sign in again).
#[tauri::command(async)]
pub fn github_create_issue(app: AppHandle, title: String, body: String) -> Result<String, String> {
    create_issue(&app, &title, &body)
}

/// Whether this device can send reports (signed in).
pub fn signed_in(app: &AppHandle) -> bool {
    SystemSecrets::new(app).get(TOKEN_KEY).ok().flatten().is_some()
}

/// Sends an issue to Melue's GitHub from the account signed in here; its address (see [`github_create_issue`]).
pub fn create_issue(app: &AppHandle, title: &str, body: &str) -> Result<String, String> {
    let token = SystemSecrets::new(app).get(TOKEN_KEY)?.ok_or(SIGNED_OUT)?;
    let sent = github().create_issue(&token, title, body);
    if sent.as_ref().is_err_and(|e| e == SIGNED_OUT) {
        let _ = github_sign_out(app.clone());
    }
    sent
}

/// Whether issue `number` on Melue's GitHub is closed (asked with the account signed in here, else without one).
pub fn issue_closed(app: &AppHandle, number: u64) -> Result<bool, String> {
    let token = SystemSecrets::new(app).get(TOKEN_KEY).ok().flatten();
    github().issue_closed(token.as_deref(), number)
}
