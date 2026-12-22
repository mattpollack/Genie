//! What differs between a terminal and Finder. An app that Finder, the Dock or
//! a login item starts gets a bare environment, in which neither `claude` nor
//! anything from Homebrew can be found, and nowhere to set variables.

use std::{
    process::{Command, Stdio},
    time::Duration,
};

use crate::{paths, system};

const USUAL: &str = "cmd+space";
/// For when Spotlight has the usual one.
const SPARE: &str = "alt+space";
/// Startup files can hang; nobody should wait for that to see the window.
const PATIENCE: Duration = Duration::from_secs(4);
/// Around the answer, since startup files may print things too.
const MARK: &str = "__genie__";

/// Take PATH from the person's login shell if nothing else provided it. Call
/// first thing, before there are other threads.
pub fn adopt_environment() {
    // launchd starts what is opened from Finder; a shell starts the rest.
    if std::os::unix::process::parent_id() != 1 {
        return;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let home = std::env::var("HOME").unwrap_or_default();
    let path = shell_path(&shell).or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
    // SAFETY: main calls this before anything that reads the environment runs
    // on another thread; the one `shell_path` starts only reads a pipe.
    unsafe {
        std::env::set_var("PATH", with_usual_places(&path, &home));
        if ["LC_ALL", "LC_CTYPE", "LANG"].iter().all(|name| std::env::var_os(name).is_none()) {
            // Terminal apps set this; without it programs garble accents.
            std::env::set_var("LC_CTYPE", "UTF-8");
        }
    }
}

fn shell_path(shell: &str) -> Option<String> {
    let mut child = Command::new(shell)
        .args(["-l", "-i", "-c", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut text, mut chunk) = (Vec::new(), [0; 4096]);
        // Not until the end: something left in the background may hold it open.
        while let Ok(n @ 1..) = std::io::Read::read(&mut stdout, &mut chunk) {
            text.extend(&chunk[..n]);
            if let Some(path) = marked(&String::from_utf8_lossy(&text)) {
                let _ = tx.send(path);
                return;
            }
        }
    });
    let path = rx.recv_timeout(PATIENCE).ok();
    let _ = child.kill();
    let _ = child.wait();
    path
}

fn marked(text: &str) -> Option<String> {
    let (_, rest) = text.split_once(MARK)?;
    let (path, _) = rest.split_once(MARK)?;
    (!path.is_empty()).then(|| path.to_string())
}

/// Where Claude Code and Homebrew install, in case the shell did not say.
fn with_usual_places(path: &str, home: &str) -> String {
    let mut dirs: Vec<String> = path.split(':').filter(|d| !d.is_empty()).map(String::from).collect();
    let usual = [format!("{home}/.local/bin"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()];
    for dir in usual.into_iter().chain(["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(String::from)) {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs.join(":")
}

/// The keys that show and hide genie, and what to say about them.
pub fn hotkey() -> (String, Option<String>) {
    let file = paths::hotkey();
    let chosen = std::env::var("GENIE_HOTKEY").ok().or_else(|| std::fs::read_to_string(&file).ok());
    choose(chosen, system::spotlight_has_cmd_space(), &file.display().to_string())
}

fn choose(chosen: Option<String>, taken: bool, file: &str) -> (String, Option<String>) {
    match chosen.map(|keys| keys.trim().to_string()).filter(|keys| !keys.is_empty()) {
        Some(keys) => (keys, None),
        None if !taken => (USUAL.into(), None),
        None => (
            SPARE.into(),
            Some(format!(
                "Press option-space to show and hide genie, since Spotlight has cmd-space. To choose \
                 other keys, write them in {file}, such as {SPARE}, and start genie again."
            )),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_says_where_programs_are() {
        assert_eq!(marked("Welcome!\n__genie__/a:/b__genie__bye").as_deref(), Some("/a:/b"));
        assert_eq!(marked("Welcome! __genie__/a:"), None, "not all there yet");
        assert_eq!(marked("__genie____genie__"), None);
        assert!(shell_path("/bin/sh").unwrap().contains("/usr/bin"));
        assert_eq!(shell_path("/nowhere/sh"), None);

        let path = with_usual_places("/mine:/usr/bin", "/Users/me");
        assert!(path.starts_with("/mine:/usr/bin:/Users/me/.local/bin:/opt/homebrew/bin"), "{path}");
        assert_eq!(path.matches("/usr/bin").count(), 1);
    }

    #[test]
    fn spotlight_keeps_its_keys_unless_told_otherwise() {
        assert_eq!(choose(None, false, "f"), ("cmd+space".into(), None));
        let (keys, notice) = choose(None, true, "f");
        assert_eq!(keys, "alt+space");
        assert!(notice.unwrap().contains("option-space"));
        assert_eq!(choose(Some("cmd+space\n".into()), true, "f"), ("cmd+space".into(), None));
        assert_eq!(choose(Some(" ".into()), true, "f").0, "alt+space", "an empty file says nothing");
    }
}
