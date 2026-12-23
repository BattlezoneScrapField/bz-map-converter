//! Folders with maps: what is in them, and what the program makes of them.
//!
//! A map in the game's `addon` folder is converted where it is, and the original
//! stays beside it. One from anywhere else is copied, and nothing in its own
//! folder changes.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use windows_sys::Win32::UI::Shell::*;

use crate::bzn::{self, Map, State, Trouble};
use crate::game::{Game, ends, walk};
use crate::{before, terrain, tr, wide};

/// The original of a file that was converted where it is.
const ORIGINAL: &str = ".original";
const PART: &str = ".part";
/// Tells a folder that we put into the game from any other.
const NOTE: &str = "BZN Map Compatibility Converter.txt";

/// Finds what an object is by its ODF file. Asked seldom, so it looks only then.
pub struct Labels {
    roots: Vec<PathBuf>,
    files: Option<HashMap<String, PathBuf>>,
}

impl Labels {
    /// The earlier folder goes first.
    pub fn new(roots: Vec<PathBuf>) -> Labels {
        Labels { roots, files: None }
    }

    pub fn of_game(game: &Game) -> Labels {
        let own = game.folder.as_ref().map(|f| f.join("bz2r_res"));
        Labels::new([game.addon.clone(), own, game.workshop.clone()].into_iter().flatten().collect())
    }

    pub fn find(&mut self, name: &str) -> Option<String> {
        let files = self.files.get_or_insert_with(|| {
            let mut files = HashMap::new();
            for path in self.roots.iter().flat_map(|r| walk(r)).filter(|p| ends(p, "odf")) {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
                files.entry(name).or_insert(path);
            }
            files
        });
        let (mut name, mut known) = (name.to_lowercase(), false);
        // The label may be another file, which goes on from there.
        for _ in 0..16 {
            let Some(path) = files.get(&name) else { return known.then_some(name) };
            let next = label(&String::from_utf8_lossy(&fs::read(path).ok()?))?;
            if next == name {
                return Some(name);
            }
            (name, known) = (next, true);
        }
        None
    }
}

/// `classLabel = "sensor" // words`
fn label(odf: &str) -> Option<String> {
    odf.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        let value = value.split("//").next()?.trim().trim_matches('"').trim();
        name.trim().eq_ignore_ascii_case("classLabel").then(|| value.to_lowercase())
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Home {
    /// The game's own folder for additions: maps there are the player's.
    Addon,
    Workshop,
    Elsewhere,
}

/// A map in a folder.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub version: u32,
    /// What it is, and how many values 2.0.185 does not know.
    pub look: Result<(State, usize), Trouble>,
    /// The version of the terrain beside it.
    pub terrain: Option<u32>,
}

impl Found {
    pub fn needs(&self) -> bool {
        self.new_terrain() || matches!(self.look, Ok((State::Newer | State::Mislabelled, _)))
    }

    pub fn new_terrain(&self) -> bool {
        self.terrain.is_some_and(|v| v > terrain::OLD)
    }

    /// The map itself and its terrain, to be shown.
    pub fn picture(&self) -> Option<terrain::Picture> {
        let map = content(&self.path).ok()?;
        let spots = Map::read(&map, &mut |_| None).map(|m| m.spots).unwrap_or_default();
        terrain::picture(&fs::read(self.path.with_extension("ter")).ok()?, &spots)
    }
}

/// A folder with maps, or a single map with the files of its name.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub folder: PathBuf,
    /// Set for a single map.
    stem: Option<String>,
    pub home: Home,
    pub maps: Vec<Found>,
    /// How many originals wait to come back.
    pub originals: usize,
    /// What we have put into the game: this folder or a copy of it.
    pub in_game: Option<PathBuf>,
}

/// What was done, and which files were left as they are, with the reason.
#[derive(Default, PartialEq, Debug)]
pub struct Report {
    pub converted: usize,
    pub left: Vec<(String, String)>,
}

impl Report {
    fn leave(&mut self, path: &Path, why: impl Into<String>) {
        self.left.push((file_name(path), why.into()));
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn with(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    path.into()
}

/// What an error of the disk means for the player.
fn explain(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => {
            tr!("The files are in use. Close the game and try again.", "Файлы заняты. Закрой игру и повтори.")
                .into()
        }
        _ => e.to_string(),
    }
}

/// A file, or the original of a map that version 0 of this program had converted.
fn content(path: &Path) -> io::Result<Vec<u8>> {
    let data = fs::read(path)?;
    let original = if ends(path, "bzn") { before::original(path, &data) } else { None };
    Ok(original.unwrap_or(data))
}

/// The same file for 2.0.185, or nothing if it is fine as it is.
fn convert(path: &Path, data: &[u8], labels: &mut Labels) -> Result<Option<Vec<u8>>, Trouble> {
    if ends(path, "bzn") {
        let map = Map::read(data, &mut |name| labels.find(name))?;
        return if map.state == State::Fine { Ok(None) } else { map.convert(data).map(Some) };
    }
    if ends(path, "ter") && terrain::version(data).is_some_and(|v| v > terrain::OLD) {
        return terrain::convert(data).map(Some);
    }
    Ok(None)
}

/// The first bytes: they hold the version of a map and of a terrain.
fn head(path: &Path) -> Vec<u8> {
    let mut data = Vec::new();
    _ = fs::File::open(path).and_then(|f| f.take(128).read_to_end(&mut data));
    data
}

fn look(path: &Path, labels: &mut Labels) -> Found {
    let terrain = terrain::version(&head(&path.with_extension("ter")));
    let old = bzn::version(&head(path)).ok().filter(|&v| v <= bzn::OLD && !before::beside(path).is_file());
    let read = match old {
        Some(version) => Ok((version, (State::Fine, 0))),
        None => content(path).map_err(|e| Trouble::Disk(explain(e))).and_then(|data| {
            let map = Map::read(&data, &mut |name| labels.find(name))?;
            Ok((map.version, (map.state, map.extra())))
        }),
    };
    let version = read.as_ref().map_or_else(|_| bzn::version(&head(path)).unwrap_or(0), |r| r.0);
    Found { path: path.to_owned(), version, look: read.map(|r| r.1), terrain }
}

/// The new file comes in place of the old one, whose original stays beside it.
fn swap(path: &Path, data: &[u8], new: &[u8]) -> io::Result<()> {
    let (part, original) = (with(path, PART), with(path, ORIGINAL));
    let notes = before::beside(path);
    let restored = notes.is_file() && fs::read(path)? != data;
    let done = fs::write(&part, new)
        .and_then(|_| if restored { fs::write(&original, data) } else { fs::rename(path, &original) })
        .and_then(|_| fs::rename(&part, path));
    if done.is_err() {
        if !path.exists() {
            _ = fs::rename(&original, path);
        }
        _ = fs::remove_file(&part);
    } else if restored {
        _ = fs::remove_file(notes);
    }
    done
}

impl Place {
    /// A folder or a single map.
    pub fn read(path: &Path, game: &Game, labels: &mut Labels) -> Place {
        let single = !path.is_dir();
        let folder = if single { path.parent().unwrap_or(path) } else { path };
        let stem = single.then(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        let within = |root: &Option<PathBuf>| root.as_ref().is_some_and(|r| path.starts_with(r));
        let home = match () {
            _ if within(&game.addon) => Home::Addon,
            _ if within(&game.workshop) => Home::Workshop,
            _ => Home::Elsewhere,
        };
        let mut place =
            Place { folder: folder.into(), stem, home, maps: Vec::new(), originals: 0, in_game: None };
        let files = place.all();
        let maps: Vec<_> = files.iter().filter(|p| ends(p, "bzn")).collect();
        place.maps = maps.iter().map(|p| look(p, labels)).collect();
        let kept = files.iter().filter(|p| ends(p, &ORIGINAL[1..])).count();
        let before = |p: &&&PathBuf| {
            !with(p, ORIGINAL).is_file()
                && before::beside(p).is_file()
                && fs::read(p).is_ok_and(|data| before::original(p, &data).is_some())
        };
        place.originals = kept + maps.iter().filter(before).count();
        let copies = game.addon.iter().flat_map(|a| place.names().map(|n| a.join(n)));
        place.in_game = [place.folder.clone()].into_iter().chain(copies).find(|f| f.join(NOTE).is_file());
        place
    }

    pub fn is_single(&self) -> bool {
        self.stem.is_some()
    }

    /// Of the map or of the folder.
    pub fn name(&self) -> String {
        self.stem.clone().unwrap_or_else(|| file_name(&self.folder))
    }

    /// What a converted copy may be called.
    fn names(&self) -> [String; 2] {
        [self.name(), format!("{} (2.0.185)", self.name())]
    }

    pub fn needs(&self) -> bool {
        self.maps.iter().any(Found::needs)
    }

    fn all(&self) -> Vec<PathBuf> {
        let Some(stem) = &self.stem else { return walk(&self.folder) };
        let start = format!("{}.", stem.to_lowercase());
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|e| e.path());
        files.filter(|p| p.is_file() && file_name(p).to_lowercase().starts_with(&start)).collect()
    }

    /// Without what this program and Windows keep there.
    fn files(&self) -> Vec<PathBuf> {
        let extra = |p: &PathBuf| {
            let name = file_name(p).to_lowercase();
            [ORIGINAL, PART, before::ENDING].iter().any(|e| name.ends_with(e))
                || [NOTE.to_lowercase().as_str(), "desktop.ini", "thumbs.db"].contains(&name.as_str())
        };
        self.all().into_iter().filter(|p| !extra(p)).collect()
    }

    /// Converts the files where they are. The originals stay beside them.
    pub fn convert(&self, labels: &mut Labels) -> Result<Report, String> {
        let mut report = Report::default();
        for path in self.files() {
            let data = content(&path).map_err(explain)?;
            match convert(&path, &data, labels) {
                Ok(None) => {}
                Err(trouble) => report.leave(&path, trouble.text()),
                Ok(Some(new)) => {
                    swap(&path, &data, &new).map_err(explain)?;
                    report.converted += 1;
                }
            }
        }
        Ok(report)
    }

    /// The originals come back, if the maps were not changed since.
    pub fn put_back(&self, labels: &mut Labels) -> Result<Report, String> {
        let mut report = Report::default();
        for path in self.all() {
            if let Some(name) = file_name(&path).strip_suffix(ORIGINAL) {
                let now = path.with_file_name(name);
                let made = convert(&now, &fs::read(&path).map_err(explain)?, labels);
                if fs::read(&now).is_ok_and(|data| made != Ok(Some(data))) {
                    report.leave(&now, tr!("changed since then", "с тех пор изменён"));
                    continue;
                }
                fs::rename(&path, &now).map_err(explain)?;
                report.converted += 1;
            } else if ends(&path, "bzn") && !with(&path, ORIGINAL).is_file() {
                let data = fs::read(&path).map_err(explain)?;
                let Some(original) = before::original(&path, &data) else { continue };
                let part = with(&path, PART);
                fs::write(&part, original)
                    .and_then(|_| fs::rename(&part, &path))
                    .and_then(|_| fs::remove_file(before::beside(&path)))
                    .map_err(explain)?;
                report.converted += 1;
            }
        }
        Ok(report)
    }

    /// A converted copy in a new folder.
    pub fn copy(&self, to: &Path, labels: &mut Labels) -> Result<Report, String> {
        if self.stem.is_none() && to.starts_with(&self.folder) {
            return Err(tr!(
                "Choose a folder outside of the map's own.",
                "Выбери папку вне папки самой карты."
            )
            .into());
        }
        if to.exists() {
            return Err(format!("{} {}", tr!("There is already", "Уже есть"), to.display()));
        }
        let mut report = Report::default();
        let mut fill = || {
            for path in self.files() {
                let new = to.join(path.strip_prefix(&self.folder).unwrap_or(&path));
                fs::create_dir_all(new.parent().unwrap_or(to))?;
                if !ends(&path, "bzn") && !ends(&path, "ter") {
                    fs::copy(&path, &new)?;
                    continue;
                }
                let data = content(&path)?;
                match convert(&path, &data, labels) {
                    Ok(None) => fs::write(&new, data)?,
                    Ok(Some(made)) => {
                        fs::write(&new, made)?;
                        report.converted += 1;
                    }
                    Err(trouble) => {
                        report.leave(&path, trouble.text());
                        fs::write(&new, data)?;
                    }
                }
            }
            Ok(())
        };
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(explain)?;
        }
        // Made here and by nobody else, so half of a copy may go.
        fs::create_dir(to).map_err(explain)?;
        fill().inspect_err(|_| _ = fs::remove_dir_all(to)).map_err(explain)?;
        Ok(report)
    }

    /// A converted copy within a folder that the player has chosen.
    pub fn save(&self, within: &Path, labels: &mut Labels) -> Result<(PathBuf, Report), String> {
        let name = &self.names()[1];
        let numbered = (2..).map(|n| within.join(format!("{name} {n}")));
        let to = [within.join(name)].into_iter().chain(numbered).find(|p| !p.exists()).unwrap_or_default();
        Ok((to.clone(), self.copy(&to, labels)?))
    }

    /// A converted copy in the folder that the game reads first.
    pub fn install(&self, addon: &Path, labels: &mut Labels) -> Result<Report, String> {
        // The game stops at two files of one name.
        let key = |p: &Path| file_name(p).to_lowercase();
        let mut there: HashMap<String, PathBuf> = walk(addon).into_iter().map(|p| (key(&p), p)).collect();
        for path in self.files() {
            if let Some(other) = there.insert(key(&path), path.clone()) {
                return Err(format!(
                    "{} {} {}. {}",
                    file_name(&path),
                    tr!("is already in", "уже есть в"),
                    file_name(other.parent().unwrap_or(&other)),
                    tr!(
                        "The game does not take two files of one name.",
                        "Два файла с одним именем игра не принимает."
                    )
                ));
            }
        }
        let to = self.names().map(|n| addon.join(n)).into_iter().find(|p| !p.exists());
        let to =
            to.ok_or(tr!("There is already such a folder in addon.", "Такая папка в addon уже есть."))?;
        let report = self.copy(&to, labels)?;
        let note = format!(
            "Made by BZN Map Compatibility Converter: a copy for Battlezone 2.0.185 of\r\n{}\r\n\r\n\
             Take it out with the program, or close the game and delete this folder.\r\n\
             https://github.com/vacterro/bz-map-converter\r\n",
            self.folder.display()
        );
        fs::write(to.join(NOTE), note).map_err(explain)?;
        Ok(report)
    }
}

/// Puts a folder that we have made into the recycle bin.
pub fn remove(folder: &Path) -> Result<(), String> {
    let failed =
        || tr!("The files are in use. Close the game and try again.", "Файлы заняты. Закрой игру и повтори.");
    if !folder.join(NOTE).is_file() {
        return Err(failed().into());
    }
    let mut from = wide(folder);
    from.push(0);
    let code = unsafe {
        let mut what: SHFILEOPSTRUCTW = std::mem::zeroed();
        what.wFunc = FO_DELETE;
        what.pFrom = from.as_ptr();
        what.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
        SHFileOperationW(&mut what)
    };
    if code == 0 && !folder.exists() { Ok(()) } else { Err(failed().into()) }
}

/// Folders of the game where something is to be done or was done.
pub fn find(game: &Game, labels: &mut Labels) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    for root in [&game.addon, &game.workshop].into_iter().flatten() {
        for path in walk(root) {
            let ours = file_name(&path) == NOTE;
            let interesting = ours
                || ends(&path, &ORIGINAL[1..])
                || ends(&path, "bzn") && bzn::version(&head(&path)).is_ok_and(|v| v > bzn::OLD)
                || ends(&path, "ter") && terrain::version(&head(&path)).is_some_and(|v| v > terrain::OLD);
            // Files that lie right in the folder of additions are maps of their own.
            let name = file_name(&path);
            let folder = path.parent().unwrap_or(root);
            let single = root.join(name.split('.').next().unwrap_or_default()).with_extension("bzn");
            let at = if folder == root { single.as_path() } else { folder };
            let known = |p: &Place| {
                if p.stem.is_some() {
                    p.folder.join(p.name() + ".bzn") == at
                } else {
                    at.starts_with(&p.folder)
                }
            };
            if !interesting || places.iter().any(known) {
                continue;
            }
            let place = Place::read(at, game, labels);
            // A folder has the maps of those inside of it, too.
            places.retain(|p| p.stem.is_some() || !p.folder.starts_with(at));
            if place.needs() || place.originals > 0 || ours || place.maps.iter().any(|m| m.look.is_err()) {
                places.push(place);
            }
        }
    }
    places
}
