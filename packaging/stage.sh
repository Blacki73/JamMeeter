#!/bin/sh
# Lay out the installed files of linuxmeeter under ROOT/PREFIX:
#   bin/linuxmeeter, share/applications/linuxmeeter.desktop,
#   share/icons/hicolor/{32x32,128x128,512x512}/apps/linuxmeeter.png,
#   share/doc/linuxmeeter/copyright,
#   share/doc/linuxmeeter/fonts/Antonio-OFL.txt (license of the built-in font)
#
# The single source of the file list: `make install-app`, the .deb, the
# AppImage and packaging/PKGBUILD all call this.
#
# usage: stage.sh ROOT PREFIX BINARY
#   ROOT    staging root ("" or "/" for a real install, $pkgdir in a PKGBUILD)
#   PREFIX  e.g. /usr or $HOME/.local
#   BINARY  the built GUI, normally target/release/gui2
set -eu

if [ $# -ne 3 ]; then
    echo "usage: $0 ROOT PREFIX BINARY" >&2
    exit 2
fi
root=${1%/}
prefix=$2
bin=$3
here=$(cd "$(dirname "$0")" && pwd)
top=$(dirname "$here")
icons="$top/packaging/icons"
dest="$root$prefix"

[ -x "$bin" ] || { echo "stage.sh: $bin not built (make build)" >&2; exit 1; }

install -Dm755 "$bin" "$dest/bin/linuxmeeter"
install -Dm644 "$here/linuxmeeter.desktop" "$dest/share/applications/linuxmeeter.desktop"
install -Dm644 "$icons/icon.png" "$dest/share/icons/hicolor/512x512/apps/linuxmeeter.png"
install -Dm644 "$icons/128x128.png" "$dest/share/icons/hicolor/128x128/apps/linuxmeeter.png"
install -Dm644 "$icons/32x32.png" "$dest/share/icons/hicolor/32x32/apps/linuxmeeter.png"
install -Dm644 "$top/LICENSE" "$dest/share/doc/linuxmeeter/copyright"
# The binary embeds the Antonio font (crates/gui2/assets/fonts); the SIL OFL
# requires its license to travel with it.
install -Dm644 "$top/crates/gui2/assets/fonts/Antonio-OFL.txt" "$dest/share/doc/linuxmeeter/fonts/Antonio-OFL.txt"
