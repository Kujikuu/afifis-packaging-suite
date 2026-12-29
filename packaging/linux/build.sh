#!/bin/bash
# Builds a .deb package. Run it from anywhere: packaging/linux/build.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -n "${SKIP_BUILD:-}" ] || cargo build --release -p tayya
root=$(mktemp -d)
here=packaging/linux
icons=$root/usr/share/icons/hicolor
install -Dm755 target/release/tayya "$root/usr/bin/packaging-suite"
install -Dm644 $here/packaging-suite.desktop "$root/usr/share/applications/packaging-suite.desktop"
install -Dm644 $here/packaging-suite.xml "$root/usr/share/mime/packages/packaging-suite.xml"
for s in 48 256; do
  install -Dm644 $here/app-$s.png "$icons/${s}x$s/apps/packaging-suite.png"
  install -Dm644 $here/project-$s.png "$icons/${s}x$s/mimetypes/application-x-packaging-suite.png"
done
install -Dm644 packaging/licenses.txt "$root/usr/share/doc/afifis-packaging-suite/copyright"
mkdir -p "$root/DEBIAN" dist/linux
cat > "$root/DEBIAN/control" <<EOF
Package: afifis-packaging-suite
Version: 0.8.0
Architecture: amd64
Maintainer: Afifi's Packaging Suite <packaging-suite@localhost>
Depends: libc6, libxkbcommon0, libxkbcommon-x11-0, libgl1, libx11-6, libxcursor1, libxi6
Conflicts: tayya
Replaces: tayya
Description: Boxes and displays, from drawing to die
EOF
dpkg-deb --root-owner-group --build "$root" dist/linux/afifis-packaging-suite_0.8.0_amd64.deb
