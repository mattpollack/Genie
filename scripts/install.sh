#!/bin/sh
# Build the newest Genie on this Mac and install it, or update to it:
#   curl -fsSL https://raw.githubusercontent.com/mattpollack/Genie/main/scripts/install.sh | sh
# GENIE_DEST: the folder to put it in. GENIE_OPEN=0: do not open it afterwards.
# GENIE_CACHE: where the source and what was built stay, so that updates are quick.
set -eu

repo=https://github.com/mattpollack/Genie

fail() {
  echo "genie: $*" >&2
  exit 1
}

# All in a function, so that a download cut short runs nothing.
main() {
  [ "$(uname -s)" = Darwin ] || fail "it only runs on macOS"
  dest=${GENIE_DEST:-/Applications}
  if [ -z "${GENIE_DEST:-}" ] && [ ! -w "$dest" ]; then dest=$HOME/Applications; fi
  # Quitting it for you would end what runs in its terminals.
  if pgrep -f "^$dest/Genie.app/Contents/MacOS/genie\$" >/dev/null; then
    fail "Genie is running. Quit it with cmd-q, then run this again."
  fi
  # Rust's installer changes PATH only for terminals opened later.
  PATH="$PATH:$HOME/.cargo/bin"
  xcode-select -p >/dev/null 2>&1 || fail "building needs Apple's tools. Run: xcode-select --install"
  command -v cargo >/dev/null || fail "building needs Rust. Install it from https://rustup.rs, then run this again."

  source=${GENIE_CACHE:-$HOME/Library/Caches/genie-build}
  if [ -d "$source/.git" ]; then
    git -C "$source" fetch --quiet --depth 1 origin main
    git -C "$source" reset --quiet --hard FETCH_HEAD
  else
    echo "Building Genie. The first time takes several minutes; updates are quicker."
    git clone --quiet --depth 1 --branch main "$repo" "$source"
  fi
  (unset CARGO_TARGET_DIR && cd "$source" && scripts/bundle.sh)

  # Copy first and swap last, so that a full disk leaves the old one alone.
  mkdir -p "$dest"
  trap 'rm -rf "$dest/.Genie-new.app"' EXIT
  rm -rf "$dest/.Genie-new.app"
  ditto "$source/target/Genie.app" "$dest/.Genie-new.app"
  codesign --verify --strict "$dest/.Genie-new.app"
  rm -rf "$dest/Genie.app"
  mv "$dest/.Genie-new.app" "$dest/Genie.app"
  echo "Installed $dest/Genie.app"
  if [ "${GENIE_OPEN:-1}" != 0 ]; then open "$dest/Genie.app"; fi
}

main
