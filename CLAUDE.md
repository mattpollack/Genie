# Genie

A macOS launcher in Rust and gpui. Its interface is made of hot-reloaded Luau extensions, which a
long-running Claude Code process writes on request. `README.md` describes what it does and what is
trusted; read it before changing behaviour.

## Commands

If `cargo` is not on PATH, first run
`export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"`.

```bash
cargo test --locked                                # everything except the live tests
cargo test --locked name_of_test                   # one test
cargo build --release --locked
scripts/bundle.sh                                  # target/Genie.app
cargo run --locked -- check extensions/search.lua  # load and draw an extension, no window
```

- The first build compiles gpui and takes minutes.
- Do not share a target directory between worktrees: cargo can take another worktree's build for its
  own and pass without testing your changes. Check that a new test's name is in the output.
- `live` and `live_drawing` in `src/claude.rs` are ignored by default: they run a real Claude, which
  costs money, and `live_drawing` lets it run commands. Do not run them unasked.
- Running the app claims a global shortcut and uses `~/.config/genie` and `~/.local/state/genie`. To try
  something, set `GENIE_HOME` to an empty directory and `GENIE_HOTKEY` to another key.

## Where things are

The README's "How it fits together" lists the modules. Beyond that:

- `platform.rs`, `draw.rs`, `words.rs`, `shell.rs` and `terminals.rs` are submodules of `app.rs`
  (through `#[path]`), not of `main.rs`. They share its private items with `use super::*`.
- `app_tests.rs` holds the tests of the app as a whole, including `platform.rs`. `open(source, cx)`
  gives a window with one extension, a home directory of its own and no Claude process. Other
  modules have their tests at the end of the file.
- `extensions/search.lua`, `skill/*.md` and `src/prelude.luau` are compiled into the binary.

## Rules

- `skill/SKILL.md` and `skill/DRAWING.md` are how Claude learns the extension API at run time.
  Change them together with the API, and the README when what a person sees changes.
- Keep the trust boundaries in the README's "What is trusted":
  - Extensions reach the system only by queueing an `Effect` from a handler, never while loading or
    drawing; the app decides what happens.
  - Background code gets fewer effects than code run by a key or click.
  - Approvals are tied to the exact source text and live in the state directory, which Claude's
    editing tools are denied.
  - The input, footer, approval bar and cmd-enter belong to Rust. Extensions cannot take them over.
- An extension that fails must not take the app down, replace a version that works, or swallow
  what someone typed.
- Changed behaviour gets a test, named as a sentence about what holds, like the ones there.
- Comments explain why, in plain sentences; each module starts with a `//!` summary.
