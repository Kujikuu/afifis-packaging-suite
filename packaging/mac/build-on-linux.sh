#!/bin/bash
# Builds the Mac program without a Mac. On a Mac use build.sh instead, it is simpler.
# Needs: ld64.lld-18 and llvm-lipo-18 (packages lld, llvm-18), rcodesign (cargo install apple-codesign),
# zip, and Python with ds_store, mac_alias, cairosvg, pillow and ziglang, which holds a free description of
# the system library of a Mac.
set -euo pipefail
cd "$(dirname "$0")/../.."
sdk=${MAC_SDK:-$HOME/macsdk}
target=${MAC_TARGET:-$HOME/target-mac}
python3 packaging/mac/link-stubs.py "$sdk"

export SDKROOT=$sdk MACOSX_DEPLOYMENT_TARGET=11.0
export CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=ld64.lld-18 CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER=ld64.lld-18
export RUSTFLAGS="-C linker-flavor=ld64.lld -C link-arg=-undefined -C link-arg=dynamic_lookup -C link-arg=-syslibroot -C link-arg=$sdk"
# The film encoder is written in C++.
here=$PWD/packaging/mac
export CXX_aarch64_apple_darwin=$here/zig-cxx-aarch64.sh CXX_x86_64_apple_darwin=$here/zig-cxx-x86_64.sh
export AR_aarch64_apple_darwin=$here/zig-ar.sh AR_x86_64_apple_darwin=$here/zig-ar.sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release -p tayya --target aarch64-apple-darwin --target-dir "$target"
cargo build --release -p tayya --target x86_64-apple-darwin --target-dir "$target"

name="Afifi's Packaging Suite"
app="dist/mac/$name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
llvm-lipo-18 -create -output "$app/Contents/MacOS/PackagingSuite" \
  "$target/aarch64-apple-darwin/release/tayya" "$target/x86_64-apple-darwin/release/tayya"
chmod 755 "$app/Contents/MacOS/PackagingSuite"
cp packaging/mac/Info.plist "$app/Contents/Info.plist"
cp packaging/mac/app.icns packaging/mac/project.icns packaging/licenses.txt "$app/Contents/Resources/"
rcodesign sign --binary-identifier com.afifistudio.packaging-suite "$app"
(cd dist/mac && rm -f Afifis-Packaging-Suite-mac.zip && zip -qry Afifis-Packaging-Suite-mac.zip "$name.app")
python3 packaging/mac/dmg.py "$app" dist/mac/Afifis-Packaging-Suite-mac.dmg
