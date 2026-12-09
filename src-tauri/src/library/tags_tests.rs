//! The second pass of a scan (tags.rs) and covers (covers.rs), on generated and sample files.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use super::covers::{self, SMALL};
use super::scan::{cover_rank, find_folder_cover, list_folder, ScanSummary};
use super::tags::open_local;
use super::testkit::{MusicFolder, Tags, TestLibrary};
use super::{Folder, Track};

fn scan(t: &TestLibrary, folder: &Folder, m: &MusicFolder) -> ScanSummary {
    t.scan(folder.id, m)
}

fn folder(t: &TestLibrary, m: &MusicFolder) -> Folder {
    t.add_folder(m)
}

/// The track for a file in the folder.
fn track(t: &TestLibrary, path: &str) -> Track {
    let id: i64 = t.library.conn().query_row("SELECT id FROM tracks WHERE path = ?1", [path], |r| r.get(0)).unwrap();
    t.library.tracks(0, 10_000, Default::default()).unwrap().into_iter().find(|t| t.id == id).unwrap()
}

fn column<T: rusqlite::types::FromSql>(t: &TestLibrary, path: &str, column: &str) -> T {
    let sql = format!("SELECT {column} FROM tracks WHERE path = ?1");
    t.library.conn().query_row(&sql, [path], |r| r.get(0)).unwrap()
}

/// The covers kept (not their smaller copies).
fn cover_files(t: &TestLibrary) -> usize {
    std::fs::read_dir(t.library.covers().dir()).map_or(0, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".webp")).count())
}

fn covers(t: &TestLibrary) -> i64 {
    t.library.conn().query_row("SELECT count(*) FROM covers", [], |r| r.get(0)).unwrap()
}

#[test]
fn the_sample_files_tags_and_details_are_read() {
    let t = TestLibrary::new("tags-samples");
    let m = t.music_folder("Music");
    for format in ["mp3", "flac", "m4a"] {
        m.add_sample(&format!("sample.{format}"), &format!("song.{format}"));
    }
    let f = folder(&t, &m);
    let s = scan(&t, &f, &m);
    assert_eq!((s.added, s.tags_read, s.unreadable), (3, 3, 0));
    for format in ["mp3", "flac", "m4a"] {
        let song = track(&t, &format!("song.{format}"));
        assert_eq!(song.title, "Sample Song", "{format}");
        assert_eq!(song.artist.as_deref(), Some("Test Artist"), "{format}");
        assert_eq!(song.album.as_deref(), Some("Test Album"), "{format}");
        assert_eq!(song.album_artist.as_deref(), Some("Test Album Artist"), "{format}");
        assert_eq!((song.track_no, song.disc_no), (Some(3), Some(1)), "{format}");
        assert!(song.duration_ms.unwrap() >= 500, "{format}");
        assert_eq!(song.format.as_deref(), Some(format));
        assert!(song.sample_rate.is_some() && song.bitrate_kbps.is_some(), "{format}");
        assert!(song.cover.is_some(), "{format}: cover");
        assert!(song.tags_read && song.tags_error.is_none());
    }
}

#[test]
fn every_tag_is_kept_as_the_file_has_it() {
    let t = TestLibrary::new("tags-raw");
    let m = t.music_folder("Music");
    let tags = Tags {
        album_artist: Some("Various Artists".into()),
        compilation: true,
        artist_sort: Some("Beatles, The".into()),
        disc: Some(2),
        year: Some(1969),
        genre: Some("Rock".into()),
        ..Tags::song("Come Together", "The Beatles", "Hits", 1)
    };
    m.add("a.wav", &tags);
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    let song = track(&t, "a.wav");
    assert_eq!(song.title, "Come Together");
    assert_eq!((song.year, song.genre.as_deref(), song.disc_no), (Some(1969), Some("Rock"), Some(2)));
    assert_eq!(song.format.as_deref(), Some("wav"));
    assert_eq!(column::<Option<String>>(&t, "a.wav", "tag_title").as_deref(), Some("Come Together"));
    assert_eq!(column::<Option<String>>(&t, "a.wav", "tag_album_artist").as_deref(), Some("Various Artists"));
    assert_eq!(column::<Option<String>>(&t, "a.wav", "tag_artist_sort").as_deref(), Some("Beatles, The"));
    assert!(column::<bool>(&t, "a.wav", "tag_compilation"));
}

#[test]
fn songs_without_tags_are_called_after_their_files() {
    let t = TestLibrary::new("tags-names");
    let m = t.music_folder("Music");
    m.add_untagged("Old name.wav", 100);
    m.add("tagged.wav", &Tags::song("Real Title", "X", "Y", 1));
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    assert_eq!(track(&t, "Old name.wav").title, "Old name");
    assert_eq!(track(&t, "tagged.wav").title, "Real Title");

    // Renamed: the untagged one takes its new name, the tagged one keeps its title.
    m.rename("Old name.wav", "New name.wav");
    m.rename("tagged.wav", "renamed.wav");
    let s = scan(&t, &f, &m);
    assert_eq!((s.moved, s.tags_read), (2, 1), "the untagged one is read again for what its new name says");
    assert_eq!(track(&t, "New name.wav").title, "New name");
    assert_eq!(track(&t, "renamed.wav").title, "Real Title");
}

#[test]
fn only_new_and_changed_songs_are_read_again() {
    let t = TestLibrary::new("tags-changes");
    let m = t.music_folder("Music");
    m.add("a.wav", &Tags::song("A", "X", "Y", 1));
    m.add("b.wav", &Tags::song("B", "X", "Y", 2));
    let f = folder(&t, &m);
    assert_eq!(scan(&t, &f, &m).tags_read, 2);
    assert_eq!(scan(&t, &f, &m), ScanSummary { unchanged: 2, ..Default::default() });

    m.retag("a.wav", &Tags::song("A, edited", "X", "Y", 1));
    let s = scan(&t, &f, &m);
    assert_eq!((s.changed, s.tags_read), (1, 1));
    assert_eq!(track(&t, "a.wav").title, "A, edited");

    // Its title tag removed: back to the file's name.
    m.retag("a.wav", &Tags::default());
    scan(&t, &f, &m);
    assert_eq!(track(&t, "a.wav").title, "a");
    assert_eq!(track(&t, "a.wav").artist, None);
}

#[test]
fn a_broken_file_doesnt_stop_the_scan() {
    let t = TestLibrary::new("tags-broken");
    let m = t.music_folder("Music");
    m.add_text("Broken.mp3", "this isn't music");
    m.add("good.wav", &Tags::song("Good", "X", "Y", 1));
    let f = folder(&t, &m);
    let s = scan(&t, &f, &m);
    assert_eq!((s.added, s.tags_read, s.unreadable), (2, 1, 1));
    let broken = track(&t, "Broken.mp3");
    assert_eq!(broken.title, "Broken");
    assert!(broken.tags_read && broken.tags_error.is_some());
    // Not tried again until the file changes.
    assert_eq!(scan(&t, &f, &m).unreadable, 0);
}

#[test]
fn a_file_that_cant_be_opened_is_tried_again_next_scan() {
    let t = TestLibrary::new("tags-unopenable");
    let m = t.music_folder("Music");
    m.add("a.wav", &Tags::song("A", "X", "Y", 1));
    let f = folder(&t, &m);
    t.library.apply_scan(f.id, &list_folder(&m.root).unwrap().songs).unwrap();
    // The card is taken out between the two passes.
    let gone = |_: &super::tags::TagJob, _: &str| -> super::Result<std::fs::File> { Err("unplugged".into()) };
    let s = t.library.read_tags(&gone, &mut |_, _| {}).unwrap();
    assert_eq!((s.tags_read, s.unreadable), (0, 1));
    assert!(!track(&t, "a.wav").tags_read);
    assert_eq!(t.library.read_tags(&open_local, &mut |_, _| {}).unwrap().tags_read, 1);
}

#[test]
fn an_album_shares_one_cover_in_two_sizes() {
    let t = TestLibrary::new("tags-covers");
    let m = t.music_folder("Music");
    for n in 1..=10 {
        m.add(&format!("Album/{n:02}.wav"), &Tags { cover_color: Some([200, 30, 30]), ..Tags::song("S", "X", "Album", n) });
    }
    m.add_image("Big/folder.png", [10, 10, 200], 1500, 1200);
    m.add_untagged("Big/song.wav", 100);
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    assert_eq!(covers(&t), 2);
    assert_eq!(cover_files(&t), 2);
    let album = track(&t, "Album/01.wav").cover.unwrap();
    assert!((2..=10).all(|n| track(&t, &format!("Album/{n:02}.wav")).cover.as_deref() == Some(album.as_str())));

    // The 1500 x 1200 picture: kept at 1000 x 800, its copy for lists no bigger (a flat colour like this one is
    // smaller kept whole than as a 300 px copy: then the copy is the picture). The 400 px one is smaller than 1000:
    // kept as is.
    let big = track(&t, "Big/song.wav").cover.unwrap();
    let path = |file: &str, px| t.library.covers().path(file, px).unwrap();
    let size = |file: &str, px| image::image_dimensions(path(file, px)).unwrap();
    let bytes = |file: &str, px| std::fs::metadata(path(file, px)).unwrap().len();
    assert_eq!((size(&big, None), size(&album, None)), ((1000, 800), (400, 400)));
    assert!(bytes(&big, Some(SMALL)) <= bytes(&big, None) && bytes(&album, Some(SMALL)) <= bytes(&album, None));
    // Its own size, as found.
    let own: (i64, i64) = t.library.conn().query_row("SELECT width, height FROM covers WHERE file = ?1", [&big], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(own, (1500, 1200));
}

#[test]
fn a_folder_cover_is_used_when_the_song_has_none() {
    let t = TestLibrary::new("tags-folder-cover");
    let m = t.music_folder("Music");
    m.add_image("Album/folder.png", [0, 0, 255], 500, 500);
    m.add_image("Album/back.png", [0, 255, 0], 500, 500); // not a cover name
    m.add_untagged("Album/plain.wav", 100);
    m.add("Album/own.wav", &Tags { cover_color: Some([255, 0, 0]), ..Tags::default() });
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    let plain = track(&t, "Album/plain.wav").cover.unwrap();
    let own = track(&t, "Album/own.wav").cover.unwrap();
    assert_ne!(plain, own, "the song's own cover comes first");

    // The image is replaced: the songs using it take the new one, and the old one is cleaned up.
    m.add_image("Album/folder.png", [255, 255, 0], 500, 500);
    m.touch("Album/folder.png", SystemTime::now() + Duration::from_secs(5));
    let s = scan(&t, &f, &m);
    assert_eq!(s.changed, 2, "both songs' folder cover changed");
    let replaced = track(&t, "Album/plain.wav").cover.unwrap();
    assert_ne!(replaced, plain);
    assert_eq!(track(&t, "Album/own.wav").cover.unwrap(), own);
    assert_eq!((covers(&t), cover_files(&t)), (2, 2));

    // And removed: no cover.
    m.remove("Album/folder.png");
    scan(&t, &f, &m);
    assert_eq!(track(&t, "Album/plain.wav").cover, None);
    assert_eq!((covers(&t), cover_files(&t)), (1, 1));
}

#[test]
fn cover_names_and_where_they_are_found() {
    for (name, rank) in [("cover.jpg", Some(0)), ("Folder.JPG", Some(1)), ("front.png", Some(2)), ("album.webp", Some(3))] {
        assert_eq!(cover_rank(name), rank, "{name}");
    }
    assert_eq!(cover_rank("AlbumArt_{1234}_Large.jpg"), Some(4));
    assert_eq!(cover_rank("AlbumArtSmall.jpg"), Some(5));
    for name in ["back.jpg", "cover.txt", "cover", "song.mp3"] {
        assert_eq!(cover_rank(name), None, "{name}");
    }

    let t = TestLibrary::new("tags-find-cover");
    let m = t.music_folder("Music");
    m.add_image("A/front.jpg", [1, 2, 3], 10, 10);
    m.add_image("A/cover.png", [1, 2, 3], 10, 10);
    let found = find_folder_cover(&m.root.join("A")).unwrap();
    assert!(Path::new(&found.path).is_absolute() && found.path.ends_with("cover.png"));
    assert!(find_folder_cover(&m.root.join("missing")).is_none());
}

#[test]
fn an_interrupted_second_pass_carries_on_after_a_restart() {
    let t = TestLibrary::new("tags-resume");
    let m = t.music_folder("Music");
    for n in 1..=10 {
        m.add(&format!("{n:02}.wav"), &Tags::song(&format!("Song {n}"), "X", "Y", n));
    }
    let f = folder(&t, &m);
    t.library.apply_scan(f.id, &list_folder(&m.root).unwrap().songs).unwrap();
    let (first, _) = t.library.read_tag_batch(&open_local, 0, 4).unwrap();
    assert_eq!(first.tags_read, 4);

    let t = t.reopen();
    assert_eq!(t.library.tags_to_read().unwrap(), 6);
    let s = scan(&t, &f, &m);
    assert_eq!((s.unchanged, s.tags_read), (10, 6));
    assert_eq!(track(&t, "10.wav").title, "Song 10");
}

#[test]
fn only_cover_files_are_served() {
    let t = TestLibrary::new("tags-serve");
    let m = t.music_folder("Music");
    m.add("a.wav", &Tags { cover: true, ..Tags::default() });
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    let cover = track(&t, "a.wav").cover.unwrap();
    let serve = |address: &str| covers::serve(t.library.covers(), &address.parse().unwrap());
    let ok = serve(&format!("cover://localhost/{cover}?w=300"));
    assert_eq!((ok.status().as_u16(), ok.headers()["Content-Type"].to_str().unwrap()), (200, "image/webp"));
    assert!(!ok.body().is_empty());
    for bad in ["cover://localhost/../library.db", "cover://localhost/library.db", &format!("cover://localhost/{cover}-50.jpg"), "cover://localhost/"] {
        assert_eq!(serve(bad).status().as_u16(), 404, "{bad}");
    }
}

#[test]
fn covers_from_before_webp_are_served_until_made_webp_once() {
    let t = TestLibrary::new("tags-old-covers");
    let m = t.music_folder("Music");
    m.add("a.wav", &Tags { cover: true, ..Tags::default() });
    let f = folder(&t, &m);
    scan(&t, &f, &m);
    // As Melue before 1.1.16 kept it: `<file>-300.jpg` and `-1000.jpg`, `file` without a type.
    let old = "0123456789abcdef0123456789abcdef";
    let dir = t.library.covers().dir().to_path_buf();
    for (px, shade) in [(300, 10), (1000, 20)] {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(px, px, image::Rgb([shade, 100, 200]))).save(dir.join(format!("{old}-{px}.jpg"))).unwrap();
    }
    t.library.conn().execute("UPDATE covers SET file = ?1", [old]).unwrap();
    let serve = |address: &str| covers::serve(t.library.covers(), &address.parse().unwrap());
    let small = serve(&format!("cover://localhost/{old}?w=300"));
    assert_eq!((small.status().as_u16(), image::load_from_memory(small.body()).unwrap().width()), (200, 300));
    assert_eq!(image::load_from_memory(serve(&format!("cover://localhost/{old}")).body()).unwrap().width(), 1000);
    assert!(t.library.cover_path(old).unwrap().is_file());

    // Made WebP: from the 1000 px one, `file` its id; the JPEGs go when the page has been told.
    assert_eq!(t.library.convert_covers().unwrap(), [old]);
    let now = track(&t, "a.wav").cover.unwrap();
    assert!(now.ends_with(".webp"), "{now}");
    assert_eq!(image::image_dimensions(t.library.cover_path(&now).unwrap()).unwrap(), (1000, 1000));
    t.library.remove_old_covers(&[old.to_string()]);
    assert!(!dir.join(format!("{old}-1000.jpg")).exists());
    // Once: nothing more to do.
    assert!(t.library.convert_covers().unwrap().is_empty());
}

#[test]
fn reading_a_thousand_songs_tags() {
    let t = TestLibrary::new("tags-big");
    let m = t.music_folder("Music");
    for album in 0..40 {
        for n in 1..=25 {
            let tags = Tags { cover_color: Some([album as u8 * 6, 0, 0]), ..Tags::song("Song", "Artist", &format!("Album {album}"), n) };
            m.add(&format!("Album {album}/{n:02}.wav"), &tags);
        }
    }
    let f = folder(&t, &m);
    t.library.apply_scan(f.id, &list_folder(&m.root).unwrap().songs).unwrap();
    let start = Instant::now();
    let mut updates = 0;
    let s = t.library.read_tags(&open_local, &mut |_, _| updates += 1).unwrap();
    let took = start.elapsed();
    println!("1000 songs, 40 covers: tags read in {took:?}");
    assert_eq!((s.tags_read, covers(&t)), (1000, 40));
    assert_eq!(updates, 20, "progress after every batch of 50");
    assert!(took < Duration::from_secs(60), "took {took:?}");
}
