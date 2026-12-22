#!/bin/sh
# Install the newest Genie, or update to it:
#   curl -fsSL https://raw.githubusercontent.com/mattpollack/Genie/main/scripts/install.sh | sh
# It takes the app built on GitHub if there is one for this Mac, and builds it here otherwise.
# GENIE_DEST: the folder to put it in. GENIE_OPEN=0: do not open it afterwards.
set -eu

repo=https://github.com/mattpollack/Genie
zip=${GENIE_ZIP:-$repo/releases/download/latest/Genie.zip}

fail() {
  echo "genie: $*" >&2
  exit 1
}

build() {
  # Rust's installer changes PATH only for terminals opened later.
  PATH="$PATH:$HOME/.cargo/bin"
  xcode-select -p >/dev/null 2>&1 || fail "building needs Apple's tools. Run: xcode-select --install"
  command -v cargo >/dev/null || fail "there is no ready-made app for this Mac, and building one needs Rust.
Install it from https://rustup.rs, then run this again."
  echo "Building Genie from source. The first time takes several minutes."
  git clone --quiet --depth 1 "$repo" "$work/source"
  (unset CARGO_TARGET_DIR && cd "$work/source" && scripts/bundle.sh)
  mv "$work/source/target/Genie.app" "$work/Genie.app"
}

# All in a function, so that a download cut short runs nothing.
main() {
  [ "$(uname -s)" = Darwin ] || fail "it only runs on macOS"
  dest=${GENIE_DEST:-/Applications}
  if [ -z "${GENIE_DEST:-}" ] && [ ! -w "$dest" ]; then dest=$HOME/Applications; fi
  mkdir -p "$dest"
  # Quitting it for you would end what runs in its terminals.
  if pgrep -f "^$dest/Genie.app/Contents/MacOS/genie\$" >/dev/null; then
    fail "Genie is running. Quit it with cmd-q, then run this again."
  fi

  work=$(mktemp -d)
  trap 'rm -rf "$work" "$dest/.Genie-new.app"' EXIT
  if [ "$(uname -m)" = arm64 ] && curl -fsL -o "$work/Genie.zip" "$zip"; then
    ditto -x -k "$work/Genie.zip" "$work"
  else
    build
  fi
  codesign --verify --strict "$work/Genie.app" || fail "the app is damaged; nothing was changed"

  # Copy first and swap last, so that a full disk leaves the old one alone.
  rm -rf "$dest/.Genie-new.app"
  ditto "$work/Genie.app" "$dest/.Genie-new.app"
  rm -rf "$dest/Genie.app"
  mv "$dest/.Genie-new.app" "$dest/Genie.app"
  echo "Installed $dest/Genie.app"
  if [ "${GENIE_OPEN:-1}" != 0 ]; then open "$dest/Genie.app"; fi
}

main
