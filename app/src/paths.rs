//! Folders and names shared with the service. See CONTRACT.md.
use std::env;
use std::path::{Path, PathBuf};

fn set(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home() -> PathBuf {
    set("BUSYCRAB_HOME")
        .unwrap_or_else(|| PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(".busycrab"))
}

/// The exe ships as `<root>/app/busycrab-app.exe`.
pub fn root() -> PathBuf {
    set("BUSYCRAB_ROOT")
        .or_else(|| Some(env::current_exe().ok()?.parent()?.parent()?.to_path_buf()))
        .unwrap_or_default()
}

/// Same name as `pipeName` in src/control.ts and `Program.Main` in tray/Tray.cs.
pub fn pipe_name(home: &Path) -> String {
    let mut name = String::from("busycrab-");
    let mut gap = false;
    for c in home.to_string_lossy().chars() {
        let keep = c.is_ascii_alphanumeric() || c == '_';
        if keep {
            name.push(c);
        } else if !gap {
            name.push('-');
        }
        gap = !keep;
    }
    name
}

pub fn node() -> PathBuf {
    set("ProgramFiles")
        .map(|p| p.join("nodejs").join("node.exe"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| "node.exe".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_run_of_other_characters_becomes_one_dash() {
        let name = |s: &str| pipe_name(Path::new(s));
        assert_eq!(name(r"C:\Users\me\.busycrab"), "busycrab-C-Users-me-busycrab");
        assert_eq!(name(r"D:\my_home 2\"), "busycrab-D-my_home-2-");
    }

    #[test]
    fn letters_outside_ascii_are_replaced_like_in_javascript() {
        assert_eq!(pipe_name(Path::new(r"C:\Users\Çağrı Işık\x")), "busycrab-C-Users-a-r-I-k-x");
        assert_eq!(pipe_name(Path::new("C:\\a🦀🦀b")), "busycrab-C-a-b");
    }
}
