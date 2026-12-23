use std::fs;
use std::path::PathBuf;

use super::app::{Ask, Step, Tone};
use super::*;
use crate::tests::*;

fn settings(russian: bool) -> Settings {
    Settings { russian, window: None }
}

/// The program after its search.
fn app_of(c: &Computer, russian: bool) -> App {
    let mut app = App::new(settings(russian), c.game.clone());
    app.found(places::find(&c.game, &mut Labels::of_game(&c.game)));
    app
}

fn canvas(w: i32, h: i32) -> (HDC, HBITMAP) {
    unsafe {
        let screen = GetDC(null_mut());
        let (dc, bitmap) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, w, h));
        SelectObject(dc, bitmap);
        ReleaseDC(null_mut(), screen);
        (dc, bitmap)
    }
}

fn paint(shell: &mut Shell, (w, h): (i32, i32)) {
    let (dc, bitmap) = canvas(w, h);
    shell.paint(dc, w, h, false);
    unsafe {
        DeleteDC(dc);
        DeleteObject(bitmap);
    }
}

/// In both languages and on several screens buttons stay inside of the smallest
/// window and do not cover each other.
#[test]
fn everything_fits_the_smallest_window() {
    let c = computer("fits");
    fs::create_dir_all(c.addon("own")).unwrap();
    fs::write(c.addon("own/x.bzn"), map(&PLAIN, 1200, 1200)).unwrap();
    for (dpi, russian) in [(96, true), (96, false), (120, true), (144, false), (192, true)] {
        let mut shell = Shell::new(app_of(&c, russian), dpi);
        for row in 0..2 {
            shell.app.choose(row);
            paint(&mut shell, (MIN.0 * dpi / 96, MIN.1 * dpi / 96));
            for act in [Act::Go, Act::Save, Act::All] {
                assert!(shell.hots.iter().any(|h| h.act == act), "{act:?}");
            }
            for (i, a) in shell.hots.iter().enumerate() {
                let r = a.rect;
                let place = format!("{russian} {dpi} {:?} {r:?}", a.act);
                assert!(r.l >= 0 && r.r <= MIN.0 && r.b <= MIN.1 && r.w() > 8 && r.h() > 8, "{place}");
                for b in &shell.hots[i + 1..] {
                    let o = b.rect;
                    let apart = r.r <= o.l || o.r <= r.l || r.b <= o.t || o.b <= r.t;
                    assert!(apart, "{place} and {:?} {o:?}", b.act);
                }
            }
        }
    }
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn a_map_of_the_workshop_goes_into_the_game() {
    let c = computer("window");
    let mut app = app_of(&c, false);
    assert_eq!((app.rows.len(), app.step()), (1, Some(Step::Install)));
    assert!(app.picture.is_some());
    assert!(!app.opens_here(app.now().unwrap().1));
    app.act(Act::Go);
    assert_eq!(app.message.0, Tone::Good, "{}", app.message.1);
    assert!(c.addon("123/arena.bzn").is_file());
    // One row for the map, not another one for its copy.
    assert_eq!((app.rows.len(), app.step()), (1, Some(Step::Remove)));
    app.act(Act::Refresh);
    app.found(places::find(&c.game, &mut Labels::of_game(&c.game)));
    assert_eq!((app.rows.len(), app.step()), (1, Some(Step::Remove)));
    // The next time the program starts without the Workshop: the copy itself.
    fs::rename(&c.shop, c.root.join("gone")).unwrap();
    let mut app = app_of(&c, false);
    assert_eq!((app.rows.len(), app.step()), (1, Some(Step::Remove)));
    // The recycle bin of the test would keep it, so it only gets lost here.
    fs::remove_dir_all(c.addon("123")).unwrap();
    app.act(Act::Go);
    assert_eq!((app.message.0, app.rows.len()), (Tone::Bad, 0));
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn own_maps_are_converted_and_put_back() {
    let c = computer("own");
    let path = c.addon("own/x.bzn");
    fs::create_dir_all(c.addon("own")).unwrap();
    fs::write(&path, map(&PLAIN, 1200, 1200)).unwrap();
    let mut app = app_of(&c, false);
    assert_eq!((app.rows.len(), app.step()), (2, Some(Step::Convert)));
    app.act(Act::Go);
    assert_eq!((app.message.0, app.step()), (Tone::Good, Some(Step::PutBack)));
    assert!(fs::read(&path).unwrap() == map(&PLAIN, 1192, 1192));
    app.act(Act::Go);
    assert_eq!((app.message.0, app.step()), (Tone::Good, Some(Step::Convert)));
    assert!(fs::read(&path).unwrap() == map(&PLAIN, 1200, 1200));
    // One that cannot be converted says why.
    fs::write(&path, map(&[Thing::Hall(false)], 1200, 1192)).unwrap();
    app.act(Act::Refresh);
    app.found(places::find(&c.game, &mut Labels::of_game(&c.game)));
    assert_eq!((app.now().unwrap().1.path.clone(), app.step()), (path, None));
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn all_folders_at_once() {
    let c = computer("all");
    fs::create_dir_all(c.addon("own")).unwrap();
    fs::write(c.addon("own/x.bzn"), map(&PLAIN, 1200, 1200)).unwrap();
    fs::create_dir_all(c.root.join("workshop/124")).unwrap();
    fs::write(c.root.join("workshop/124/X.bzn"), map(&PLAIN, 1200, 1200)).unwrap();
    let mut app = app_of(&c, false);
    assert_eq!(app.waiting().len(), 3);
    app.act(Act::All);
    // The game would not take a second map of the same name.
    assert!(
        app.message.0 == Tone::Bad && app.message.1.contains("124. X.bzn is already in own"),
        "{}",
        app.message.1
    );
    assert_eq!(app.waiting().len(), 1);
    assert!(fs::read(c.addon("own/x.bzn")).unwrap() == map(&PLAIN, 1192, 1192));
    assert!(c.addon("123/arena.ter").is_file());
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn maps_from_anywhere_are_opened() {
    let c = computer("open");
    let mixed = c.root.join("downloads");
    fs::create_dir_all(mixed.join("deep")).unwrap();
    fs::write(mixed.join("a.bzn"), map(&ALL, 1192, 1192)).unwrap();
    fs::write(mixed.join("b.ter"), ground(6)).unwrap();
    fs::write(mixed.join("deep/b.bzn"), map(&PLAIN, 1200, 1200)).unwrap();
    let mut app = app_of(&c, false);
    // Also those with which nothing is wrong.
    app.open(&mixed);
    assert_eq!((app.rows.len(), app.chosen), (3, 0));
    assert_eq!(app.now().unwrap().1.path, mixed.join("a.bzn"));
    app.go(1);
    let later = app.act(Act::Save);
    assert_eq!(later, Some(Later::Pick(Ask::Save)));
    let to = c.root.join("copies");
    fs::create_dir_all(&to).unwrap();
    assert_eq!(app.picked(Ask::Save, &to), Some(Later::Show(to.join("downloads (2.0.185)"))));
    assert!(fs::read(to.join("downloads (2.0.185)/deep/b.bzn")).unwrap() == map(&PLAIN, 1192, 1192));
    // Its terrain is as good as the map.
    fs::write(mixed.join("a.ter"), ground(5)).unwrap();
    app.open(&mixed.join("a.ter"));
    assert_eq!((app.rows.len(), app.now().unwrap().0.name()), (4, "a".into()));
    app.open(&c.root.join("BZ2R"));
    assert_eq!(app.message.0, Tone::Bad);
    // The search does not take away what was opened.
    app.act(Act::Refresh);
    app.found(places::find(&c.game, &mut Labels::of_game(&c.game)));
    assert_eq!(app.rows.len(), 4);
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn without_the_game_nothing_breaks() {
    let mut shell = Shell::new(App::new(settings(false), Game::default()), 96);
    paint(&mut shell, USUAL);
    let all: Vec<Act> = shell.hots.iter().map(|h| h.act).collect();
    for act in all.into_iter().chain([Act::Go, Act::Save, Act::ShowFile, Act::Row(7)]) {
        shell.app.act(act);
        shell.app.go(1);
        assert_eq!(shell.app.picked(Ask::Save, &PathBuf::from("nowhere")), None);
        paint(&mut shell, USUAL);
    }
    shell.app.found(Vec::new());
    paint(&mut shell, MIN);
}

/// `SHOTS=russian:row:size:file;… cargo test pictures_for -- --ignored`: with the maps of
/// this computer, and `OPEN=folder` before them.
#[test]
#[ignore = "needs the game and writes pictures"]
fn pictures_for_the_readme() {
    let game = Game::find();
    let found = places::find(&game, &mut Labels::of_game(&game));
    for shot in std::env::var("SHOTS").unwrap().split(';') {
        let [russian, name, size, to]: [&str; 4] = shot.split('|').collect::<Vec<_>>().try_into().unwrap();
        let mut app = App::new(settings(russian == "ru"), game.clone());
        app.found(found.clone());
        if let Some(path) = std::env::var_os("OPEN") {
            app.open(path.as_ref());
        }
        let row = (0..app.rows.len())
            .find(|&i| app.row(i).unwrap().1.path.to_string_lossy().ends_with(name))
            .unwrap_or_else(|| panic!("no {name}"));
        app.choose(row);
        let mut shell = Shell::new(app, 96);
        let (w, h) = size.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
        paint(&mut shell, (w, h));
        shell.show_chosen();
        let (dc, bitmap) = canvas(w, h);
        shell.paint(dc, w, h, false);
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w, -h);
        (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        unsafe { GetDIBits(dc, bitmap, 0, h as u32, data.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS) };
        let pixels: Vec<u8> = data.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        image::save_buffer(to, &pixels, w as u32, h as u32, image::ColorType::Rgb8).unwrap();
    }
}
