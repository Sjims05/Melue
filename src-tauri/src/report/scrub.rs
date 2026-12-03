//! What's personal in a report is replaced by placeholders before anyone sees it, as reports are public issues on
//! GitHub: the kit's scrub (kael_kit::report::scrub), given what Melue knows: song titles, artists, albums,
//! playlists and folders (from the library), the share's address and login name, and this device's name (plus the
//! kit's: the computer's and the user's names, paths, network addresses, emails and links). Plus the log's last lines.

use kael_kit::report::scrub::{on_this_device, scrub, Known, Scrubbed};
use tauri::{AppHandle, Manager};

use crate::library::Library;

/// How much of the log a report offers (its last lines).
const LOG_LINES: usize = 150;

/// Words of Melue's own that a song or playlist may also be called: left as they are.
const MELUE_WORDS: &[&str] = &[
    "library", "playlists", "playlist", "now playing", "shuffle", "repeat", "queue", "up next", "liked", "lyrics",
    "albums", "artists", "songs", "folders", "music", "melue",
];

/// What's personal in this library and on this device: songs, artists, albums, playlists, folders, the share, the
/// device's and the user's names.
fn known_here(app: &AppHandle) -> Result<Vec<Known>, String> {
    let library = app.state::<Library>();
    let mut known = Vec::new();
    {
        let conn = library.conn();
        for (kind, sql) in [
            ("song", "SELECT title FROM tracks"),
            ("artist", "SELECT name FROM artists"),
            ("artist", "SELECT DISTINCT artist_credit FROM tracks WHERE artist_credit IS NOT NULL"),
            ("album", "SELECT title FROM albums"),
            ("playlist", "SELECT name FROM playlists"),
        ] {
            let mut statement = conn.prepare(sql).map_err(|e| e.to_string())?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0)).map_err(|e| e.to_string())?;
            known.extend(rows.flatten().map(|text| (kind.to_string(), text)));
        }
    }
    // Names from folders() (made from the path where the database has none), never with the database held.
    for folder in library.folders()? {
        known.push(("folder".into(), folder.name.clone()));
        known.push(("path".into(), folder.location.clone()));
    }
    if let Some(settings) = library.share_settings()? {
        let json = serde_json::to_value(&settings.setup).map_err(|e| e.to_string())?;
        for value in json.as_object().into_iter().flat_map(|o| o.values()) {
            if let Some(text) = value.as_str().filter(|t| !matches!(*t, "smb" | "drive")) {
                known.push(("share".into(), text.to_string()));
            }
        }
    }
    if let Some(name) = crate::sync::handoff::stored_settings(&library).ok().and_then(|s| s.device_name) {
        known.push(("device".into(), name));
    }
    known.extend(on_this_device());
    Ok(known)
}

/// The report's text with what's personal replaced. `extra`: more the app knows (other devices' names).
#[tauri::command(async)]
pub fn report_scrub(app: AppHandle, text: String, extra: Vec<Known>) -> Result<Scrubbed, String> {
    let mut known = known_here(&app)?;
    known.extend(extra);
    Ok(scrub(&text, &known, MELUE_WORDS))
}

/// The log's last lines (not yet scrubbed: that's done with the whole report).
#[tauri::command(async)]
pub fn report_log() -> String {
    kael_kit::report::scrub::log_tail(LOG_LINES)
}
