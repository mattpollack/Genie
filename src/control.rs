//! How Claude reaches the running app: `genie ctl` sends one JSON line over a
//! socket only this user can open, and prints the reply.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    time::Duration,
};

use serde_json::{Value, json};
use smol::channel::{Receiver, Sender};

use crate::paths;

const PATIENCE: Duration = Duration::from_secs(120);

pub const USAGE: &str = "usage:
  genie ctl list                      tools and sources extensions offer
  genie ctl query <text>              search every source
  genie ctl run <ext>/<name> [arg]    call a tool; for an action, arg is an item as JSON
  genie ctl show <ext>                show an extension's view in the conversation";

pub struct Request {
    pub body: Value,
    pub reply: Sender<Value>,
}

fn socket() -> std::path::PathBuf {
    paths::state().join("genie.sock")
}

/// Listen on a thread of its own. Fails if another genie already is.
pub fn serve() -> Result<Receiver<Request>, String> {
    let path = socket();
    if UnixStream::connect(&path).is_ok() {
        return Err("genie is already running; this copy will not answer Claude's tools.".into());
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    let (tx, rx) = smol::channel::unbounded();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || answer(stream, &tx));
        }
    });
    Ok(rx)
}

fn answer(mut stream: UnixStream, tx: &Sender<Request>) -> Option<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut line = String::new();
    BufReader::new(stream.try_clone().ok()?).read_line(&mut line).ok()?;
    let (reply, response) = smol::channel::bounded(1);
    tx.send_blocking(Request { body: serde_json::from_str(&line).ok()?, reply }).ok()?;
    let timeout = async {
        smol::Timer::after(PATIENCE).await;
        Err(smol::channel::RecvError)
    };
    let response = smol::block_on(smol::future::or(response.recv(), timeout))
        .unwrap_or_else(|_| json!({ "error": "no reply; it may be waiting for approval" }));
    writeln!(stream, "{response}").ok()
}

fn send(body: &Value) -> Result<Value, String> {
    let mut stream = UnixStream::connect(socket()).map_err(|e| format!("genie is not running ({e})"))?;
    let mut line = String::new();
    writeln!(stream, "{body}")
        .and_then(|()| BufReader::new(stream).read_line(&mut line))
        .map_err(|e| format!("lost the connection to genie ({e})"))?;
    // Nothing at all means that it quit midway, which must not look like success.
    serde_json::from_str(&line).map_err(|_| "genie stopped before answering; it may not have finished".into())
}

/// The `genie ctl` side.
pub fn call(args: &[String]) -> i32 {
    let arg = |i: usize| args.get(i).cloned();
    let body = match (args.first().map(String::as_str), arg(1)) {
        (Some("list"), None) => json!({ "do": "list" }),
        (Some("query"), Some(_)) => json!({ "do": "query", "text": args[1..].join(" ") }),
        (Some("run"), Some(name)) => json!({ "do": "run", "name": name, "arg": arg(2) }),
        (Some("show"), Some(name)) => json!({ "do": "show", "name": name }),
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    match send(&body) {
        Ok(Value::Object(o)) if o.contains_key("error") => {
            eprintln!("{}", o["error"].as_str().unwrap_or("failed"));
            1
        }
        Ok(Value::String(text)) => {
            println!("{text}");
            0
        }
        Ok(value) => {
            println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home of its own, removed at the end.
    struct Home(std::path::PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let home = std::env::temp_dir().join(format!("genie-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            paths::TEST_HOME.set(Some(home.clone()));
            std::fs::create_dir_all(paths::state()).unwrap();
            Home(home)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn call(args: &[&str]) -> i32 {
        super::call(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn requests_arrive_and_answers_return() {
        let _home = Home::new("ctl-answers");
        let requests = serve().unwrap();
        let mode = std::fs::metadata(socket()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "only this user may connect");
        std::thread::spawn(move || {
            while let Ok(Request { body, reply }) = requests.recv_blocking() {
                let answer = if body["name"] == "bad/tool" { json!({ "error": "no" }) } else { body };
                let _ = reply.send_blocking(answer);
            }
        });
        let body = json!({ "do": "run", "name": "a/b", "arg": "two\nlines \u{2726}" });
        assert_eq!(send(&body).unwrap(), body);
        assert_eq!(call(&["list"]), 0);
        assert_eq!(call(&["query", "two", "words"]), 0);
        assert_eq!(call(&["run", "bad/tool"]), 1, "an error is a failure to the shell too");
    }

    #[test]
    fn what_makes_no_sense_is_not_sent() {
        let _home = Home::new("ctl-usage");
        for args in [&[][..], &["run"], &["query"], &["list", "extra"], &["delete", "x"]] {
            assert_eq!(call(args), 2, "{args:?}");
        }
    }

    #[test]
    fn a_bad_line_does_not_stop_the_next_one() {
        let _home = Home::new("ctl-bad");
        let requests = serve().unwrap();
        let mut stream = UnixStream::connect(socket()).unwrap();
        writeln!(stream, "not json").unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        assert_eq!(line, "", "it is hung up on");
        std::thread::spawn(move || requests.recv_blocking().unwrap().reply.send_blocking(json!("ok")));
        assert_eq!(send(&json!({ "do": "list" })).unwrap(), "ok");
    }

    #[test]
    fn quitting_midway_is_not_success() {
        let _home = Home::new("ctl-quit");
        assert!(send(&json!({ "do": "list" })).unwrap_err().contains("not running"));
        let listener = UnixListener::bind(socket()).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                let _ = BufReader::new(stream).read_line(&mut line);
            }
        });
        assert!(send(&json!({ "do": "list" })).is_err());
        assert_eq!(call(&["list"]), 1);
    }

    #[test]
    fn a_second_copy_leaves_the_first_one_listening() {
        let _home = Home::new("ctl-second");
        // What a crash leaves behind is no obstacle.
        drop(UnixListener::bind(socket()).unwrap());
        assert!(socket().exists());
        let requests = serve().unwrap();
        assert!(serve().unwrap_err().contains("already running"));
        std::thread::spawn(move || {
            while let Ok(request) = requests.recv_blocking() {
                let _ = request.reply.send_blocking(json!("first"));
            }
        });
        assert_eq!(send(&json!({ "do": "list" })).unwrap(), "first");
    }
}
