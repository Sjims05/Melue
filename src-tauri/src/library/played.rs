//! A song counts as played as soon as it has been heard long enough (playback.rs `outcome`), not only once it's left:
//! whatever's done after, it was a play, and Most played, Top songs and the other devices see it at once. Checked
//! every few seconds while something plays; the time heard is added up between checks while it keeps playing, so
//! seeking adds none. With the app not running (Android Auto), it's counted when it's left (by the player's own time
//! heard).

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tauri_plugin_native_audio::NativeAudioExt;

use super::changes::{emit, LibraryChange};
use super::Library;

/// How often the playing song is looked at.
const EVERY: Duration = Duration::from_secs(5);

/// Starts looking at the playing song.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    // Started again after a panic, like the other background work (kael_kit::guard): or plays would only count once left,
    // until Melue is restarted.
    let _ = std::thread::Builder::new().name("melue-played".into()).spawn(move || {
        kael_kit::guard::keep_running("counting plays", move || {
            let mut heard = Heard::default();
            loop {
                std::thread::sleep(EVERY);
                check(&app, &mut heard);
            }
        })
    });
}

/// Counts the playing song's play once it's been heard long enough.
fn check(app: &AppHandle, heard: &mut Heard) {
    let now = Instant::now();
    let Ok(state) = app.native_audio().get_state() else { return };
    let (true, Some(track)) = (state.is_playing, state.current_id) else { return heard.paused() };
    let library = app.state::<Library>();
    let play = library.open_play_id(track).ok().flatten();
    match library.count_play_now(track, heard.playing(track, play, now)) {
        Ok(true) => {
            emit(app, LibraryChange::played(track));
            super::auto::send_soon(app);
            crate::sync::data::soon(app);
        }
        Ok(false) => {}
        Err(e) => eprintln!("melue: can't count the play: {e}"),
    }
}

/// The time the playing song has been heard this play, added up between checks while it keeps playing.
#[derive(Default)]
struct Heard {
    /// The song and its play (its id in the history; None until its start is counted).
    of: Option<(i64, Option<i64>)>,
    ms: i64,
    /// The last check, if it was playing then.
    playing_at: Option<Instant>,
}

impl Heard {
    /// A check found it playing `track` (`play`): the time heard so far this play.
    fn playing(&mut self, track: i64, play: Option<i64>, now: Instant) -> i64 {
        let same = self.of.is_some_and(|(t, p)| t == track && (p == play || p.is_none()));
        if !same {
            self.ms = 0;
            self.playing_at = None;
        }
        self.of = Some((track, play));
        if let Some(at) = self.playing_at {
            // At most a little over a check's time: a sleeping computer doesn't make a play.
            self.ms += now.duration_since(at).min(EVERY * 2).as_millis() as i64;
        }
        self.playing_at = Some(now);
        self.ms
    }

    /// A check found nothing playing: the time until the next one isn't heard.
    fn paused(&mut self) {
        self.playing_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_only_while_it_keeps_playing() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut h = Heard::default();
        assert_eq!(h.playing(1, None, at(0)), 0);
        assert_eq!(h.playing(1, Some(7), at(5)), 5_000);
        assert_eq!(h.playing(1, Some(7), at(10)), 10_000);
        h.paused();
        assert_eq!(h.playing(1, Some(7), at(60)), 10_000, "paused time isn't heard");
        assert_eq!(h.playing(1, Some(7), at(65)), 15_000);
        assert_eq!(h.playing(1, Some(8), at(70)), 0, "a new play of the same song starts again");
        assert_eq!(h.playing(2, Some(9), at(75)), 0, "another song");
        assert_eq!(h.playing(2, Some(9), at(500)), 10_000, "at most two checks' time at once");
    }
}
