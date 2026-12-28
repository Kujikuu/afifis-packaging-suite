#!/bin/bash
# Builds the Mac program and a disk image on a Mac. Needs Rust (rustup.rs) and Xcode's command line tools.
# Run it from anywhere: packaging/mac/build.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

rustup target add aarch64-apple-darwin x86_64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release -p tayya --target aarch64-apple-darwin
cargo build --release -p tayya --target x86_64-apple-darwin

out=dist/mac
name="Afifi's Packaging Suite"
app="$out/$name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# One program for Apple and Intel processors.
lipo -create -output "$app/Contents/MacOS/PackagingSuite" \
  target/aarch64-apple-darwin/release/tayya target/x86_64-apple-darwin/release/tayya
cp packaging/mac/Info.plist "$app/Contents/Info.plist"
cp packaging/mac/app.icns packaging/mac/project.icns packaging/licenses.txt "$app/Contents/Resources/"
# Without a paid Apple certificate the app is signed for this Mac only.
codesign --force --deep --sign "${SIGN_AS:--}" "$app"
hdiutil create -volname "$name" -srcfolder "$app" -ov -format UDZO "$out/Afifis-Packaging-Suite.dmg"
echo "Ready: $out/Afifis-Packaging-Suite.dmg"
