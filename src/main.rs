//! Makes maps of newer versions of Battlezone: Combat Commander open in 2.0.185.

#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

use crate::game::Game;
use crate::places::{Labels, Place};
use crate::settings::Settings;

mod before;
mod bzn;
mod game;
mod i18n;
mod places;
mod settings;
mod terrain;
#[cfg(test)]
mod tests;
mod ui;

/// Text for Windows, with a zero at the end.
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    match args.as_slice() {
        [from, to, folder] if to.as_os_str() == "--to" => without_window(from, folder),
        // A map or a folder dropped on the program itself.
        _ => {
            ui::run(args.first().map(PathBuf::as_path));
            ExitCode::SUCCESS
        }
    }
}

/// `program map-or-folder --to new-folder`
fn without_window(from: &Path, to: &Path) -> ExitCode {
    // A program with windows has no console of its own.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    i18n::set(Settings::load().russian);
    let game = Game::find();
    let mut labels = Labels::of_game(&game);
    let place = Place::read(from, &game, &mut labels);
    if place.maps.is_empty() {
        eprintln!("{} {}", tr!("There are no maps (.bzn) in", "Нет карт (.bzn) в"), from.display());
        return ExitCode::FAILURE;
    }
    match place.copy(to, &mut labels) {
        Ok(report) => {
            println!("{} {}", tr!("Files converted:", "Переведено файлов:"), report.converted);
            report.left.iter().for_each(|(file, why)| eprintln!("{file}: {why}"));
            if report.left.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
