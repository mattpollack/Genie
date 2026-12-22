//! Where things live. `GENIE_HOME` moves everything under one directory.

use std::path::{Path, PathBuf};

#[cfg(test)]
thread_local! {
    /// Each test runs on its own thread; this gives it its own home.
    pub static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn base(default: &str, sub: &str) -> PathBuf {
    #[cfg(test)]
    if let Some(home) = TEST_HOME.with_borrow(Clone::clone) {
        return home.join(sub);
    }
    match std::env::var_os("GENIE_HOME") {
        Some(root) => PathBuf::from(root).join(sub),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(default),
    }
}

/// The default text mode, seeded into the extensions directory.
pub const SEARCH: &str = include_str!("../extensions/search.lua");

/// The only directory Claude may write to.
pub fn extensions() -> PathBuf {
    base(".config/genie", "config").join("extensions")
}

/// The keys that show and hide genie, if the person chose any.
pub fn hotkey() -> PathBuf {
    base(".config/genie", "config").join("hotkey")
}

/// Session id, command approvals and the unpacked skill. Deliberately outside
/// Claude's working directory, so it cannot approve its own commands.
pub fn state() -> PathBuf {
    base(".local/state/genie", "state")
}

/// The elements Claude can draw with, in extensions and in its replies.
pub const DRAWING: &str = include_str!("../skill/DRAWING.md");

/// The whole skill, as Claude reads it.
pub fn skill() -> String {
    format!("{}\n{DRAWING}", include_str!("../skill/SKILL.md"))
}

/// Write a file in one step, so quitting midway cannot leave half of it.
pub fn replace(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    let partial = file.with_extension("partial");
    std::fs::write(&partial, contents)?;
    std::fs::rename(partial, file)
}

/// Install the search mode, or bring it up to date. A copy someone has edited
/// is theirs and stays: `search-shipped.lua` says what was last installed.
fn seed_search(shipped: &str) -> std::io::Result<()> {
    let (file, record) = (extensions().join("search.lua"), state().join("search-shipped.lua"));
    let installed = match std::fs::read(&file) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let current = installed.as_deref() == Some(shipped.as_bytes());
    if !current {
        let untouched = installed.is_none() || std::fs::read(&record).ok() == installed;
        if !untouched {
            return Ok(());
        }
        replace(&file, shipped.as_bytes())?;
    }
    replace(&record, shipped.as_bytes())
}

/// Create the directories, unpack the skill, and seed the search mode.
pub fn prepare() -> std::io::Result<()> {
    let extensions = extensions();
    std::fs::create_dir_all(&extensions)?;
    std::fs::create_dir_all(state())?;
    seed_search(SEARCH)?;
    let plugin = state().join("plugin");
    std::fs::create_dir_all(plugin.join(".claude-plugin"))?;
    std::fs::create_dir_all(plugin.join("skills/extensions"))?;
    std::fs::write(
        plugin.join(".claude-plugin/plugin.json"),
        r#"{"name":"genie","version":"0.1.0","description":"Build genie extensions"}"#,
    )?;
    std::fs::write(plugin.join("skills/extensions/SKILL.md"), skill())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_updated_unless_someone_edited_it() {
        let home = std::env::temp_dir().join(format!("genie-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        TEST_HOME.set(Some(home.clone()));
        std::fs::create_dir_all(extensions()).unwrap();
        std::fs::create_dir_all(state()).unwrap();
        let file = extensions().join("search.lua");
        let read = || std::fs::read_to_string(&file).unwrap();

        seed_search("v1").unwrap();
        assert_eq!(read(), "v1");
        seed_search("v2").unwrap();
        assert_eq!(read(), "v2", "an untouched copy follows the app");

        std::fs::write(&file, "mine").unwrap();
        seed_search("v2").unwrap();
        seed_search("v3").unwrap();
        assert_eq!(read(), "mine", "an edited one stays");

        std::fs::remove_file(&file).unwrap();
        seed_search("v3").unwrap();
        assert_eq!(read(), "v3", "deleting it brings the original back");

        // Installed before there was a record: it could have been edited.
        std::fs::remove_file(state().join("search-shipped.lua")).unwrap();
        seed_search("v4").unwrap();
        assert_eq!(read(), "v3");
        std::fs::remove_dir_all(home).unwrap();
    }
}
