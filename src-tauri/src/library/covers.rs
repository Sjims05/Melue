//! Covers: the pictures in song files (or next to them) and playlists' own, kept on the kit's image shelf
//! (`kael_kit::images`) in the app's data folder: WebP (photos at quality 90, other pictures lossless), at most
//! 1000 px (the player, the notification, Android Auto), with a 300 px copy made at once for lists and grids. The
//! same picture in many songs (a whole album) is stored once.
//!
//! A cover's row (the `covers` table) keeps the hash of the picture's bytes as found (so a song read again is matched
//! without decoding it) and the shelf's id in `file`. Covers from before 1.1.16 (`<hash>-300.jpg` and `-1000.jpg`,
//! `file` without a type) are made WebP once in the background ([`Library::convert_covers`]), and are served as they
//! are until then.

use std::path::PathBuf;

use kael_kit::images::{checked_asset, Images};
use rusqlite::OptionalExtension;

use super::{err, Library, Result};

/// The width of the copy for lists and grids.
pub const SMALL: u32 = 300;
/// The longest side a cover is kept at.
pub const LARGE: u32 = 1000;

/// Melue's covers shelf in `dir`.
pub fn shelf(dir: PathBuf) -> Images {
    Images::new(dir).sizes(&[SMALL]).ahead()
}

/// A cover's file from before 1.1.16: `<file>-300.jpg` or `<file>-1000.jpg`.
fn old_file_name(file: &str, size: u32) -> String {
    format!("{file}-{size}.jpg")
}

/// Whether `name` is one of the covers' files from before 1.1.16.
fn is_old_cover_file(name: &str) -> bool {
    name.strip_suffix(&format!("-{SMALL}.jpg"))
        .or_else(|| name.strip_suffix(&format!("-{LARGE}.jpg")))
        .is_some_and(|base| base.len() == 32 && base.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A row's `file` from before 1.1.16 (no type: not yet on the shelf).
fn is_old(file: &str) -> bool {
    !file.contains('.')
}

fn hash(bytes: &[u8]) -> String {
    format!("{:032x}", xxhash_rust::xxh3::xxh3_128(bytes))
}

impl Library {
    /// The covers' turn (see `covers_lock`): storing one (its file, then its row) and cleaning never overlap.
    fn covers_turn(&self) -> std::sync::MutexGuard<'_, ()> {
        self.covers_lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn covers(&self) -> &Images {
        &self.covers
    }

    /// The file of a cover at its full size (at most 1000 px): for what takes a file (the media controls, the
    /// notification, Android Auto, the share).
    pub fn cover_path(&self, file: &str) -> Option<PathBuf> {
        if is_old(file) {
            return Some(self.covers.dir().join(old_file_name(file, LARGE)));
        }
        self.covers.path(file, None).ok()
    }

    /// The cover for a picture found in a song (or next to it, or given to a playlist), stored the first time it's
    /// seen. None when it isn't a picture Melue can read (JPEG, PNG and WebP).
    pub fn cover_for(&self, bytes: &[u8]) -> Result<Option<i64>> {
        let hash = hash(bytes);
        let find = |library: &Library| {
            library.conn().query_row("SELECT id FROM covers WHERE hash = ?1", [&hash], |r| r.get::<_, i64>(0)).optional().map_err(err)
        };
        if let Some(id) = find(self)? {
            return Ok(Some(id));
        }
        // Its own size, before it's shrunk to 1000 px.
        let Ok((width, height)) =
            image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(err)?.into_dimensions()
        else {
            return Ok(None);
        };
        let _turn = self.covers_turn();
        let Ok(stored) = self.covers.put(bytes, Some(LARGE)) else { return Ok(None) };
        self.conn()
            .execute(
                "INSERT INTO covers (hash, file, width, height) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (hash) DO NOTHING",
                rusqlite::params![hash, stored.id, width, height],
            )
            .map_err(err)?;
        find(self)
    }

    /// Makes the covers from before 1.1.16 WebP on the shelf, one at a time (each from its 1000 px JPEG, the
    /// library not held while it's encoded), then removes their JPEGs (at the end: the page may be showing them
    /// until it's told the library changed). Run in the background at start; a cover not done yet is served as it
    /// was. Returns the old covers' files that were done.
    pub fn convert_covers(&self) -> Result<Vec<String>> {
        let old: Vec<(i64, String)> = {
            let conn = self.conn();
            let mut stmt = conn.prepare("SELECT id, file FROM covers WHERE instr(file, '.') = 0").map_err(err)?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
            rows.collect::<rusqlite::Result<_>>().map_err(err)?
        };
        let mut done = Vec::new();
        for (id, file) in old {
            let large = self.covers.dir().join(old_file_name(&file, LARGE));
            let _turn = self.covers_turn();
            let stored = match std::fs::read(&large).map_err(|e| e.to_string()).and_then(|bytes| self.covers.put(&bytes, Some(LARGE))) {
                Ok(stored) => stored,
                Err(e) => {
                    eprintln!("melue: cover {file}: {e}");
                    continue;
                }
            };
            self.conn().execute("UPDATE covers SET file = ?2 WHERE id = ?1", rusqlite::params![id, stored.id]).map_err(err)?;
            done.push(file);
        }
        Ok(done)
    }

    /// Removes the JPEGs of covers [`Library::convert_covers`] made WebP.
    pub fn remove_old_covers(&self, files: &[String]) {
        for file in files {
            for size in [SMALL, LARGE] {
                let _ = std::fs::remove_file(self.covers.dir().join(old_file_name(file, size)));
            }
        }
    }

    /// How much space the covers take (bytes), their copies too.
    pub fn covers_size(&self) -> u64 {
        fn size(dir: &std::path::Path) -> u64 {
            let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
            entries
                .flatten()
                .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
                .map(|(path, m)| if m.is_dir() { size(&path) } else { m.len() })
                .sum()
        }
        size(self.covers.dir())
    }

    /// Deletes the covers no song, album or playlist uses any more (songs that are missing keep theirs), and files in
    /// the covers folder that aren't a stored cover's (left over from an interrupted scan). Returns how many files
    /// were deleted.
    pub fn clean_covers(&self) -> Result<u32> {
        let _turn = self.covers_turn();
        let kept: Vec<String> = {
            let conn = self.conn();
            conn.execute(
                "DELETE FROM covers WHERE id NOT IN (SELECT cover_id FROM tracks WHERE cover_id IS NOT NULL)
                                     AND id NOT IN (SELECT cover_id FROM albums WHERE cover_id IS NOT NULL)
                                     AND id NOT IN (SELECT cover_id FROM playlists WHERE cover_id IS NOT NULL)
                                     AND id NOT IN (SELECT spotify_cover_id FROM playlists WHERE spotify_cover_id IS NOT NULL)",
                [],
            )
            .map_err(err)?;
            let mut stmt = conn.prepare("SELECT file FROM covers").map_err(err)?;
            let files = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
            files.collect::<rusqlite::Result<_>>().map_err(err)?
        };
        let mut deleted = self.covers.remove_unused(&kept)? as u32;
        // Files from before 1.1.16 no cover has any more.
        let old: std::collections::HashSet<String> =
            kept.iter().filter(|f| is_old(f)).flat_map(|f| [old_file_name(f, SMALL), old_file_name(f, LARGE)]).collect();
        let Ok(entries) = std::fs::read_dir(self.covers.dir()) else { return Ok(deleted) };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_old_cover_file(&name) && !old.contains(&name) && std::fs::remove_file(entry.path()).is_ok() {
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

/// Makes the covers from before 1.1.16 WebP in the background, then tells the page the library changed (it shows
/// them by their new names) and removes their JPEGs.
pub fn start(app: &tauri::AppHandle) {
    use tauri::Manager;
    let app = app.clone();
    std::thread::spawn(move || {
        let library = app.state::<Library>();
        match library.convert_covers() {
            Ok(done) if done.is_empty() => {}
            Ok(done) => {
                println!("melue: made {} cover(s) WebP", done.len());
                let change = super::changes::LibraryChange { reason: super::changes::ChangeReason::Folders, tracks: Vec::new(), sources: Vec::new() };
                super::changes::emit(&app, change);
                library.remove_old_covers(&done);
            }
            Err(e) => eprintln!("melue: making covers WebP: {e}"),
        }
    });
}

/// Answers the UI's requests for covers (the `cover:` protocol, see lib.rs): `/<id>?w=300` (the copy for lists) or
/// `/<id>` (at most 1000 px) from the shelf; a cover from before 1.1.16, `/<file>`, from its JPEGs until it's made
/// WebP. Anything else isn't found.
pub fn serve(covers: &Images, uri: &tauri::http::Uri) -> tauri::http::Response<Vec<u8>> {
    let name = uri.path().trim_start_matches('/');
    if checked_asset(name).is_ok() {
        return covers.serve(uri);
    }
    let small = uri.query().is_some_and(|q| q.split('&').any(|p| p.strip_prefix("w=").and_then(|w| w.parse::<u32>().ok()).is_some_and(|w| w <= SMALL)));
    let old = old_file_name(name, if small { SMALL } else { LARGE });
    let bytes = is_old_cover_file(&old).then(|| std::fs::read(covers.dir().join(&old)).ok()).flatten();
    let response = tauri::http::Response::builder();
    match bytes {
        // Named after their content, so they never change.
        Some(bytes) => response
            .header("Content-Type", "image/jpeg")
            .header("Cache-Control", "max-age=31536000, immutable")
            // The page reads a cover's colours (Now playing's lyrics), which needs the page allowed to.
            .header("Access-Control-Allow-Origin", "*")
            .body(bytes),
        None => response.status(404).body(Vec::new()),
    }
    .expect("a cover response")
}
