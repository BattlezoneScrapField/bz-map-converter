//! Where the game, its maps and its settings are on this computer.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

use crate::wide;

#[derive(Clone, Default, Debug)]
pub struct Game {
    /// `Documents\My Games\Battlezone Combat Commander\addon`: the game reads it first.
    pub addon: Option<PathBuf>,
    /// The game itself, in one of the Steam libraries.
    pub folder: Option<PathBuf>,
    /// What the player has subscribed to.
    pub workshop: Option<PathBuf>,
    /// 185 for 2.0.185.
    pub build: Option<u32>,
}

impl Game {
    pub fn find() -> Game {
        let libraries = libraries();
        let first = |path: &str| libraries.iter().map(|l| l.join(path)).find(|p| p.is_dir());
        let folder = first("steamapps/common/BZ2R");
        Game {
            addon: documents().map(|d| d.join("addon")),
            build: folder.as_ref().and_then(|f| build(&f.join("battlezone2.exe"))),
            workshop: first("steamapps/workshop/content/624970"),
            folder,
        }
    }
}

/// The game's folder in the documents, once it has run.
fn documents() -> Option<PathBuf> {
    let path = unsafe {
        let mut text: *mut u16 = null_mut();
        let found = SHGetKnownFolderPath(&FOLDERID_Documents, 0, null_mut(), &mut text) >= 0;
        let len = if found { (0..).take_while(|&i| *text.add(i) != 0).count() } else { 0 };
        let path = if found {
            String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
        } else {
            String::new()
        };
        CoTaskMemFree(text as *const _);
        PathBuf::from(path)
    };
    Some(path.join(r"My Games\Battlezone Combat Commander")).filter(|p| p.is_dir())
}

fn registry(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let (key, value) = (wide(key), wide(value));
    let code = unsafe {
        let to = text.as_mut_ptr() as *mut _;
        RegGetValueW(root, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), to, &mut size)
    };
    let len = text.iter().position(|&c| c == 0)?;
    (code == 0 && len > 0).then(|| String::from_utf16_lossy(&text[..len]))
}

/// Folders where Steam keeps games. Its own is one of them.
fn libraries() -> Vec<PathBuf> {
    let Some(steam) = registry(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else {
        return Vec::new();
    };
    let steam = PathBuf::from(steam);
    let list = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut all = listed(&list);
    all.push(steam);
    all
}

/// Lines `"path" "D:\\Games"` of Steam's list.
fn listed(list: &str) -> Vec<PathBuf> {
    list.lines()
        .filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().strip_prefix('"')?.strip_suffix('"'))
        .map(|p| PathBuf::from(p.replace(r"\\", r"\")))
        .collect()
}

/// The third number of a program's version.
fn build(program: &Path) -> Option<u32> {
    let path = wide(program);
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        let mut data = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr() as *mut _) == 0 {
            return None;
        }
        let (mut info, mut len) = (null_mut(), 0);
        if VerQueryValueW(data.as_ptr() as *const _, wide("\\").as_ptr(), &mut info, &mut len) == 0 {
            return None;
        }
        Some((*(info as *const VS_FIXEDFILEINFO)).dwFileVersionLS >> 16)
    }
}

/// All files in a folder and in those inside of it.
pub fn walk(folder: &Path) -> Vec<PathBuf> {
    fn go(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                // What cannot be read is not there for the game either.
                _ = go(&entry.path(), found);
            } else if kind.is_file() {
                found.push(entry.path());
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    _ = go(folder, &mut found);
    found.sort();
    found
}

pub fn ends(path: &Path, ending: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_libraries() {
        let list = "\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}";
        assert_eq!(listed(list), [PathBuf::from(r"D:\Games\Steam")]);
    }

    #[test]
    fn the_build_of_a_program() {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert!(build(&system.join("explorer.exe")).unwrap() >= 10000);
        assert_eq!(build(Path::new("nothing.exe")), None);
    }
}
