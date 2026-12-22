#!/bin/sh
# Build target/Genie.app and target/Genie.zip, for this Mac's kind of processor.
# SIGN_IDENTITY="Developer ID Application: ..." signs it for other Macs. Without
# one it is signed for local use only, and macOS blocks it where it is downloaded.
set -eu
cd "$(dirname "$0")/.."

cargo build --release --locked
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=$target/Genie.app

rm -rf "$app" "$target/Genie.zip"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/genie" "$app/Contents/MacOS/genie"
cp assets/Genie.icns "$app/Contents/Resources/Genie.icns"
cp LICENSE "$app/Contents/Resources/LICENSE"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>io.github.mattpollack.genie</string>
  <key>CFBundleName</key><string>Genie</string>
  <key>CFBundleExecutable</key><string>genie</string>
  <key>CFBundleIconFile</key><string>Genie</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"

if [ -n "${SIGN_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "$target/Genie.zip"
echo "$app $version"
