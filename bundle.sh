#!/bin/sh
# Signing with a fixed certificate keeps the Accessibility permission across rebuilds.
set -e
cd "$(dirname "$0")"
name="${SIGN_IDENTITY:-Phone Trackpad Signing}"
identity=$(security find-identity -p codesigning | awk -v name="\"$name\"" 'index($0, name) { print $2; exit }')
[ -n "$identity" ] || echo "Certificate '$name' not found, signing ad hoc" >&2
# Homebrew keeps rustup off the PATH.
command -v cargo >/dev/null || PATH="/opt/homebrew/opt/rustup/bin:$PATH"
cargo build --release
app="dist/Phone Trackpad.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp macos/Info.plist "$app/Contents/"
cp target/release/phone-trackpad "$app/Contents/MacOS/"
# The hardened runtime keeps other programs from loading code into the app and using its permission.
codesign --force --options runtime --sign "${identity:--}" "$app"
echo "$app"
