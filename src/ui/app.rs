//! What the window shows and what its buttons do.

use std::path::{Path, PathBuf};

use crate::bzn::State;
use crate::game::Game;
use crate::places::{self, Found, Home, Labels, Place, Report};
use crate::settings::Settings;
use crate::terrain::Picture;
use crate::{i18n, tr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// A row of the list.
    Row(usize),
    OpenMap,
    OpenFolder,
    Refresh,
    ShowFile,
    /// The big button: what it does depends on the map.
    Go,
    Save,
    /// The big button for every folder that waits for it.
    All,
    Language,
    Minimize,
    Maximize,
    Close,
}

/// What the big button does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// In the game's own folder: right there.
    Convert,
    Install,
    Remove,
    PutBack,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Map,
    Folder,
    /// Where to make a folder with the copy.
    Save,
}

/// What only the window can do.
#[derive(PartialEq, Debug)]
pub enum Later {
    Pick(Ask),
    Search,
    Show(PathBuf),
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Good,
    Bad,
}

pub struct App {
    pub settings: Settings,
    pub game: Game,
    labels: Labels,
    /// What the player has opened, the last first. The found ones come after them.
    opened: Vec<PathBuf>,
    pub places: Vec<Place>,
    /// Numbers of a place and of a map in it.
    pub rows: Vec<(usize, usize)>,
    pub chosen: usize,
    pub picture: Option<Picture>,
    pub message: (Tone, String),
    /// While the folders of the game are looked through.
    pub searching: bool,
}

impl App {
    pub fn new(settings: Settings, game: Game) -> App {
        i18n::set(settings.russian);
        App {
            settings,
            labels: Labels::of_game(&game),
            game,
            opened: Vec::new(),
            places: Vec::new(),
            rows: Vec::new(),
            chosen: 0,
            picture: None,
            message: (Tone::Good, String::new()),
            searching: false,
        }
    }

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.message = (tone, text.into());
    }

    // ---- The list -------------------------------------------------------

    pub fn row(&self, i: usize) -> Option<(&Place, &Found)> {
        let &(place, map) = self.rows.get(i)?;
        let place = self.places.get(place)?;
        Some((place, place.maps.get(map)?))
    }

    pub fn now(&self) -> Option<(&Place, &Found)> {
        self.row(self.chosen)
    }

    /// What the search has brought.
    pub fn found(&mut self, found: Vec<Place>) {
        self.searching = false;
        self.fill(found);
    }

    /// Those that were opened, and then the found ones that are not among them.
    fn fill(&mut self, found: Vec<Place>) {
        let before = self.now().map(|(_, m)| m.path.clone());
        let opened = self.opened.iter().map(|p| Place::read(p, &self.game, &mut self.labels));
        self.places = opened.collect();
        let count = self.places.len();
        for place in found {
            let copy = |p: &Place| p.in_game.as_ref() == Some(&place.folder) && p.folder != place.folder;
            if !self.places.iter().any(|p| p.folder == place.folder && p.name() == place.name() || copy(p)) {
                self.places.push(place);
            }
        }
        // A copy of ours that came before the folder it is of.
        let copies: Vec<PathBuf> =
            self.places.iter().filter_map(|p| p.in_game.clone().filter(|f| *f != p.folder)).collect();
        self.places.retain(|p| !copies.contains(&p.folder));
        self.rows.clear();
        for (i, place) in self.places.iter().enumerate() {
            let whole = i < count || place.originals > 0 || place.in_game.is_some();
            let shown = |m: &Found| whole || m.needs() || m.look.is_err();
            self.rows.extend((0..place.maps.len()).filter(|&n| shown(&place.maps[n])).map(|n| (i, n)));
        }
        let same = |&i: &usize| self.row(i).map(|(_, m)| &m.path) == before.as_ref();
        let row = (0..self.rows.len()).find(same).unwrap_or(0);
        self.choose(row);
    }

    pub fn choose(&mut self, row: usize) {
        self.chosen = row.min(self.rows.len().saturating_sub(1));
        self.picture = self.now().and_then(|(_, m)| m.picture());
    }

    pub fn go(&mut self, by: i32) {
        if let Some(last) = self.rows.len().checked_sub(1) {
            let row = (self.chosen as i32).saturating_add(by).clamp(0, last as i32) as usize;
            self.message.1.clear();
            self.choose(row);
        }
    }

    /// A map or a folder with maps.
    pub fn open(&mut self, path: &Path) {
        // The terrain or another file of a map is as good as the map itself.
        let map = path.with_extension("bzn");
        let path = if path.is_dir() || !map.is_file() { path } else { &map };
        let place = Place::read(path, &self.game, &mut self.labels);
        if place.maps.is_empty() {
            let text = tr!("There are no maps (.bzn) in", "Нет карт (.bzn) в");
            return self.say(Tone::Bad, format!("{text} {}", path.display()));
        }
        self.opened.retain(|p| p != path);
        self.opened.insert(0, path.to_owned());
        self.message.1.clear();
        self.chosen = 0;
        self.rows.clear();
        self.again();
    }

    /// Looks at the known folders once more, without a search for others.
    fn again(&mut self) {
        let mut places = self.places.clone();
        places.retain(|p| p.folder.exists());
        for place in &mut places {
            let map = place.maps.first().map(|m| m.path.clone());
            let single = place.is_single();
            *place = Place::read(
                if single { map.as_deref().unwrap_or(&place.folder) } else { &place.folder },
                &self.game,
                &mut self.labels,
            );
        }
        self.fill(places);
    }

    // ---- What can be done -----------------------------------------------

    /// What the big button does for the chosen map.
    pub fn step(&self) -> Option<Step> {
        self.step_of(self.now()?.0)
    }

    fn step_of(&self, place: &Place) -> Option<Step> {
        match place.home {
            _ if place.in_game.is_some() => Some(Step::Remove),
            Home::Addon if place.needs() => Some(Step::Convert),
            Home::Addon if place.originals > 0 => Some(Step::PutBack),
            _ if place.needs() && self.game.addon.is_some() => Some(Step::Install),
            _ => None,
        }
    }

    /// Folders that wait to be converted, there or into the game.
    pub fn waiting(&self) -> Vec<(usize, Step)> {
        let steps = self.places.iter().enumerate().filter_map(|(i, p)| Some((i, self.step_of(p)?)));
        steps.filter(|(_, step)| [Step::Convert, Step::Install].contains(step)).collect()
    }

    /// Whether the player's own game opens the map without any of this.
    pub fn opens_here(&self, map: &Found) -> bool {
        let new = self.game.build.is_some_and(|b| b > 185);
        match map.look {
            Ok((State::Newer, _)) => new,
            Ok((State::Mislabelled, _)) => !new && !map.new_terrain(),
            Ok((State::Fine, _)) => new || !map.new_terrain(),
            Err(_) => false,
        }
    }

    pub fn act(&mut self, act: Act) -> Option<Later> {
        match act {
            Act::Row(i) => {
                self.message.1.clear();
                self.choose(i);
            }
            Act::OpenMap => return Some(Later::Pick(Ask::Map)),
            Act::OpenFolder => return Some(Later::Pick(Ask::Folder)),
            Act::Refresh if self.searching => {}
            Act::Refresh => {
                self.message.1.clear();
                self.searching = true;
                return Some(Later::Search);
            }
            Act::ShowFile => return self.now().map(|(_, m)| Later::Show(m.path.clone())),
            Act::Go => {
                let step = self.step()?;
                self.make(step);
            }
            Act::All => self.make_all(),
            Act::Save => return self.now().is_some_and(|(p, _)| p.needs()).then_some(Later::Pick(Ask::Save)),
            Act::Language => {
                self.settings.russian = !self.settings.russian;
                i18n::set(self.settings.russian);
                self.message.1.clear();
            }
            Act::Minimize => return Some(Later::Minimize),
            Act::Maximize => return Some(Later::Maximize),
            Act::Close => return Some(Later::Close),
        }
        None
    }

    /// What was chosen in a dialog.
    pub fn picked(&mut self, ask: Ask, path: &Path) -> Option<Later> {
        if ask != Ask::Save {
            self.open(path);
            return None;
        }
        let place = &self.places[self.rows.get(self.chosen)?.0];
        match place.save(path, &mut self.labels) {
            Ok((folder, report)) => {
                self.tell(report, tr!("The copy is ready", "Копия готова"));
                Some(Later::Show(folder))
            }
            Err(e) => {
                self.say(Tone::Bad, e);
                None
            }
        }
    }

    fn make(&mut self, step: Step) {
        let Some(&(place, _)) = self.rows.get(self.chosen) else { return };
        let done = self.make_one(place, step);
        let text = match step {
            Step::Convert => tr!(
                "Converted. The originals are beside them, as *.original",
                "Готово. Оригиналы лежат рядом, как *.original"
            ),
            Step::PutBack => tr!("The originals are back", "Оригиналы на месте"),
            Step::Install => tr!("The map is in the game. Start it anew", "Карта в игре. Перезапусти её"),
            Step::Remove => {
                tr!("Out of the game. The folder is in the recycle bin", "Убрано из игры. Папка в корзине")
            }
        };
        match done {
            Ok(report) => self.tell(report, text),
            Err(e) => self.say(Tone::Bad, e),
        }
        self.again();
    }

    fn make_one(&mut self, place: usize, step: Step) -> Result<Report, String> {
        let (place, labels) = (&self.places[place], &mut self.labels);
        let none = PathBuf::new();
        match step {
            Step::Convert => place.convert(labels),
            Step::PutBack => place.put_back(labels),
            Step::Install => place.install(self.game.addon.as_ref().unwrap_or(&none), labels),
            Step::Remove => {
                places::remove(place.in_game.as_ref().unwrap_or(&none)).map(|_| Report::default())
            }
        }
    }

    fn make_all(&mut self) {
        let mut all = Report::default();
        for (i, step) in self.waiting() {
            match self.make_one(i, step) {
                Ok(report) => {
                    all.converted += report.converted;
                    all.left.extend(report.left);
                }
                Err(e) => all.left.push((self.places[i].name(), e)),
            }
        }
        let text = tr!("Everything is ready. Files converted:", "Всё готово. Переведено файлов:");
        self.tell(all, text);
        self.again();
    }

    /// What was done, or what was not.
    fn tell(&mut self, report: Report, text: &str) {
        match report.left.first() {
            None if text.ends_with(':') => self.say(Tone::Good, format!("{text} {}.", report.converted)),
            None => self.say(Tone::Good, format!("{text}.")),
            Some((file, why)) => {
                let more = match report.left.len() {
                    1 => String::new(),
                    n => format!(" (+{})", n - 1),
                };
                let left = tr!("Left as it was", "Осталось как было");
                self.say(Tone::Bad, format!("{left}: {file}{more}. {why}"));
            }
        }
    }
}
