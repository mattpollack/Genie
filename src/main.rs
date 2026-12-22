mod app;
mod approvals;
mod claude;
mod control;
mod db;
mod figure;
mod host;
mod icons;
mod input;
mod launch;
mod layout;
mod markdown;
mod motion;
mod node;
mod panel;
mod paths;
mod system;
mod terminal;
mod theme;

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui::{App, Application, Bounds, WindowBounds, WindowKind, WindowOptions, prelude::*, px, size};

/// `genie check file.lua`: load and draw each file once, report any error.
fn check(files: &[String]) -> i32 {
    let mut failed = files.is_empty();
    if failed {
        eprintln!("usage: genie check <extension.lua>...");
    }
    for file in files {
        let name = std::path::Path::new(file).file_stem().unwrap_or_default().to_string_lossy();
        let result = std::fs::read_to_string(file)
            .map_err(|e| e.to_string())
            .and_then(|source| host::Extension::load(&name, &source, None))
            .and_then(|extension| match app::key_problems(&extension) {
                problems if problems.is_empty() => Ok(extension),
                problems => Err(problems.join("\n")),
            });
        match result {
            Ok(_) => println!("{file}: ok"),
            Err(error) => {
                failed = true;
                eprintln!("{file}: {error}");
            }
        }
    }
    failed as i32
}

fn register_hotkey(spec: &str) -> Result<GlobalHotKeyManager, String> {
    let hotkey: HotKey = spec.parse().map_err(|e| format!("The shortcut {spec:?} does not work: {e}"))?;
    let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
    manager
        .register(hotkey)
        .map_err(|e| format!("Could not claim {spec} ({e}). Write other keys in {}.", paths::hotkey().display()))?;
    Ok(manager)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ctl") => std::process::exit(control::call(&args[1..])),
        Some("check") => std::process::exit(check(&args[1..])),
        Some(_) => {
            eprintln!("usage: genie | genie check <extension.lua>...\n{}", control::USAGE);
            std::process::exit(2);
        }
        None => {}
    }
    launch::adopt_environment();
    if let Err(error) = paths::prepare() {
        eprintln!("genie: could not set up its directories: {error}");
        std::process::exit(1);
    }

    let app = Application::new();
    // Opened again from Finder or the Dock while it is running.
    app.on_reopen(|cx| cx.spawn(async |_| panel::show()).detach());
    app.run(|cx: &mut App| {
        input::bind_keys(cx);
        app::bind_keys(cx);
        cx.on_action(|_: &app::Quit, cx| cx.quit());

        let (keys, about) = launch::hotkey();
        let (manager, notice) = match register_hotkey(&keys) {
            Ok(manager) => (Some(manager), about),
            Err(error) => (None, Some(error)),
        };
        // Placed as if full height, so that growing keeps it on screen.
        let mut bounds = Bounds::centered(None, size(px(app::WIDTH), px(app::HEIGHT)), cx);
        bounds.size.height = px(96.);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    kind: WindowKind::PopUp,
                    is_resizable: false,
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| app::Genie::new(notice, window, cx)),
            )
            .expect("could not open the window");
        let _ = window.update(cx, |_, window, _| panel::attach(window));
        cx.spawn(async |_| panel::show()).detach();

        let (tx, presses) = smol::channel::unbounded();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let _ = tx.try_send(());
            }
        }));
        cx.spawn(async move |_| {
            let _manager = manager; // dropping it releases the hotkey
            while presses.recv().await.is_ok() {
                panel::toggle();
            }
        })
        .detach();
    });
}
