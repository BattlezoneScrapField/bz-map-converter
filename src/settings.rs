//! What the program remembers: `name=value` lines in the user's folder.

use std::fs;
use std::path::PathBuf;

use crate::i18n;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub russian: bool,
    pub window: Option<[i32; 4]>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { russian: i18n::system_russian(), window: None }
    }
}

/// `%LOCALAPPDATA%\BZN Map Compatibility Converter`
fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("BZN Map Compatibility Converter")
}

impl Settings {
    pub fn load() -> Settings {
        Settings::parse(&fs::read_to_string(folder().join("settings.txt")).unwrap_or_default())
    }

    /// Lines that make no sense are left out.
    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match name {
                "russian" => s.russian = value == "true",
                "window" => {
                    let numbers: Vec<i32> = value.split(' ').filter_map(|n| n.parse().ok()).collect();
                    s.window = numbers.try_into().ok();
                }
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let mut text = format!("russian={}\n", self.russian);
        if let Some(w) = self.window {
            text += &format!("window={}\n", w.map(|n| n.to_string()).join(" "));
        }
        text
    }

    pub fn save(&self) {
        _ = fs::create_dir_all(folder()).and_then(|_| fs::write(folder().join("settings.txt"), self.text()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back() {
        let s = Settings { russian: true, window: Some([1, -2, 3, 4]) };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse("window=big\nnonsense\n\u{0}=1"), Settings::default());
    }
}
