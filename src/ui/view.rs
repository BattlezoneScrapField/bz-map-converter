//! The page of the window.

use super::app::*;
use super::draw::*;
use super::frame::*;
use crate::bzn::State;
use crate::places::{Found, Home, Place};
use crate::tr;

pub const TITLE: i32 = 20;
/// Of the buttons at the right end of the title.
pub const TITLE_BUTTONS: i32 = 3 * 24 + 64;
const NAME: &str = "BZN Map Compatibility Converter";
/// What is said about a map. In the smallest window it leaves 260 for the picture: a map of
/// 256 pixels and its edge.
const WORDS: i32 = 88;

pub fn window(f: &mut Frame, app: &App, mut all: Rect, maximized: bool) {
    f.c.fill(all, BACKGROUND);
    title(f, all.top(TITLE), maximized);
    message(f, app, all.bottom(24));
    let hint = all.bottom(18);
    let mut page = Rect { l: all.l + 8, t: all.t + 8, r: all.r - 8, b: all.b - 2 };
    let left = page.left((page.w() * 2 / 5).min(360));
    page.l += 8;
    maps(f, app, left);
    match app.now() {
        Some((place, map)) => {
            actions(f, app, place, page.bottom(PRIMARY));
            page.b -= 8;
            chosen(f, app, place, map, page);
        }
        None => {
            f.c.sunken(page, SURFACE);
            let text = tr!(
                "Battlezone Combat Commander 2.0.185 does not open maps that were saved by its newer versions. \
                 This program makes a copy that every version opens.\n\nDrop a map or a folder with maps here.",
                "Battlezone Combat Commander 2.0.185 не открывает карты, сохранённые в более новых версиях. \
                 Эта программа делает копию, которую откроет любая.\n\nБрось сюда карту или папку с картами."
            );
            f.c.paragraph(page.inset(12), text, TEXT_SECONDARY);
        }
    }
    let below = f.hots.iter().rev().find(|h| h.rect.has(f.st.mouse));
    let focused = || f.hots.iter().find(|h| f.st.keyboard && f.st.focus == Some(h.act));
    let text = below.or_else(focused).map(|h| h.hint.clone()).unwrap_or_default();
    f.c.text(
        Rect { l: hint.l + 10, r: hint.r - 10, ..hint },
        &text,
        Font::Normal,
        TEXT_SECONDARY,
        Align::Left,
    );
}

fn title(f: &mut Frame, mut r: Rect, maximized: bool) {
    f.c.fill(r, SURFACE);
    f.button(r.right(24), "×", Act::Close, Look::Normal, "", false);
    f.button(r.right(24), if maximized { "▫" } else { "□" }, Act::Maximize, Look::Normal, "", false);
    f.button(r.right(24), "_", Act::Minimize, Look::Normal, "", false);
    f.button(r.right(64), tr!("Русский", "English"), Act::Language, Look::Normal, "", false);
    r.l += 8;
    let name = r.left(f.c.width(NAME, Font::Bold) + 8);
    f.c.text(name, NAME, Font::Bold, BORDER_HIGHLIGHT, Align::Left);
    f.c.text(r, env!("CARGO_PKG_VERSION"), Font::Small, TEXT_MUTED, Align::Left);
}

/// Where a map is, in a few words.
fn whereabouts(place: &Place) -> String {
    let folder = place.folder.file_name().unwrap_or_default().to_string_lossy();
    match place.home {
        Home::Addon => format!("addon\\{folder}"),
        Home::Workshop => format!("{} {folder}", tr!("Workshop", "Мастерская")),
        // The end says more than the beginning.
        Home::Elsewhere => match place.folder.parent().and_then(|p| p.file_name()) {
            Some(parent) => format!("…\\{}\\{folder}", parent.to_string_lossy()),
            None => place.folder.display().to_string(),
        },
    }
}

/// How a map is, in a word or two.
fn state(place: &Place, map: &Found) -> (&'static str, u32) {
    match map.look {
        Err(_) => (tr!("not clear", "не читается"), DANGER_TEXT),
        _ if place.in_game.is_some() => (tr!("in the game", "в игре"), GOOD),
        Ok((State::Mislabelled, _)) => (tr!("only 2.0.185", "только 2.0.185"), BORDER_HIGHLIGHT),
        _ if map.needs() => (tr!("to convert", "перевести"), BORDER_HIGHLIGHT),
        _ if place.originals > 0 => (tr!("converted", "переведена"), GOOD),
        _ => (tr!("fine", "в порядке"), TEXT_MUTED),
    }
}

fn maps(f: &mut Frame, app: &App, mut r: Rect) {
    let mut open = r.bottom(BUTTON);
    r.b -= GAP;
    let empty = if app.searching {
        tr!("Looking through the maps of the game…", "Смотрю карты игры…")
    } else if app.game.addon.is_none() && app.game.workshop.is_none() {
        tr!(
            "The game was not found. Open a map or drop a folder here.",
            "Игра не нашлась. Открой карту или брось сюда папку."
        )
    } else {
        tr!(
            "All maps of your game open in every version. Nothing to do.",
            "Все карты твоей игры откроет любая версия. Делать нечего."
        )
    };
    f.list(r, app.rows.len(), ROW, empty, |f, i, row| {
        let Some((place, map)) = app.row(i) else { return };
        let chosen = app.chosen == i;
        if chosen {
            f.c.fill(row, ACCENT_DEEP);
        }
        let mut row = Rect { l: row.l + 6, t: row.t + 2, r: row.r - 6, b: row.b - 2 };
        let whole = row;
        let mut line = row.top(14);
        let (word, color) = state(place, map);
        let at = line.right(f.c.width(word, Font::Small) + 1);
        f.c.text(at, word, Font::Small, color, Align::Left);
        line.r -= 6;
        let name = map.path.file_stem().unwrap_or_default().to_string_lossy();
        let bright = if chosen { BORDER_HIGHLIGHT } else { TEXT };
        f.c.text(line, &name, Font::Bold, bright, Align::Left);
        let quiet = if chosen { TEXT_SECONDARY } else { TEXT_MUTED };
        f.c.text(row, &whereabouts(place), Font::Small, quiet, Align::Left);
        f.hot(whole, Act::Row(i), "", false);
    });
    let hint = tr!(
        "You can also drop maps and folders on the window.",
        "Карты и папки можно и просто бросить в окно."
    );
    f.put(&mut open, tr!("Open a map…", "Карта…"), Act::OpenMap, Look::Normal, hint, false);
    f.put(&mut open, tr!("A folder…", "Папка…"), Act::OpenFolder, Look::Normal, hint, false);
    let label = tr!("Refresh", "Обновить");
    let hint = tr!(
        "Looks through addon and the Workshop again. F5 does it, too.",
        "Заново смотрит addon и Мастерскую. То же делает F5."
    );
    let at = open.right(f.button_width(label, Look::Normal));
    f.button(at, label, Act::Refresh, Look::Normal, hint, app.searching);
}

fn chosen(f: &mut Frame, app: &App, place: &Place, map: &Found, mut r: Rect) {
    let mut top = r.top(BUTTON);
    r.t += GAP;
    let label = tr!("Show the file", "Показать файл");
    let at = top.right(f.button_width(label, Look::Normal));
    let hint = map.path.display().to_string();
    f.button(at, label, Act::ShowFile, Look::Normal, &hint, false);
    top.r -= GAP;
    let name = map.path.file_name().unwrap_or_default().to_string_lossy();
    f.c.text(Rect { l: top.l + 2, ..top }, &name, Font::Bold, TEXT, Align::Left);

    let mut words = r.bottom(WORDS);
    r.b -= GAP;
    f.c.sunken(r, DEEP);
    match &app.picture {
        Some(picture) => f.c.picture(r.inset(2), picture),
        None => {
            let text = tr!(
                "No picture: there is no terrain (.ter) of a known version beside the map.",
                "Картинки нет: рядом с картой нет рельефа (.ter) известной версии."
            );
            f.c.paragraph(r.inset(10), text, TEXT_MUTED);
        }
    }
    let (word, color) = state(place, map);
    let mut line = words.top(16);
    f.c.text(line.left(f.c.width(word, Font::Bold) + 12), word, Font::Bold, color, Align::Left);
    let mut versions = format!("{} {}", tr!("map", "карта"), map.version);
    if let Some(v) = map.terrain {
        versions += &format!(", {} {v}", tr!("terrain", "рельеф"));
    }
    let count = place.maps.len();
    if count > 1 {
        versions += &format!(", {} {count}", tr!("maps in the folder:", "карт в папке:"));
    }
    f.c.text(line, &versions, Font::Normal, TEXT_MUTED, Align::Left);
    words.t += 2;
    f.c.paragraph(words, &verdict(app, place, map), TEXT);
}

/// What is the matter with a map, and what comes of it.
fn verdict(app: &App, place: &Place, map: &Found) -> String {
    let mut text = match &map.look {
        Err(trouble) => return trouble.text(),
        _ if !map.needs() && place.originals > 0 => tr!(
            "Every version of the game opens it now. The original lies beside it.",
            "Теперь её откроет любая версия игры. Оригинал лежит рядом."
        )
        .to_owned(),
        Ok((State::Fine, _)) if map.new_terrain() => tr!(
            "The map is fine, but its terrain is of a version that 2.0.185 does not know.",
            "Карта в порядке, но её рельеф версии, которую 2.0.185 не знает."
        )
        .to_owned(),
        Ok((State::Fine, _)) => {
            tr!("Every version of the game opens it.", "Её откроет любая версия игры.").to_owned()
        }
        Ok((State::Newer, extra)) => format!(
            "{} {extra}.",
            tr!(
                "Saved by a newer version of the game: 2.0.185 stumbles over it. Values to take out:",
                "Сохранена в более новой версии игры, 2.0.185 на ней спотыкается. Лишних значений:"
            )
        ),
        Ok((State::Mislabelled, _)) => tr!(
            "Says that it is newer than it is. 2.0.185 opens it, newer versions of the game do not. \
             Converted, it opens in all of them.",
            "Называет себя новее, чем есть. 2.0.185 её откроет, а более новые версии нет. \
             После перевода откроют все."
        )
        .to_owned(),
    };
    if let (Some(build), true, true) = (app.game.build, map.needs(), app.opens_here(map)) {
        text += &format!(
            " {} (2.0.{build}) {}",
            tr!("Your own game", "Твоя игра"),
            tr!("opens it as it is.", "откроет её и так.")
        );
    }
    if place.in_game.is_some() {
        text += tr!(
            " A converted copy is in the addon folder of the game.",
            " Переведённая копия лежит в папке addon игры."
        );
    }
    text
}

fn actions(f: &mut Frame, app: &App, place: &Place, mut r: Rect) {
    let (label, hint) = match app.step() {
        Some(Step::Convert) => (
            tr!("Convert", "Перевести"),
            tr!(
                "Right in this folder. The originals stay beside the maps, as *.original.",
                "Прямо в этой папке. Оригиналы останутся рядом, как *.original."
            ),
        ),
        Some(Step::Install) => (
            tr!("Put into the game", "Поставить в игру"),
            tr!(
                "A converted copy goes to the addon folder of the game. This folder does not change.",
                "Переведённая копия ляжет в папку addon игры. Эта папка не изменится."
            ),
        ),
        Some(Step::Remove) => (
            tr!("Take out of the game", "Убрать из игры"),
            tr!("The converted copy goes to the recycle bin.", "Переведённая копия уйдёт в корзину."),
        ),
        Some(Step::PutBack) => (
            tr!("Put the originals back", "Вернуть оригиналы"),
            tr!("The maps as they were before.", "Карты станут как были."),
        ),
        None => ("", ""),
    };
    if !label.is_empty() {
        f.put(&mut r, label, Act::Go, Look::Primary, hint, false);
    }
    if place.needs() {
        let hint = tr!(
            "A new folder with the converted map, wherever you like.",
            "Новая папка с переведённой картой, где захочешь."
        );
        f.put(&mut r, tr!("Save a copy…", "Сохранить копию…"), Act::Save, Look::Normal, hint, false);
    }
    let count = app.waiting().len();
    if count > 1 {
        let hint = tr!(
            "All folders of the list with something to do: your own right there, the others as copies in addon.",
            "Все папки списка, где есть что делать: твои на месте, остальные копиями в addon."
        );
        let label = format!("{} {count}", tr!("All folders:", "Все папки:"));
        f.put(&mut r, &label, Act::All, Look::Normal, hint, false);
    }
}

fn message(f: &mut Frame, app: &App, r: Rect) {
    f.c.fill(r, SURFACE);
    let (tone, text) = &app.message;
    let color = match tone {
        Tone::Good => GOOD,
        Tone::Bad => DANGER_TEXT,
    };
    f.c.text(Rect { l: r.l + 10, r: r.r - 10, ..r }, text, Font::Normal, color, Align::Left);
}
