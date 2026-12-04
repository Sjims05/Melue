//! Playing from the library (playback.rs) and the queue following it (follow.rs).

use super::changes::{ChangeReason, LibraryChange};
use super::follow::{affects, QueueFollow};
use super::player_settings::PlayerSettings;
use super::playback::{outcome, Outcome, PlaybackEvent, HISTORY_LIMIT};
use super::testkit::{MusicFolder, Tags, TestLibrary};

fn setup(name: &str) -> (TestLibrary, MusicFolder, i64) {
    let t = TestLibrary::new(name);
    let m = t.music_folder("Music");
    let f = t.add_folder(&m).id;
    (t, m, f)
}

fn id(t: &TestLibrary, sql: &str, value: &str) -> i64 {
    t.library.conn().query_row(sql, [value], |r| r.get(0)).unwrap()
}

fn track(t: &TestLibrary, path: &str) -> i64 {
    id(t, "SELECT id FROM tracks WHERE path = ?1", path)
}

/// The queue's songs, by title.
fn titles(t: &TestLibrary, source: &str) -> Vec<String> {
    t.library.queue_items(source).unwrap().into_iter().map(|i| i.title.unwrap()).collect()
}

fn song(title: &str, artist: &str, album: &str, n: u32) -> Tags {
    Tags::song(title, artist, album, n)
}

#[test]
fn queues_for_each_kind_of_list() {
    let (t, m, f) = setup("play-queues");
    m.add("Old/02.wav", &Tags { year: Some(1990), ..song("Old two", "Band", "Old", 2) });
    m.add("Old/01.wav", &Tags { year: Some(1990), ..song("Old one", "Band", "Old", 1) });
    m.add("New/CD2/01.wav", &Tags { year: Some(2020), disc: Some(2), ..song("New disc 2", "Band", "New", 1) });
    m.add("New/CD1/01.wav", &Tags { year: Some(2020), disc: Some(1), ..song("New disc 1", "Band", "New", 1) });
    m.add("loose.wav", &song("A single", "Band", "", 1));
    m.add("guest.wav", &song("With a guest", "Other feat. Band", "", 1));
    t.scan(f, &m);

    let new = id(&t, "SELECT id FROM albums WHERE title = ?1", "New");
    assert_eq!(titles(&t, &format!("album:{new}")), vec!["New disc 1", "New disc 2"]);
    // An artist: albums oldest first, then the songs not on an album (featured ones too).
    let band = id(&t, "SELECT id FROM artists WHERE name = ?1", "Band");
    assert_eq!(titles(&t, &format!("artist:{band}")), vec!["Old one", "Old two", "New disc 1", "New disc 2", "A single", "With a guest"]);
    assert_eq!(titles(&t, "songs").first().map(String::as_str), Some("A single"));

    let p = t.library.create_playlist("Mix").unwrap().id;
    let (loose, old_one) = (track(&t, "loose.wav"), track(&t, "Old/01.wav"));
    t.library.add_to_playlist(p, &[loose, old_one, loose], None).unwrap();
    assert_eq!(titles(&t, &format!("playlist:{p}")), vec!["A single", "Old one", "A single"]);

    t.library.set_liked(old_one, true).unwrap();
    t.library.set_liked(loose, true).unwrap();
    assert_eq!(titles(&t, "liked").len(), 2);

    for bad in ["album:9999", "playlist:9999", "artist:x", "nothing"] {
        assert!(t.library.queue_items(bad).is_err(), "{bad}");
    }
}

#[test]
fn queue_items_are_ready_to_play() {
    let (t, m, f) = setup("play-items");
    m.add("Album/01.wav", &Tags { cover: true, ..song("One", "Artist", "Album", 1) });
    m.add("Album/02.wav", &song("Two", "Artist", "Album", 2));
    t.scan(f, &m);
    let items = t.library.queue_items("songs").unwrap();
    let one = &items[0];
    assert_eq!(one.id, Some(track(&t, "Album/01.wav")));
    assert_eq!((one.artist.as_deref(), one.album.as_deref()), (Some("Artist"), Some("Album")));
    assert!(std::path::Path::new(&one.src).is_file(), "{}", one.src);
    let artwork = one.artwork_url.as_deref().unwrap();
    assert!(artwork.ends_with("-1000.jpg") && std::path::Path::new(artwork).is_file(), "{artwork}");
    assert_eq!(items[1].artwork_url, None);

    // Missing songs and switched-off folders aren't played.
    m.remove("Album/02.wav");
    t.scan(f, &m);
    assert_eq!(titles(&t, "songs"), vec!["One"]);
    t.library.set_folder_enabled(f, false).unwrap();
    assert!(titles(&t, "songs").is_empty());
}

#[test]
fn what_leaving_a_song_counts_as() {
    let min = 60_000;
    // A 4-minute song: a play from 2:00, a skip before 0:30.
    assert_eq!(outcome(2 * min, Some(4 * min)), Outcome::Play);
    assert_eq!(outcome(29_000, Some(4 * min)), Outcome::Skip);
    assert_eq!(outcome(min, Some(4 * min)), Outcome::Neither);
    // A 20-minute song: a play from 4:00.
    assert_eq!(outcome(4 * min, Some(20 * min)), Outcome::Play);
    assert_eq!(outcome(3 * min, Some(20 * min)), Outcome::Neither);
    // A 40-second song: half is 0:20, before the skip limit: from 0:20 it's a play.
    assert_eq!(outcome(20_000, Some(40_000)), Outcome::Play);
    assert_eq!(outcome(10_000, Some(40_000)), Outcome::Skip);
    // Unknown length: 4 minutes.
    assert_eq!(outcome(4 * min, None), Outcome::Play);
}

fn event(id: &str, kind: &str, item: i64, position_s: i64, at_s: i64) -> PlaybackEvent {
    PlaybackEvent { id: id.into(), kind: kind.into(), item_id: item, position_ms: position_s * 1000, listened_ms: None, at_ms: at_s * 1000 }
}

fn stats(t: &TestLibrary, track: i64) -> (i64, i64) {
    t.library
        .conn()
        .query_row("SELECT play_count, skip_count FROM track_stats WHERE track_id = ?1", [track], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap_or((0, 0))
}

#[test]
fn playback_events_count_plays_and_skips_once() {
    let (t, m, f) = setup("play-events");
    m.add("a.wav", &song("A", "X", "Y", 1)); // a quarter of a second long: anything past half is a play
    m.add("b.wav", &song("B", "X", "Y", 2));
    t.scan(f, &m);
    let (a, b) = (track(&t, "a.wav"), track(&t, "b.wav"));
    let record = |e: PlaybackEvent| t.library.record_playback(&e).unwrap();

    assert_eq!(record(event("1", "start", a, 0, 100)), None);
    assert_eq!(record(event("2", "complete", a, 0, 101)), Some(Outcome::Play));
    assert_eq!(record(event("2", "complete", a, 0, 101)), None, "the same event again");
    assert_eq!(record(event("3", "start", b, 0, 200)), None);
    assert_eq!(record(event("4", "skip", b, 0, 200)), Some(Outcome::Skip));
    assert_eq!(record(event("5", "skip", 9999, 0, 300)), None, "not in the library");
    assert_eq!((stats(&t, a), stats(&t, b)), ((1, 0), (0, 1)));

    // The history: each start once, with how it ended.
    let history: Vec<(i64, bool, Option<i64>)> = {
        let conn = t.library.conn();
        let mut stmt = conn.prepare("SELECT track_id, completed, position_ms FROM plays ORDER BY id").unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
    };
    assert_eq!(history, vec![(a, true, Some(0)), (b, false, Some(0))]);
    // An end whose start was missed still counts, with a history entry of its own.
    record(event("6", "complete", b, 0, 400));
    assert_eq!(stats(&t, b), (1, 1));

    let recent: Vec<String> = t.library.recently_played(10).unwrap().into_iter().map(|t| t.title).collect();
    assert_eq!(recent, vec!["B", "A"]);
    let most = t.library.most_played(10).unwrap();
    assert_eq!(most.iter().map(|t| (t.title.as_str(), t.play_count)).collect::<Vec<_>>(), vec![("B", 1), ("A", 1)]);
}

#[test]
fn plays_go_by_the_time_heard_not_where_it_got_to() {
    let (t, m, f) = setup("play-heard");
    m.add("a.wav", &song("A", "X", "Y", 1)); // a quarter of a second long: 125 ms heard is a play
    t.scan(f, &m);
    let a = track(&t, "a.wav");
    let heard = |id: &str, kind: &str, position_ms: i64, listened_ms: i64, at_s: i64| PlaybackEvent {
        id: id.into(),
        kind: kind.into(),
        item_id: a,
        position_ms,
        listened_ms: Some(listened_ms),
        at_ms: at_s * 1000,
    };
    let record = |e: PlaybackEvent| t.library.record_playback(&e).unwrap();

    // Sought to near the end and played out: at the end, hardly heard. Not a play (nor a skip).
    record(event("1", "start", a, 0, 100));
    assert_eq!(record(heard("2", "complete", 250, 10, 101)), Some(Outcome::Neither));
    assert_eq!(stats(&t, a), (0, 0));
    // Heard long enough: a play.
    record(event("3", "start", a, 0, 200));
    assert_eq!(record(heard("4", "complete", 250, 200, 201)), Some(Outcome::Play));
    // Left far in, but only after a seek: by the time heard, a skip.
    record(event("5", "start", a, 0, 300));
    assert_eq!(record(heard("6", "skip", 240, 5, 301)), Some(Outcome::Skip));
    assert_eq!(stats(&t, a), (1, 1));
}

#[test]
fn a_play_counts_once_it_has_played_long_enough() {
    let (t, m, f) = setup("play-early");
    m.add("a.wav", &song("A", "X", "Y", 1)); // a quarter of a second long: past half is a play
    t.scan(f, &m);
    let a = track(&t, "a.wav");
    let record = |e: PlaybackEvent| t.library.record_playback(&e).unwrap();

    // Not started (no play to count), then not far enough in.
    assert!(!t.library.count_play_now(a, 200).unwrap());
    record(event("1", "start", a, 0, 100));
    assert!(!t.library.count_play_now(a, 50).unwrap());
    assert_eq!(stats(&t, a), (0, 0));
    // Far enough: counted now, once.
    assert!(t.library.count_play_now(a, 200).unwrap());
    assert!(!t.library.count_play_now(a, 240).unwrap());
    assert_eq!(stats(&t, a), (1, 0));
    // Left after (skipped, or played to the end): not counted again.
    assert_eq!(record(event("2", "skip", a, 0, 101)), Some(Outcome::Skip));
    assert_eq!(stats(&t, a), (1, 0));
    // Played again: a new play.
    record(event("3", "start", a, 0, 200));
    assert!(t.library.count_play_now(a, 200).unwrap());
    record(event("4", "complete", a, 0, 201));
    assert_eq!(stats(&t, a), (2, 0));
}

#[test]
fn the_history_is_trimmed_and_the_counts_stay() {
    let (t, m, f) = setup("play-trim");
    m.add("a.wav", &song("A", "X", "Y", 1));
    t.scan(f, &m);
    let a = track(&t, "a.wav");
    t.library.record_playback(&event("first", "complete", a, 0, 1)).unwrap();
    {
        let mut conn = t.library.conn();
        let tx = conn.transaction().unwrap();
        for n in 0..HISTORY_LIMIT {
            tx.execute("INSERT INTO plays (track_id, started_at, completed) VALUES (?1, ?2, 1)", [a, 10 + n]).unwrap();
        }
        tx.commit().unwrap();
    }
    t.library.record_playback(&event("last", "start", a, 0, 1_000_000)).unwrap();
    let kept: i64 = t.library.conn().query_row("SELECT count(*) FROM plays", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, HISTORY_LIMIT);
    assert_eq!(stats(&t, a).0, 1, "the count doesn't depend on the history");
}

#[test]
fn likes() {
    let (t, m, f) = setup("play-likes");
    m.add("a.wav", &song("A", "X", "Y", 1));
    t.scan(f, &m);
    let a = track(&t, "a.wav");
    t.library.set_liked(a, true).unwrap();
    t.library.set_liked(a, true).unwrap(); // twice is fine
    assert_eq!(t.library.liked_ids().unwrap(), vec![a]);
    assert!(t.library.tracks(0, 10, Default::default()).unwrap()[0].liked);
    t.library.set_liked(a, false).unwrap();
    assert!(t.library.liked_ids().unwrap().is_empty());
    assert!(t.library.set_liked(9999, true).is_err());
}

#[test]
fn queue_follow_settings_and_which_changes_touch_a_queue() {
    let t = TestLibrary::new("play-follow");
    assert_eq!(t.library.queue_follow().unwrap(), QueueFollow::default());
    assert!(QueueFollow::default().enabled);
    let mine = QueueFollow { new_items: "end".into(), removed_current: "skip".into(), ..Default::default() };
    t.library.set_queue_follow(&mine).unwrap();
    assert_eq!(t.reopen().library.queue_follow().unwrap(), mine);
    let t = TestLibrary::new("play-follow-bad");
    assert!(t.library.set_queue_follow(&QueueFollow { order: "random".into(), ..Default::default() }).is_err());

    let change = LibraryChange { reason: ChangeReason::Scan, tracks: vec![1], sources: vec!["songs".into(), "album:3".into()] };
    assert!(affects(&change, Some("album:3")));
    assert!(!affects(&change, Some("album:4")));
    assert!(!affects(&change, None), "a queue not started from a list");
    assert!(affects(&LibraryChange::liked(5), Some("liked")));
}

#[test]
fn player_settings_are_kept_and_checked() {
    let t = TestLibrary::new("play-player-settings");
    assert_eq!(t.library.player_settings().unwrap(), PlayerSettings::default());
    let mine = PlayerSettings { volume_curve: "cubic".into(), skip_seconds: 10, resume_last_queue: "off".into(), ..Default::default() };
    t.library.set_player_settings(&mine).unwrap();
    assert_eq!(t.reopen().library.player_settings().unwrap(), mine);
    let t = TestLibrary::new("play-player-settings-bad");
    assert!(t.library.set_player_settings(&PlayerSettings { volume_curve: "loud".into(), ..Default::default() }).is_err());
    assert!(t.library.set_player_settings(&PlayerSettings { skip_seconds: 999, ..Default::default() }).is_err());
    assert_eq!(t.library.player_settings().unwrap(), PlayerSettings::default(), "nothing saved when it's refused");
}

#[test]
fn tracks_by_ids_finds_the_songs_asked_for() {
    let (t, m, f) = setup("play-tracks-by-ids");
    m.add("a.wav", &song("A", "Band", "", 1));
    m.add("b.wav", &song("B", "Band", "", 2));
    t.scan(f, &m);
    let (a, b) = (track(&t, "a.wav"), track(&t, "b.wav"));
    let mut found: Vec<String> = t.library.tracks_by_ids(&[b, a, 9999]).unwrap().into_iter().map(|t| t.title).collect();
    found.sort();
    assert_eq!(found, vec!["A", "B"], "ids not in the library are left out");
    assert!(t.library.tracks_by_ids(&[]).unwrap().is_empty());
}

#[test]
fn all_songs_play_in_the_songs_tabs_order() {
    let (t, m, f) = setup("play-songs-sorted");
    m.add("b.wav", &song("B", "Zed", "", 1));
    m.add("a.wav", &song("A", "Abe", "", 1));
    m.add("c.wav", &song("C", "Moe", "", 1));
    t.scan(f, &m);
    assert_eq!(titles(&t, "songs"), ["A", "B", "C"]);
    assert_eq!(titles(&t, "songs:title"), ["A", "B", "C"]);
    assert_eq!(titles(&t, "songs:artist"), ["A", "C", "B"], "Abe, Moe, Zed");
    assert!(t.library.queue_items("songs:nonsense").is_err());
    // A change to all songs touches a queue playing them in any order.
    let change = LibraryChange { reason: ChangeReason::Scan, tracks: vec![], sources: vec!["songs".into()] };
    assert!(affects(&change, Some("songs:artist")));
    assert!(!affects(&change, Some("album:1")));
}

#[test]
fn a_list_exports_as_an_m3u8_with_its_songs_in_order() {
    let (t, m, f) = setup("play-export");
    m.add("b.wav", &song("Bé", "Bänd", "", 1));
    m.add("a.wav", &song("A", "", "", 1));
    t.scan(f, &m);
    let out = m.path("export.m3u8");
    assert_eq!(t.library.export_m3u("songs", &out).unwrap(), 2);
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "#EXTM3U");
    assert!(lines[1].starts_with("#EXTINF:") && lines[1].ends_with(",A"), "{}", lines[1]);
    assert!(lines[2].ends_with("a.wav"));
    assert!(lines[3].ends_with(",Bänd - Bé"), "UTF-8 names: {}", lines[3]);
    // Which playlists hold a song (Add to playlist's ✓).
    let p = t.library.create_playlist("Mix").unwrap().id;
    t.library.add_to_playlist(p, &[track(&t, "b.wav")], None).unwrap();
    assert_eq!(t.library.playlists_with_track(track(&t, "b.wav")).unwrap(), vec![p]);
    assert!(t.library.playlists_with_track(track(&t, "a.wav")).unwrap().is_empty());
}

#[test]
fn queue_items_for_songs_keep_their_order() {
    let (t, m, f) = setup("play-items-for");
    m.add("a.wav", &song("A", "Band", "", 1));
    m.add("b.wav", &song("B", "Band", "", 2));
    t.scan(f, &m);
    let (a, b) = (track(&t, "a.wav"), track(&t, "b.wav"));
    let titles = |ids: &[i64]| -> Vec<String> { t.library.queue_items_for(ids).unwrap().into_iter().map(|i| i.title.unwrap()).collect() };
    assert_eq!(titles(&[b, a, b]), vec!["B", "A", "B"]);
    assert_eq!(titles(&[a, 9999]), vec!["A"], "songs not there are left out");
    assert!(titles(&[]).is_empty());
}
