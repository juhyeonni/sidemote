#!/bin/sh
# Builds dist/Sidemote.app. With --release it runs on every Mac and becomes a zip to hand out.
# Signing with a fixed certificate keeps the Accessibility permission across rebuilds.
set -e
cd "$(dirname "$0")"
name="${SIGN_IDENTITY:-Sidemote Signing}"
identity=$(security find-identity -p codesigning | awk -v name="\"$name\"" 'index($0, name) { print $2; exit }')
[ -n "$identity" ] || echo "Certificate '$name' not found, signing ad hoc" >&2
# Homebrew keeps rustup off the PATH.
command -v cargo >/dev/null || PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if [ "$1" = --release ]; then
  # Keeps the paths of this computer out of the binary.
  # macOS 27 cannot load the build-time libraries once they are stripped.
  export CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none
  export CARGO_TARGET_DIR=target/universal RUSTFLAGS="--remap-path-prefix=$HOME=~"
  arm=aarch64-apple-darwin intel=x86_64-apple-darwin
  cargo build --release --locked --target $arm --target $intel
  binary="$CARGO_TARGET_DIR/sidemote"
  lipo -create "$CARGO_TARGET_DIR/$arm/release/sidemote" "$CARGO_TARGET_DIR/$intel/release/sidemote" -output "$binary"
else
  cargo build --release
  binary=target/release/sidemote
fi
app="dist/Sidemote.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp macos/Info.plist "$app/Contents/"
cp "$binary" "$app/Contents/MacOS/"
if [ "$1" = --release ]; then
  mkdir "$app/Contents/Resources"
  python3 licenses.py > "$app/Contents/Resources/Licenses.txt"
fi
# The hardened runtime keeps other programs from loading code into the app and using its permission.
codesign --force --options runtime --sign "${identity:--}" "$app"
if [ "$1" = --release ]; then
  ditto -c -k --keepParent "$app" dist/Sidemote.zip
  (cd dist && shasum -a 256 Sidemote.zip > Sidemote.zip.sha256)
fi
echo "$app"
