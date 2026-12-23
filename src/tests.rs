use std::fs;
use std::path::{Path, PathBuf};

use crate::bzn::{Map, State, Trouble};
use crate::game::Game;
use crate::places::{self, Home, Labels, Place};
use crate::terrain;

/// An empty folder that no other test uses.
pub fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bzn-map-converter-{name}-{}", std::process::id()));
    _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

// ---- Maps, made as the versions of the game write them --------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Thing {
    Start,
    Rock,
    Tank,
    /// With what stood there before, or without.
    Tower(bool),
    Hall(bool),
    /// And how many objects it sees.
    Sensor(u32),
}
use Thing::*;

pub const ALL: [Thing; 9] =
    [Start, Rock, Tank, Tower(false), Tower(true), Hall(false), Hall(true), Sensor(0), Sensor(3)];
/// Those without a power source: nothing is unclear about them.
pub const PLAIN: [Thing; 3] = [Start, Rock, Tank];

struct Writer(Vec<u8>);

impl Writer {
    fn put(&mut self, kind: u8, data: &[u8]) {
        self.0.push(kind);
        self.0.extend((data.len() as u16).to_le_bytes());
        self.0.extend(data);
    }
    fn long(&mut self, n: u32) {
        self.put(4, &n.to_le_bytes());
    }
    fn float(&mut self, n: f32) {
        self.put(5, &n.to_le_bytes());
    }
    fn text(&mut self, text: &str) {
        self.put(2, &[text.len() as u8]);
        if !text.is_empty() {
            self.put(2, text.as_bytes());
        }
    }
    fn before(&mut self, some: bool) {
        self.text(if some { "ibrecy" } else { "" });
        if some {
            self.put(12, &[1; 64]);
            self.long(5);
            self.long(6);
            self.text("label");
            self.text("name");
        }
    }

    fn object(&mut self, n: usize, thing: Thing, version: u32) {
        let odf = ["pspwn_1", "rock", "ivtank", "ibgtow", "ibrecy", "mydet"];
        self.text(match thing {
            Start => odf[0],
            Rock => odf[1],
            Tank => odf[2],
            Tower(_) => odf[3],
            Hall(_) => odf[4],
            Sensor(_) => odf[5],
        });
        self.long(0x0800 + n as u32);
        self.put(2, &[1]);
        self.text("unnamed");
        self.put(1, &[0]);
        self.put(8, &[1, 2, 3, 4]);
        let mut matrix = [0u8; 64];
        matrix[48..52].copy_from_slice(&(n as f32 * 8.0 - 20.0).to_le_bytes());
        matrix[56..60].copy_from_slice(&(10.0 - n as f32 * 4.0).to_le_bytes());
        self.put(12, &matrix);
        match thing {
            Start => return self.put(2, &[b'S'; 32]),
            Rock => {}
            Tank | Tower(_) => {
                if let Tower(some) = thing {
                    self.long(77);
                    self.before(some);
                    if version >= 1193 {
                        self.long(u32::MAX);
                    }
                }
                self.long(1);
                (0..3).for_each(|i| self.float(i as f32));
                self.text("ispilo");
                if version >= 1195 {
                    self.float(0.5);
                }
            }
            Hall(some) => {
                self.long(78);
                if version >= 1193 {
                    self.long(u32::MAX);
                }
                self.before(some);
            }
            Sensor(count) => {
                if version >= 1203 {
                    self.long(count);
                    (0..count).for_each(|i| self.long(900 + i));
                }
                self.long(79);
                if version >= 1193 {
                    self.long(u32::MAX);
                }
                self.before(false);
            }
        }
        (0..7).for_each(|i| self.float(i as f32));
        (0..3).for_each(|_| self.put(9, &[7; 12]));
        self.text("Its name");
        self.put(2, &[1]);
        self.put(3, &[1, 0]);
        if version >= 1197 {
            self.put(3, &[1, 0]);
        }
        self.long(3);
        self.put(3, &[2, 0]);
    }
}

/// `says` is the version in its first line, `is` the one by which it is built.
pub fn map(things: &[Thing], says: u32, is: u32) -> Vec<u8> {
    let head = format!("version [1] =\r\n{says}\r\nsaveType [1] =\r\n0\r\nbinarySave [1] =\r\ntrue\r\n");
    let mut w = Writer(head.into_bytes());
    w.text("multdm.bzn");
    w.long(1);
    w.put(1, &[0]);
    w.long(2);
    w.long(things.len() as u32);
    things.iter().enumerate().for_each(|(n, &thing)| w.object(n, thing, is));
    // A string ends with its zero, whatever its room is.
    w.0.extend([13, 16, 0, b'A', b'I', 0]);
    w.put(1, &[1]);
    (0..3).for_each(|i| w.long(i));
    if is >= 1198 {
        w.put(1, &[0]);
    }
    w.put(0, &vec![0; 5824]);
    w.put(0, &vec![0; 2176]);
    w.0
}

fn text_map(says: u32, is: u32, end: &str) -> Vec<u8> {
    let since = |v: u32, name: &str, value: &str| {
        if is >= v { format!("{name} [1] =\n{value}\n") } else { String::new() }
    };
    let object = |own: String| {
        format!(
            "[GameObject]\nPrjID [1] =\nivtank\ntransform [1] =\n  right.x [1] =\n1\n  posit.x [1] =\n-12.5\n  \
             posit.y [1] =\n3\n  posit.z [1] =\n4e1\n{own}isVisible [1] =\n1\n{}seen [1] =\n1\n",
            since(1197, "isDamped", "1")
        )
    };
    let tank = format!("curPilot = ispilo\n{}", since(1195, "ejectRatio", "0.5"));
    let hall = format!("powerHandle [1] =\n5\n{}saveClass = \n", since(1193, "scriptPowerOverride", "-1"));
    let map = format!(
        "version [1] =\n{says}\nsaveType [1] =\n0\nbinarySave [1] =\nfalse\nsize [1] =\n3\n{}{}{}{}",
        object(tank),
        object(String::new()),
        object(hall),
        since(1198, "turnOff", "false")
    );
    map.replace('\n', end).into_bytes()
}

fn sensor(name: &str) -> Option<String> {
    Some(if name == "mydet" { "sensor" } else { "recycler" }.into())
}

fn read(data: &[u8]) -> Result<Map, Trouble> {
    Map::read(data, &mut |name| sensor(name))
}

#[test]
fn every_version_becomes_the_old_one_byte_for_byte() {
    let old = map(&ALL, 1192, 1192);
    assert_eq!(read(&old).unwrap().state, State::Fine);
    for version in 1193..=1203 {
        let new = map(&ALL, version, version);
        let read = read(&new).unwrap();
        assert_eq!((read.version, read.state), (version, State::Newer), "{version}");
        assert!(read.convert(&new).unwrap() == old, "{version}");
    }
    let spots = read(&old).unwrap().spots;
    assert_eq!(spots.len(), ALL.len());
    assert_eq!(spots.iter().filter(|s| s.drives).count(), 0, "older maps show only places");
    let new = map(&ALL, 1203, 1203);
    let spots = read(&new).unwrap().spots;
    assert_eq!((spots[2].x, spots[2].z, spots[2].drives), (-4.0, 2.0, true));
}

#[test]
fn maps_as_text() {
    for end in ["\n", "\r\n"] {
        let old = text_map(1192, 1192, end);
        assert_eq!(read(&old).unwrap().state, State::Fine);
        for version in 1193..=1203 {
            let new = text_map(version, version, end);
            let map = read(&new).unwrap();
            assert_eq!(map.state, State::Newer, "{version}");
            assert!(map.convert(&new).unwrap() == old, "{version}");
            assert_eq!((map.spots[0].x, map.spots[0].z, map.spots[0].drives), (-12.5, 40.0, true));
        }
        // Without its values, but with a new number.
        let map = read(&text_map(1200, 1192, end)).unwrap();
        assert_eq!(map.state, State::Mislabelled);
        assert!(map.convert(&text_map(1200, 1192, end)).unwrap() == old);
        assert_eq!(read(&text_map(1200, 1195, end)), Err(Trouble::Damaged));
    }
}

/// The first program for this took out only some of the values and left the number.
#[test]
fn maps_that_say_a_wrong_version() {
    let old = map(&PLAIN, 1192, 1192);
    for version in [1196, 1200, 1203] {
        let wrong = map(&PLAIN, version, 1192);
        let read = read(&wrong).unwrap();
        assert_eq!(read.state, State::Mislabelled);
        assert!(read.convert(&wrong).unwrap() == old);
    }
    // Whether the number before a building is one of the old or of the new values.
    let things = [Tank, Hall(false)];
    assert_eq!(read(&map(&things, 1200, 1192)), Err(Trouble::Unclear("ibrecy".into())));
}

#[test]
fn what_is_not_understood_is_refused() {
    assert_eq!(read(b"GIF89a"), Err(Trouble::NotAMap));
    assert_eq!(read(&map(&ALL, 1204, 1203)), Err(Trouble::TooNew(1204)));
    let new = map(&ALL, 1203, 1203);
    let saved = String::from_utf8_lossy(&new[..70]).replace("saveType [1] =\r\n0", "saveType [1] =\r\n1");
    assert_eq!(read(saved.as_bytes()), Err(Trouble::SavedGame));
    // A sensor of a mod whose file is not here.
    let unknown = Map::read(&new, &mut |_| None);
    assert_eq!(unknown, Err(Trouble::NoFile("mydet".into())));
    // Cut off anywhere, or with one byte changed, a map never makes the program fall.
    for n in 0..new.len() - 8000 {
        assert!(read(&new[..n]).is_err(), "{n}");
        let mut other = new.clone();
        other[n] ^= 0x15;
        if let Ok(map) = read(&other) {
            _ = map.convert(&other);
        }
    }
}

// ---- Terrain ----------------------------------------------------------------

/// Four squares: two with a height and a colour for each point, two flat ones.
pub fn ground(version: u32) -> Vec<u8> {
    let mut data = b"TERR".to_vec();
    data.extend(version.to_le_bytes());
    [-16i16, -16, 16, 16].iter().for_each(|n| data.extend(n.to_le_bytes()));
    for square in 0..4 {
        let whole = square % 2 == 0;
        data.push(if whole { 0b11 } else { 0 });
        let points = if whole { 256 } else { 1 };
        (0..points).for_each(|n| data.extend(((n / 16) as f32).to_le_bytes()));
        (0..points).for_each(|_| data.extend([200, 100, 50]));
        data.extend([255, 0, 0, 0]);
        data.extend([9, 9, 9, 9]);
        if version == 6 {
            data.extend([0; 4]);
        }
    }
    data
}

#[test]
fn terrain_of_the_new_version() {
    let (old, new) = (ground(5), ground(6));
    assert_eq!((terrain::version(&old), terrain::version(&new)), (Some(5), Some(6)));
    assert!(terrain::convert(&new).unwrap() == old);
    let mut broken = new.clone();
    broken.pop();
    assert_eq!(terrain::convert(&broken), Err(Trouble::Terrain));
    assert_eq!(terrain::picture(&broken, &[]), None);

    let spots = read(&map(&ALL, 1203, 1203)).unwrap().spots;
    let picture = terrain::picture(&new, &spots).unwrap();
    assert_eq!((picture.w, picture.h), (32, 32));
    // The tank at -4, 2: 12 from the left, 18 from below.
    assert_eq!(picture.pixels[(31 - 18) * 32 + 12], 0xF0D060);
    assert!(picture == terrain::picture(&old, &spots).unwrap());
}

// ---- Folders ----------------------------------------------------------------

pub struct Computer {
    pub root: PathBuf,
    pub game: Game,
    pub shop: PathBuf,
}

/// The folders of a game, and one map with its files in the Workshop.
pub fn computer(name: &str) -> Computer {
    let root = folder(name);
    let folder = |path: &str| {
        let path = root.join(path);
        fs::create_dir_all(&path).unwrap();
        Some(path)
    };
    let game = Game {
        addon: folder("docs/addon"),
        folder: folder("BZ2R"),
        workshop: folder("workshop"),
        build: Some(185),
    };
    let shop = folder("workshop/123").unwrap();
    fs::create_dir_all(root.join("BZ2R/bz2r_res/odf")).unwrap();
    fs::write(
        root.join("BZ2R/bz2r_res/odf/mydet.odf"),
        "[GameObjectClass]\r\nclassLabel = \"ibdet\" // x\r\n",
    )
    .unwrap();
    fs::write(root.join("BZ2R/bz2r_res/odf/IBDET.odf"), "ClassLabel=\"Sensor\"").unwrap();
    fs::write(shop.join("arena.bzn"), map(&ALL, 1203, 1203)).unwrap();
    fs::write(shop.join("arena.ter"), ground(6)).unwrap();
    fs::write(shop.join("arena.inf"), "[DESCRIPTION]").unwrap();
    Computer { root, game, shop }
}

impl Computer {
    pub fn addon(&self, path: &str) -> PathBuf {
        self.game.addon.as_ref().unwrap().join(path)
    }
    fn labels(&self) -> Labels {
        Labels::of_game(&self.game)
    }
    fn read(&self, path: &Path) -> Place {
        Place::read(path, &self.game, &mut self.labels())
    }
}

fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_map_goes_into_the_game_and_out() {
    let c = computer("install");
    let place = c.read(&c.shop);
    assert_eq!((place.home, place.needs(), place.in_game.is_some()), (Home::Workshop, true, false));
    assert_eq!(place.maps[0].look, Ok((State::Newer, place.maps[0].look.as_ref().unwrap().1)));
    let report = place.install(&c.addon(""), &mut c.labels()).unwrap();
    assert_eq!((report.converted, report.left), (2, vec![]));
    let copy = c.addon("123");
    assert_eq!(files(&copy), ["BZN Map Compatibility Converter.txt", "arena.bzn", "arena.inf", "arena.ter"]);
    assert!(fs::read(copy.join("arena.bzn")).unwrap() == map(&ALL, 1192, 1192));
    assert!(fs::read(copy.join("arena.ter")).unwrap() == ground(5));
    // Its own folder is as it was.
    assert!(fs::read(c.shop.join("arena.bzn")).unwrap() == map(&ALL, 1203, 1203));
    assert_eq!(files(&c.shop).len(), 3);
    let place = c.read(&c.shop);
    assert_eq!(place.in_game.as_deref(), Some(copy.as_path()));
    // The same files twice would stop the game.
    let again = place.install(&c.addon(""), &mut c.labels()).unwrap_err();
    assert!(again.starts_with("arena.bzn"), "{again}");
    // Only what we have made goes.
    assert!(places::remove(&c.shop).is_err());
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn maps_in_addon_are_converted_in_place() {
    let c = computer("place");
    let own = c.addon("own/deep");
    fs::create_dir_all(&own).unwrap();
    let (new, old) = (map(&ALL, 1203, 1203), map(&ALL, 1192, 1192));
    fs::write(own.join("One.BZN"), &new).unwrap();
    fs::write(own.join("one.TER"), ground(6)).unwrap();
    fs::write(own.join("bad.bzn"), map(&[Hall(false)], 1200, 1192)).unwrap();
    fs::write(own.join("old.bzn"), &old).unwrap();
    let place = c.read(&c.addon("own"));
    assert_eq!((place.home, place.maps.len(), place.originals), (Home::Addon, 3, 0));
    let report = place.convert(&mut c.labels()).unwrap();
    assert_eq!((report.converted, report.left.len()), (2, 1));
    assert_eq!(report.left[0].0, "bad.bzn");
    assert!(fs::read(own.join("One.BZN")).unwrap() == old);
    assert!(fs::read(own.join("One.BZN.original")).unwrap() == new);
    let place = c.read(&c.addon("own"));
    assert_eq!((place.needs(), place.originals), (false, 2));
    // Nothing is done twice.
    assert_eq!(place.convert(&mut c.labels()).unwrap().converted, 0);

    // A map that was changed since stays, and its original, too.
    let other = map(&PLAIN, 1192, 1192);
    fs::write(own.join("One.BZN"), &other).unwrap();
    let report = place.put_back(&mut c.labels()).unwrap();
    assert_eq!((report.converted, report.left.len()), (1, 1));
    assert!(fs::read(own.join("One.BZN")).unwrap() == other);
    assert!(fs::read(own.join("one.TER")).unwrap() == ground(6));
    fs::write(own.join("One.BZN"), &old).unwrap();
    assert_eq!(place.put_back(&mut c.labels()).unwrap().converted, 1);
    assert!(fs::read(own.join("One.BZN")).unwrap() == new);
    assert_eq!(files(&own), ["One.BZN", "bad.bzn", "old.bzn", "one.TER"]);
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn a_single_map_takes_the_files_of_its_name() {
    let c = computer("single");
    let mixed = c.root.join("downloads");
    fs::create_dir_all(&mixed).unwrap();
    for name in ["a.bzn", "a.b.bzn", "ab.bzn", "A.lgt", "readme.txt"] {
        fs::write(mixed.join(name), map(&ALL, 1200, 1200)).unwrap();
    }
    fs::write(mixed.join("a.ter"), ground(6)).unwrap();
    let place = c.read(&mixed.join("a.bzn"));
    assert_eq!((place.home, place.name()), (Home::Elsewhere, "a".into()));
    let (to, report) = place.save(&c.root, &mut c.labels()).unwrap();
    assert_eq!(files(&to), ["A.lgt", "a.b.bzn", "a.bzn", "a.ter"]);
    assert_eq!((to.file_name().unwrap().to_str().unwrap(), report.converted), ("a (2.0.185)", 3));
    // A second copy has a name of its own, and none goes into the folder that is copied.
    assert_eq!(place.save(&c.root, &mut c.labels()).unwrap().0.file_name().unwrap(), "a (2.0.185) 2");
    // Into the folder where the map itself is, though, it may go.
    let beside = place.save(&mixed, &mut c.labels()).unwrap().0;
    assert_eq!(files(&beside).len(), 4);
    fs::remove_dir_all(beside).unwrap();
    let whole = c.read(&mixed);
    assert!(whole.copy(&c.root, &mut c.labels()).is_err());
    assert!(whole.save(&mixed, &mut c.labels()).is_err());
    assert_eq!(files(&mixed).len(), 6);
    fs::remove_dir_all(&c.root).unwrap();
}

#[test]
fn the_search_shows_only_what_matters() {
    let c = computer("search");
    let write = |path: PathBuf, data: Vec<u8>| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    };
    write(c.root.join("workshop/124/fine.bzn"), map(&ALL, 1192, 1192));
    write(c.root.join("workshop/125/new.ter"), ground(6));
    write(c.root.join("workshop/125/new.bzn"), map(&ALL, 1192, 1192));
    write(c.addon("loose.bzn"), map(&PLAIN, 1200, 1200));
    write(c.addon("loose2.bzn"), map(&ALL, 1192, 1192));
    write(c.addon("pack/a/x.bzn"), map(&PLAIN, 1200, 1200));
    write(c.addon("pack/z.bzn"), map(&PLAIN, 1200, 1192));
    let found = places::find(&c.game, &mut c.labels());
    let mut names: Vec<_> = found.iter().map(|p| (p.name(), p.maps.len())).collect();
    names.sort();
    let all = [("123", 1), ("125", 1), ("loose", 1), ("pack", 2)];
    assert_eq!(names, all.map(|(name, n)| (name.to_owned(), n)));
    fs::remove_dir_all(&c.root).unwrap();
}

/// What version 0 of this program has converted, wrongly with powered buildings.
#[test]
fn maps_that_were_converted_by_the_first_program() {
    let c = computer("before");
    let own = c.addon("own/one.bzn");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    let new = map(&ALL, 1200, 1200);
    // It took out these two values and nothing else.
    let old = map(&ALL, 1192, 1192);
    fs::write(&own, &old).unwrap();
    fs::write(crate::before::beside(&own), crate::before::notes(&new, &old)).unwrap();
    let place = c.read(own.parent().unwrap());
    // Known as the new map that it was.
    assert_eq!((place.maps[0].version, place.originals), (1200, 1));
    assert_eq!(place.convert(&mut c.labels()).unwrap().converted, 1);
    assert_eq!(files(own.parent().unwrap()), ["one.bzn", "one.bzn.original"]);
    assert!(fs::read(&own).unwrap() == old);
    assert_eq!(c.read(&own).put_back(&mut c.labels()).unwrap().converted, 1);
    assert!(fs::read(&own).unwrap() == new);

    fs::write(&own, &old).unwrap();
    fs::write(crate::before::beside(&own), crate::before::notes(&new, &old)).unwrap();
    assert_eq!(c.read(&own).put_back(&mut c.labels()).unwrap().converted, 1);
    assert!(fs::read(&own).unwrap() == new);
    assert_eq!(files(own.parent().unwrap()), ["one.bzn"]);
    fs::remove_dir_all(&c.root).unwrap();
}

/// `BZN_MAPS=folder cargo test every_map -- --ignored`: reads and converts all maps in a folder.
#[test]
#[ignore = "needs a folder with maps"]
fn every_map_in_a_folder() {
    let root = PathBuf::from(std::env::var_os("BZN_MAPS").expect("BZN_MAPS"));
    let mut labels = Labels::new(vec![root.clone()]);
    let (mut good, mut bad) = (0, Vec::new());
    for path in crate::game::walk(&root).into_iter().filter(|p| crate::game::ends(p, "bzn")) {
        let data = fs::read(&path).unwrap();
        let done = Map::read(&data, &mut |name| labels.find(name)).and_then(|map| {
            if map.state != State::Fine {
                let new = map.convert(&data)?;
                let again = Map::read(&new, &mut |_| None)?;
                assert_eq!((again.version, again.state), (crate::bzn::OLD, State::Fine));
            }
            Ok(())
        });
        match done {
            Ok(()) => good += 1,
            Err(Trouble::NotAMap | Trouble::SavedGame) => {}
            Err(trouble) => bad.push(format!("{}: {}", path.display(), trouble.text())),
        }
    }
    println!("{good} maps");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
