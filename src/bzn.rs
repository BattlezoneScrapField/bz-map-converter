//! Maps of Battlezone: Combat Commander (`.bzn`), and what 2.0.185 cannot read in them.
//!
//! A map is a list of values without names, so one value too many makes the game
//! read all that follows wrongly. Compared with 2.0.185 (map version 1192) the
//! later games write these on top, and nothing else in an ordinary map:
//!
//! | from | value                 | where                                        |
//! |------|-----------------------|----------------------------------------------|
//! | 1193 | `scriptPowerOverride` | powered buildings and gun towers             |
//! | 1195 | `ejectRatio`          | everything that drives, flies or walks       |
//! | 1197 | `isDamped`            | every object                                 |
//! | 1198 | `turnOff`             | once, near the end                           |
//! | 1203 | `senseCount` and its `senseHandle`s | motion sensors                 |
//!
//! Nothing is guessed: a map that does not fit this to the last value is refused.

use std::ops::Range;

use crate::tr;

/// The version that 2.0.185 writes itself.
pub const OLD: u32 = 1192;
/// The last version whose changes are known.
const KNOWN: u32 = 1203;

const POWER: u32 = 1193;
const RATIO: u32 = 1195;
const DAMPED: u32 = 1197;
const SENSE: u32 = 1203;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Every version of the game opens it.
    Fine,
    /// Has values that 2.0.185 does not know.
    Newer,
    /// Without these values, but it says that they are there: only 2.0.185 opens it.
    Mislabelled,
}

/// Why a map is left alone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trouble {
    NotAMap,
    SavedGame,
    TooNew(u32),
    Damaged,
    /// An object that is not built as expected.
    Object(String),
    /// Something of the old version stands where a new value may stand, too.
    Unclear(String),
    /// What an object is stands in its ODF file, and that is not here.
    NoFile(String),
    Terrain,
    Disk(String),
}

impl Trouble {
    pub fn text(&self) -> String {
        let of =
            |en: &str, ru: &str, what: &dyn std::fmt::Display| tr!(en, ru).replace("{}", &what.to_string());
        match self {
            Trouble::NotAMap => tr!("This is not a map of the game.", "Это не карта игры.").into(),
            Trouble::SavedGame => {
                tr!("This is a saved game, not a map.", "Это сохранение, а не карта.").into()
            }
            Trouble::TooNew(version) => of(
                "Map version {} is newer than this program knows. Look for a newer program.",
                "Версия карты {} новее, чем знает программа. Поищи программу поновее.",
                version,
            ),
            Trouble::Damaged => tr!(
                "The map is damaged or built in an unknown way.",
                "Карта повреждена или устроена незнакомо."
            )
            .into(),
            Trouble::Object(name) => {
                of("The object {} is built in an unknown way.", "Объект {} устроен незнакомо.", name)
            }
            Trouble::Unclear(name) => of(
                "Another program has changed this map before, and it cannot be told what is left at {}. \
                 Take the original of the map.",
                "Карту уже меняла другая программа, и по {} не понять, что там осталось. \
                 Возьми оригинал карты.",
                name,
            ),
            Trouble::NoFile(name) => of(
                "The file {}.odf is needed to read this map. Put it beside the map.",
                "Чтобы прочитать карту, нужен файл {}.odf. Положи его рядом с картой.",
                name,
            ),
            Trouble::Terrain => tr!(
                "The terrain is damaged or built in an unknown way.",
                "Рельеф повреждён или устроен незнакомо."
            )
            .into(),
            Trouble::Disk(e) => e.clone(),
        }
    }
}

/// Finds the `classLabel` of an object by the name of its file.
pub type Label<'a> = &'a mut dyn FnMut(&str) -> Option<String>;

/// Something on the map, seen from above.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub x: f32,
    pub z: f32,
    pub drives: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Map {
    pub version: u32,
    pub state: State,
    pub spots: Vec<Spot>,
    /// Where the digits of the version are.
    digits: Range<usize>,
    /// What 2.0.185 must not see, in the order of the file.
    cuts: Vec<Range<usize>>,
}

struct Header {
    version: u32,
    digits: Range<usize>,
    binary: bool,
    end: usize,
}

/// A line without its end, and where the next one starts.
fn line(data: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let rest = data.get(at..)?;
    let len = rest.iter().position(|&b| b == b'\n')?;
    let text = &rest[..len];
    Some((text.strip_suffix(b"\r").unwrap_or(text), at + len + 1))
}

/// `name [1] =` and its value on the next line.
fn field<'a>(data: &'a [u8], at: usize, name: &str) -> Option<(&'a [u8], usize, usize)> {
    let (text, value_at) = line(data, at)?;
    if text.strip_suffix(b" [1] =")? != name.as_bytes() {
        return None;
    }
    let (value, next) = line(data, value_at)?;
    Some((value, value_at, next))
}

fn header(data: &[u8]) -> Result<Header, Trouble> {
    let number = |value: &[u8]| std::str::from_utf8(value).ok()?.parse::<u32>().ok();
    let read = || {
        let (version, at, next) = field(data, 0, "version")?;
        let digits = at..at + version.len();
        let (kind, _, next) = field(data, next, "saveType")?;
        let (binary, _, end) = field(data, next, "binarySave")?;
        Some((Header { version: number(version)?, digits, binary: binary == b"true", end }, number(kind)?))
    };
    match read() {
        Some((header, 0)) => Ok(header),
        Some(_) => Err(Trouble::SavedGame),
        None => Err(Trouble::NotAMap),
    }
}

/// The version alone: enough for the most maps, and quick.
pub fn version(start: &[u8]) -> Result<u32, Trouble> {
    header(start).map(|h| h.version)
}

impl Map {
    pub fn read(data: &[u8], label: Label) -> Result<Map, Trouble> {
        let h = header(data)?;
        if h.version > KNOWN {
            return Err(Trouble::TooNew(h.version));
        }
        if h.version > OLD {
            return if h.binary { binary(data, h, label) } else { text(data, h) };
        }
        // Older maps have other layouts, and the game takes care of them all.
        let (version, digits) = (h.version, h.digits.clone());
        let spots = if h.binary {
            Records::read(data, h.end).map(|r| r.objects().iter().filter_map(|o| r.spot(o)).collect())
        } else {
            text(data, h).map(|m| m.spots)
        };
        Ok(Map { version, state: State::Fine, spots: spots.unwrap_or_default(), digits, cuts: Vec::new() })
    }

    /// The same map as 2.0.185 would have written it.
    pub fn convert(&self, data: &[u8]) -> Result<Vec<u8>, Trouble> {
        let mut out = Vec::with_capacity(data.len());
        out.extend(&data[..self.digits.start]);
        out.extend(OLD.to_string().bytes());
        let mut from = self.digits.end;
        for cut in &self.cuts {
            out.extend(&data[from..cut.start]);
            from = cut.end;
        }
        out.extend(&data[from..]);
        // Read once more, now by the rules of the old version.
        let h = header(&out)?;
        let same = if h.binary {
            let parts = Parts::find(&Records::read(&out, h.end)?, OLD, &mut |_| None)?;
            parts.cuts.is_empty() && parts.spots == self.spots
        } else {
            text(&out, h)?.cuts.is_empty()
        };
        if same { Ok(out) } else { Err(Trouble::Damaged) }
    }

    /// How many values have to go.
    pub fn extra(&self) -> usize {
        self.cuts.len()
    }
}

// ---- Text -----------------------------------------------------------------

/// Whether a value is where a map of this version has it: with all of its owners or with none.
fn fits(version: u32, from: u32, have: usize, all: usize) -> bool {
    have == if version >= from { all } else { 0 }
}

fn text(data: &[u8], h: Header) -> Result<Map, Trouble> {
    let (mut cuts, mut spots) = (Vec::new(), Vec::new());
    let (mut ratios, mut damped, mut others, mut crafts, mut objects) = (0, 0, 0, 0, 0);
    // The place of an object is the first one after its beginning.
    let (mut fresh, mut x) = (false, 0.0);
    let mut at = h.end;
    while let Some((words, next)) = line(data, at) {
        let count = match words {
            b"[GameObject]" => {
                fresh = true;
                None
            }
            b"  posit.x [1] =" if fresh => {
                x = float(data, next)?;
                None
            }
            b"  posit.z [1] =" if fresh => {
                spots.push(Spot { x, z: float(data, next)?, drives: false });
                fresh = false;
                None
            }
            b"isVisible [1] =" => {
                objects += 1;
                None
            }
            _ if words.starts_with(b"curPilot =") => {
                crafts += 1;
                spots.last_mut().ok_or(Trouble::Damaged)?.drives = true;
                None
            }
            b"ejectRatio [1] =" => Some(&mut ratios),
            b"isDamped [1] =" => Some(&mut damped),
            b"scriptPowerOverride [1] =" | b"senseCount [1] =" | b"senseHandle [1] =" => Some(&mut others),
            b"turnOff [1] =" => Some(&mut 0),
            _ => None,
        };
        let from = at;
        at = next;
        if let Some(count) = count {
            *count += 1;
            at = line(data, next).ok_or(Trouble::Damaged)?.1;
            cuts.push(from..at);
        }
    }
    let state = match ratios + damped + others {
        0 if fits(h.version, RATIO, 0, crafts) && fits(h.version, DAMPED, 0, objects) => State::Fine,
        0 => State::Mislabelled,
        _ if fits(h.version, RATIO, ratios, crafts) && fits(h.version, DAMPED, damped, objects) => {
            State::Newer
        }
        _ => return Err(Trouble::Damaged),
    };
    Ok(Map { version: h.version, state, spots, digits: h.digits, cuts })
}

fn float(data: &[u8], at: usize) -> Result<f32, Trouble> {
    let value = line(data, at).and_then(|(value, _)| std::str::from_utf8(value).ok()?.trim().parse().ok());
    value.ok_or(Trouble::Damaged)
}

// ---- Binary ---------------------------------------------------------------

/// Kinds of values: what the game calls them, and the number in the file.
const BOOL: u8 = 1;
const CHAR: u8 = 2;
const SHORT: u8 = 3;
const LONG: u8 = 4;
const FLOAT: u8 = 5;
const POINTER: u8 = 8;
const VECTOR: u8 = 9;
const MATRIX: u8 = 12;
const STRING: u8 = 13;

struct Record {
    kind: u8,
    /// With its three bytes in front.
    at: usize,
    data: Range<usize>,
}

struct Records<'a> {
    data: &'a [u8],
    all: Vec<Record>,
}

/// Numbers of records: where an object starts, and where what is its own starts.
struct Object {
    start: usize,
    body: usize,
    name: String,
}

impl<'a> Records<'a> {
    fn read(data: &'a [u8], mut at: usize) -> Result<Records<'a>, Trouble> {
        let mut all = Vec::new();
        while at < data.len() {
            let Some(&[kind, low, high]) = data.get(at..at + 3) else { return Err(Trouble::Damaged) };
            let (start, room) = (at + 3, u16::from_le_bytes([low, high]) as usize);
            let end = match kind {
                // This one ends with a zero, and the number is the room that it has.
                STRING => {
                    let rest = &data[start..data.len().min(start + room)];
                    start + rest.iter().position(|&b| b == 0).ok_or(Trouble::Damaged)? + 1
                }
                0..=14 => start + room,
                _ => return Err(Trouble::Damaged),
            };
            if end > data.len() {
                return Err(Trouble::Damaged);
            }
            all.push(Record { kind, at, data: start..end });
            at = end;
        }
        Ok(Records { data, all })
    }

    fn is(&self, i: usize, kind: u8, size: usize) -> bool {
        self.all.get(i).is_some_and(|r| r.kind == kind && r.data.len() == size)
    }

    fn is_kind(&self, i: usize, kind: u8) -> bool {
        self.all.get(i).is_some_and(|r| r.kind == kind)
    }

    /// Several values of one kind and size.
    fn are(&self, from: usize, count: usize, kind: u8, size: usize) -> bool {
        (from..from + count).all(|i| self.is(i, kind, size))
    }

    fn value(&self, i: usize) -> &'a [u8] {
        self.all.get(i).map_or(&[], |r| &self.data[r.data.clone()])
    }

    fn number(&self, i: usize) -> Option<u32> {
        if self.is(i, LONG, 4) { Some(u32::from_le_bytes(self.value(i).try_into().ok()?)) } else { None }
    }

    /// The bytes of a record in the file.
    fn place(&self, i: usize) -> Range<usize> {
        self.all[i].at..self.all[i].data.end
    }

    /// A length and as many letters, and the record after them.
    fn text(&self, i: usize) -> Option<(&'a [u8], usize)> {
        if !self.is(i, CHAR, 1) {
            return None;
        }
        match self.value(i)[0] as usize {
            0 => Some((&[], if self.is(i + 1, CHAR, 0) { i + 2 } else { i + 1 })),
            len => self.is(i + 1, CHAR, len).then(|| (self.value(i + 1), i + 2)),
        }
    }

    /// The common beginning of an object: class, number, team, label, user, address, place.
    fn object(&self, start: usize) -> Option<Object> {
        let (name, mut i) = self.text(start)?;
        if name.is_empty() || name.contains(&0) || name.len() > 127 {
            return None;
        }
        let number = self.number(i)?;
        i += 1;
        if !self.is(i, CHAR, 1) && !self.is(i, LONG, 4) {
            return None;
        }
        i += 1;
        // Objects with a number of the game's own have no label.
        if number & 0x80_0000 == 0 {
            i = self.text(i)?.1;
        }
        let rest = self.is(i, BOOL, 1) && self.is(i + 1, POINTER, 4) && self.is(i + 2, MATRIX, 64);
        rest.then(|| Object { start, body: i + 3, name: String::from_utf8_lossy(name).into_owned() })
    }

    fn objects(&self) -> Vec<Object> {
        let mut all = Vec::new();
        let mut i = 0;
        while i < self.all.len() {
            match self.object(i) {
                Some(object) => {
                    i = object.body;
                    all.push(object);
                }
                None => i += 1,
            }
        }
        all
    }

    /// Where an object stands: the last row of its matrix.
    fn spot(&self, o: &Object) -> Option<Spot> {
        let at = |n: usize| {
            let bytes = self.value(o.body - 1).get(n * 4..n * 4 + 4)?;
            Some(f32::from_le_bytes(bytes.try_into().ok()?))
        };
        Some(Spot { x: at(12)?, z: at(14)?, drives: false })
    }

    /// What a building keeps of the one that stood there before, and the record after it.
    fn before(&self, i: usize) -> Option<usize> {
        let (name, mut i) = self.text(i)?;
        if name.is_empty() {
            return Some(i);
        }
        if self.is(i, MATRIX, 64) {
            i += 1;
        }
        if !self.are(i, 2, LONG, 4) {
            return None;
        }
        Some(self.text(self.text(i + 2)?.1)?.1)
    }

    /// Where a motion sensor ends to say what it sees, if this is one: how many objects, the
    /// objects, and then nothing or one record before the number at `power`.
    fn senses(&self, from: usize, power: usize) -> Option<usize> {
        let count = self.number(from)? as usize;
        let end = from.checked_add(1)?.checked_add(count)?;
        let fits = end <= power && self.are(from + 1, count, LONG, 4);
        (fits && (end == power || end + 1 == power && self.is_kind(end, LONG))).then_some(end)
    }
}

/// All places in a map where the versions differ.
#[derive(Default)]
struct Parts {
    crafts: usize,
    ratios: usize,
    /// Objects with the common part, and those of them with `isDamped`.
    objects: usize,
    damped: usize,
    /// Gun towers, and those of them with `scriptPowerOverride`.
    towers: usize,
    towers_power: usize,
    /// The first building with a number where `scriptPowerOverride` stands in newer maps.
    /// In older ones the number says where its power comes from.
    power: Option<String>,
    turn_off: bool,
    cuts: Vec<Range<usize>>,
    spots: Vec<Spot>,
}

impl Parts {
    fn find(r: &Records, version: u32, label: Label) -> Result<Parts, Trouble> {
        let objects = r.objects();
        // The name of the mission, three values, and how many objects there are.
        let count = r.text(0).and_then(|(_, i)| r.number(i + 3));
        if count != Some(objects.len() as u32) {
            return Err(Trouble::Damaged);
        }
        let mut parts = Parts::default();
        for (n, o) in objects.iter().enumerate() {
            let next = objects.get(n + 1).map(|o| o.start);
            parts.object(r, o, next, version, label)?;
        }
        // The last values of a map: entered, three owners, turnOff, two blocks of the interface.
        let blocks = r.all.len().checked_sub(2).filter(|&i| r.is(i, 0, 5824) && r.is(i + 1, 0, 2176));
        let blocks = blocks.filter(|&i| i > 5).ok_or(Trouble::Damaged)?;
        parts.turn_off = r.is(blocks - 1, BOOL, 1);
        let owners = blocks - 3 - parts.turn_off as usize;
        if !r.are(owners, 3, LONG, 4) || !r.is(owners - 1, BOOL, 1) {
            return Err(Trouble::Damaged);
        }
        if parts.turn_off {
            parts.cuts.push(r.place(blocks - 1));
        }
        Ok(parts)
    }

    fn object(
        &mut self,
        r: &Records,
        o: &Object,
        next: Option<usize>,
        version: u32,
        label: Label,
    ) -> Result<(), Trouble> {
        let unknown = || Trouble::Object(o.name.clone());
        let mut spot = r.spot(o).ok_or_else(unknown)?;
        // The common part: seven numbers, three vectors, the name.
        let end = next.unwrap_or(r.all.len());
        let common =
            (o.body..end.saturating_sub(9)).find(|&i| r.are(i, 7, FLOAT, 4) && r.are(i + 7, 3, VECTOR, 12));
        let Some(common) = common else {
            // Marks for the start of a player have only a name, in a field of 32 letters.
            if !r.is(o.body, CHAR, 32) || next.is_some_and(|next| next != o.body + 1) {
                return Err(unknown());
            }
            self.spots.push(spot);
            return Ok(());
        };
        let name = r.text(common + 10).ok_or_else(unknown)?.1;
        if !r.is(name, CHAR, 1) || !r.is(name + 1, SHORT, 2) {
            return Err(unknown());
        }
        self.objects += 1;
        let has_damped = r.is(name + 2, SHORT, 2) && r.is(name + 3, LONG, 4);
        if !has_damped && !r.is(name + 2, LONG, 4) {
            return Err(unknown());
        }

        // Everything that moves has its ammunition and its pilot before the common part.
        let craft = |end: usize| {
            (o.body..end).find(|&i| {
                r.is(i, LONG, 4) && r.are(i + 1, 3, FLOAT, 4) && r.text(i + 4).is_some_and(|(_, i)| i == end)
            })
        };
        let has_ratio = craft(common).is_none() && common > o.body && r.is(common - 1, FLOAT, 4);
        if let Some(abandoned) = craft(common - has_ratio as usize) {
            self.crafts += 1;
            spot.drives = true;
            // A gun tower also has where its power comes from, and what stood there before.
            let sources = r.is_kind(o.body, LONG) as usize;
            match r.before(o.body + sources) {
                Some(i) if i == abandoned => self.towers += 1,
                Some(i) if i + 1 == abandoned && r.is(i, LONG, 4) => {
                    self.towers += 1;
                    self.towers_power += 1;
                    self.cuts.push(r.place(i));
                }
                _ => {}
            }
            if has_ratio {
                self.ratios += 1;
                self.cuts.push(r.place(common - 1));
            }
        } else if let Some(power) =
            (o.body..common).find(|&i| r.is(i, LONG, 4) && r.before(i + 1) == Some(common))
        {
            if version >= SENSE
                && let Some(end) = r.senses(o.body, power)
                && label(&o.name).ok_or_else(|| Trouble::NoFile(o.name.clone()))? == "sensor"
            {
                self.cuts.push(r.all[o.body].at..r.all[end].at);
            }
            if version >= POWER {
                self.cuts.push(r.place(power));
            }
            self.power.get_or_insert(o.name.clone());
        }
        if has_damped {
            self.damped += 1;
            self.cuts.push(r.place(name + 2));
        }
        self.spots.push(spot);
        Ok(())
    }
}

fn binary(data: &[u8], h: Header, label: Label) -> Result<Map, Trouble> {
    let parts = Parts::find(&Records::read(data, h.end)?, h.version, label)?;
    let as_told = fits(h.version, RATIO, parts.ratios, parts.crafts)
        && fits(h.version, DAMPED, parts.damped, parts.objects)
        && fits(h.version, POWER, parts.towers_power, parts.towers);
    let state = if as_told {
        // The old game does not mind `turnOff`: it has read all it needs by then.
        if parts.cuts.len() > parts.turn_off as usize { State::Newer } else { State::Fine }
    } else if parts.ratios + parts.damped > 0 {
        return Err(Trouble::Damaged);
    } else if let Some(name) = parts.power {
        return Err(Trouble::Unclear(name));
    } else if parts.towers_power > 0 {
        State::Newer
    } else {
        State::Mislabelled
    };
    Ok(Map { version: h.version, state, spots: parts.spots, digits: h.digits, cuts: parts.cuts })
}
