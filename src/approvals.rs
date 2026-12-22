//! Which commands each extension may run. Approval is tied to the exact source
//! text: edit the extension and it has to ask again.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::paths;

/// What the search mode we ship may run, as long as it is unmodified.
const BUNDLED: &[&str] = &["/usr/bin/mdfind", "/usr/bin/open"];

fn file() -> std::path::PathBuf {
    paths::state().join("approvals.json")
}

#[derive(Default, Serialize, Deserialize)]
struct Entry {
    source: String,
    programs: BTreeSet<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Approvals(BTreeMap<String, Entry>);

impl Approvals {
    /// What was approved, and what to tell the person if that was lost.
    pub fn load() -> (Self, Option<String>) {
        let file = file();
        let error = match std::fs::read(&file) {
            Ok(json) => match serde_json::from_slice(&json) {
                Ok(approvals) => return (approvals, None),
                Err(error) => error.to_string(),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Default::default(),
            Err(error) => error.to_string(),
        };
        // The next approval replaces the file, so keep what was in it.
        let aside = file.with_extension("unreadable");
        let kept = match std::fs::rename(&file, &aside) {
            Ok(()) => format!(" The old file is now {}.", aside.display()),
            Err(_) => String::new(),
        };
        let lost = format!("Could not read your saved approvals, so extensions will ask again ({error}).{kept}");
        (Self::default(), Some(lost))
    }

    pub fn allows(&self, extension: &str, source: &str, program: &str) -> bool {
        if source == paths::SEARCH && BUNDLED.contains(&program) {
            return true;
        }
        self.0.get(extension).is_some_and(|e| e.source == source && e.programs.contains(program))
    }

    pub fn allow(&mut self, extension: &str, source: &str, program: &str) {
        let entry = self.0.entry(extension.to_string()).or_default();
        if entry.source != source {
            *entry = Entry { source: source.to_string(), programs: BTreeSet::new() };
        }
        entry.programs.insert(program.to_string());
    }

    pub fn save(&self) -> std::io::Result<()> {
        paths::replace(&file(), &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_approvals_are_reported_and_kept() {
        let home = std::env::temp_dir().join(format!("genie-approvals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        paths::TEST_HOME.set(Some(home.clone()));
        std::fs::create_dir_all(paths::state()).unwrap();
        assert!(Approvals::load().1.is_none(), "a first launch is not a problem");

        let mut a = Approvals::default();
        a.allow("prs", "v1", "gh");
        a.save().unwrap();
        let (saved, problem) = Approvals::load();
        assert!(saved.allows("prs", "v1", "gh") && problem.is_none());

        std::fs::write(file(), "{ half").unwrap();
        let (lost, problem) = Approvals::load();
        assert!(!lost.allows("prs", "v1", "gh"), "nothing is allowed on a guess");
        assert!(problem.is_some());
        a.save().unwrap();
        assert_eq!(std::fs::read_to_string(file().with_extension("unreadable")).unwrap(), "{ half");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn editing_an_extension_revokes_its_approvals() {
        let mut a = Approvals::default();
        a.allow("prs", "v1", "gh");
        assert!(a.allows("prs", "v1", "gh"));
        assert!(!a.allows("prs", "v1", "rm"));
        assert!(!a.allows("prs", "v2", "gh"));
        assert!(!a.allows("other", "v1", "gh"));
        a.allow("prs", "v2", "git");
        assert!(!a.allows("prs", "v2", "gh"), "old grants do not carry over");

        assert!(a.allows("search", paths::SEARCH, "/usr/bin/mdfind"));
        assert!(!a.allows("search", paths::SEARCH, "rm"));
        assert!(!a.allows("search", &format!("{} ", paths::SEARCH), "/usr/bin/mdfind"));
    }
}
