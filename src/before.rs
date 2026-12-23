//! What version 0 of this program left beside a map that it had converted: a
//! `.bzn.compat.json` file with all that it had cut out. With it the original
//! comes back to the last bit.

use std::fs;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

pub const ENDING: &str = ".compat.json";

/// The file beside a map.
pub fn beside(map: &Path) -> PathBuf {
    let mut path = map.as_os_str().to_owned();
    path.push(ENDING);
    path.into()
}

/// The original of a converted map, if the file beside it is there and fits.
pub fn original(map: &Path, data: &[u8]) -> Option<Vec<u8>> {
    let notes = fs::read_to_string(beside(map)).ok()?;
    restore(&notes, data)
}

/// The program has always written one value to a line.
fn restore(notes: &str, data: &[u8]) -> Option<Vec<u8>> {
    let values = |name: &str| {
        let start = format!("\"{name}\": ");
        let of = move |l: &str| Some(l.trim().strip_prefix(&start)?.trim_matches([',', '"']).to_owned());
        notes.lines().filter_map(of).collect::<Vec<_>>()
    };
    let one = |name: &str| values(name).into_iter().next();
    if one("format")? != "vrv-bzn-compat" || one("target_sha256")? != sha256(data) {
        return None;
    }
    let mut out = Vec::new();
    let mut from = 0;
    // How much longer the original is up to here.
    let mut cut = 0;
    for ((at, removed), inserted) in values("offset").iter().zip(values("removed")).zip(values("inserted")) {
        let at = at.parse::<usize>().ok()?.checked_sub(cut)?;
        let (removed, inserted) = (bytes(&removed)?, bytes(&inserted)?);
        out.extend(data.get(from..at)?);
        out.extend(&removed);
        from = at + inserted.len();
        cut = (cut + removed.len()).checked_sub(inserted.len())?;
    }
    out.extend(data.get(from..)?);
    (sha256(&out) == one("source_sha256")?).then_some(out)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect()
}

fn sha256(data: &[u8]) -> String {
    let mut hash = [0u8; 32];
    unsafe {
        let (from, to) = (data.as_ptr(), hash.as_mut_ptr());
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, from, data.len() as u32, to, 32);
    }
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A file as the first program wrote it: here with a single change that holds all.
#[cfg(test)]
pub fn notes(new: &[u8], old: &[u8]) -> String {
    let hex = |data: &[u8]| data.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let same = new.iter().zip(old).take_while(|(a, b)| a == b).count();
    format!(
        "{{\n  \"format\": \"vrv-bzn-compat\",\n  \"source_sha256\": \"{}\",\n  \"target_sha256\": \"{}\",\n  \
         \"changes\": [\n    {{\n      \"offset\": {same},\n      \"removed\": \"{}\",\n      \
         \"inserted\": \"{}\"\n    }}\n  ]\n}}\n",
        sha256(new),
        sha256(old),
        hex(&new[same..]),
        hex(&old[same..])
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_comes_back() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let (old, new) = (b"one, three, five", b"one, two, three, four, five");
        let notes = format!(
            "{{\n  \"format\": \"vrv-bzn-compat\",\n  \"source_sha256\": \"{}\",\n  \"target_sha256\": \"{}\",\n  \
             \"changes\": [\n    {{\n      \"offset\": 5,\n      \"removed\": \"74776f2c20\",\n      \"inserted\": \"\"\n    }},\n    \
             {{\n      \"offset\": 17,\n      \"removed\": \"666f75722c20\",\n      \"inserted\": \"\"\n    }}\n  ]\n}}\n",
            sha256(new),
            sha256(old)
        );
        assert_eq!(restore(&notes, old).unwrap(), new);
        // Changed since then: nothing to go back to.
        assert_eq!(restore(&notes, b"one, three, six"), None);
        assert_eq!(restore("{}", old), None);
    }
}
