//! Reports kept until they're sent, and after (About lists them): the kit's store (kael_kit::report::Reports:
//! `<app data>/reports/<id>.json`, with the screenshot as `<id>.png` when one was kept). A report can be deleted (and
//! goes from the share too); a sent one whose issue was closed on GitHub goes by itself a week after Melue saw it
//! closed. With a share, each goes to `.melue/reports/` there at the library sync (sync/data.rs), and is sent from there
//! (the kit's `report::shared`: by its own device when signed in to GitHub, or, after a while, by any other device
//! signed in; then marked sent there, so every device knows).
//! Without a share, this device sends its own when it can.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use kael_kit::guard::Locked;
use kael_kit::report::saved::{valid_id, CLOSED_KEPT_MS};
use kael_kit::report::{issue_number, shared, Reports};
use tauri::{AppHandle, Manager};

use crate::share::Share;

pub use kael_kit::report::SavedReport;

/// The reports' folder on the share.
const SHARE_DIR: &str = ".melue/reports";
/// Waiting reports are tried this long after Melue starts (then at each library sync).
const FIRST_TRY: Duration = Duration::from_secs(45);

/// Only one round of sending at a time (a sync and Send later may both start one).
static SENDING: Mutex<()> = Mutex::new(());

pub fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// This device's reports (the kit's store, in the app's data folder).
fn reports(app: &AppHandle) -> Result<Reports, String> {
    Ok(Reports::new(dir(app)?))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Sends this device's waiting reports, when it's signed in (stops at the first that can't go: offline). With a share,
/// at the library sync instead, soon (it knows what another device has sent already).
pub fn send_waiting(app: &AppHandle) {
    if app.state::<crate::library::Library>().sync_available().unwrap_or(false) {
        return crate::sync::data::soon(app);
    }
    let Ok(_one) = SENDING.try_lock() else { return };
    if !crate::github::signed_in(app) {
        return;
    }
    let Ok(reports) = reports(app) else { return };
    for mut report in reports.list().unwrap_or_default().into_iter().filter(|r| r.sent_url.is_none()) {
        match crate::github::create_issue(app, &report.title, &report.body) {
            Ok(url) => {
                report.sent_url = Some(url);
                report.sent_ms = Some(now_ms());
                if let Err(e) = reports.save(&report) {
                    eprintln!("melue: report sent, but can't mark it: {e}");
                }
            }
            Err(e) => {
                eprintln!("melue: can't send a waiting report yet: {e}");
                return;
            }
        }
    }
}

/// Report `id` deleted here (its screenshot too); with a share, noted to go from there at the next library sync.
fn delete_here(app: &AppHandle, id: &str) -> Result<(), String> {
    let with_share = app.state::<crate::library::Library>().sync_available().unwrap_or(false);
    reports(app)?.delete(id, with_share)
}

/// At the library sync (sync/data.rs): this device's reports with the share, and other devices' reports still waiting
/// after a while sent from here (the kit's `report::shared::sync`).
pub fn sync(app: &AppHandle, share: &dyn Share) -> Result<(), String> {
    let _one = SENDING.locked();
    let mut send = |title: &str, body: &str| crate::github::create_issue(app, title, body);
    let send: Option<shared::Send> = if crate::github::signed_in(app) { Some(&mut send) } else { None };
    shared::sync(&reports(app)?, share, SHARE_DIR, send, now_ms())
}

/// Tries the waiting reports a while after Melue starts (setup).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_TRY);
        send_waiting(&app);
    });
}

/// Keeps a report (sent already: `sentUrl` set; else to send when it can), then tries sending what's waiting.
#[tauri::command(async)]
pub fn report_save(app: AppHandle, mut report: SavedReport) -> Result<(), String> {
    let reports = reports(&app)?;
    report.screenshot = reports.screenshot(&report.id)?.exists();
    if report.sent_url.is_some() && report.sent_ms.is_none() {
        report.sent_ms = Some(now_ms());
    }
    reports.save(&report)?;
    let waiting = report.sent_url.is_none();
    std::thread::spawn(move || {
        if waiting {
            send_waiting(&app);
        }
        // To the share at the next library sync, soon.
        crate::sync::data::soon(&app);
    });
    Ok(())
}

/// A report given up before it was kept: its screenshot goes.
#[tauri::command(async)]
pub fn report_discard(app: AppHandle, id: String) -> Result<(), String> {
    valid_id(&id)?;
    let dir = dir(&app)?;
    if !dir.join(format!("{id}.json")).exists() {
        let _ = std::fs::remove_file(dir.join(format!("{id}.png")));
    }
    Ok(())
}

/// This device's reports (About): newest first.
#[tauri::command(async)]
pub fn reports_list(app: AppHandle) -> Result<Vec<SavedReport>, String> {
    Ok(reports(&app)?.list()?.into_iter().map(|r| SavedReport { body: String::new(), ..r }).collect())
}

/// Deletes report `id` here, and from the share (at the library sync, started now): it isn't sent (if it was, its issue
/// on GitHub stays).
#[tauri::command(async)]
pub fn report_delete(app: AppHandle, id: String) -> Result<(), String> {
    valid_id(&id)?;
    delete_here(&app, &id)?;
    if app.state::<crate::library::Library>().sync_available().unwrap_or(false) {
        crate::sync::data::soon(&app);
    }
    Ok(())
}

/// The sent reports' issues looked at on GitHub (About, as it shows them): which are closed; one seen closed a week
/// ago goes. Then the list again. Offline: as they were.
#[tauri::command(async)]
pub fn reports_check(app: AppHandle) -> Result<Vec<SavedReport>, String> {
    let now = now_ms();
    let reports = reports(&app)?;
    for mut report in reports.list()? {
        let Some(number) = report.sent_url.as_deref().and_then(issue_number) else { continue };
        let closed = match crate::github::issue_closed(&app, number) {
            Ok(closed) => closed,
            Err(e) => {
                eprintln!("melue: can't look at a report's issue: {e}");
                break;
            }
        };
        let closed_ms = if closed { Some(report.closed_ms.unwrap_or(now)) } else { None };
        if closed_ms.is_some_and(|at| now - at >= CLOSED_KEPT_MS) {
            delete_here(&app, &report.id)?;
        } else if closed_ms != report.closed_ms {
            report.closed_ms = closed_ms;
            reports.save(&report)?;
        }
    }
    reports_list(app)
}
