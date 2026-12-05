#!/bin/bash
# Build distributable packages of jammeeter from an already built release
# binary (`make build`). Output goes to dist/.
#
# usage: build-packages.sh FORMAT...      FORMAT: deb | appimage | all
#
# Adding a format later (rpm, flatpak, …): write a `package_<name>` function
# below and add <name> to FORMATS. Every format starts from the same staged
# tree (packaging/stage.sh), so the file list lives in one place.
#
# Environment:
#   BIN         binary to package             (default target/release/gui2)
#   VERSION     package version               (default: version in crates/gui2/Cargo.toml)
#   (see packaging/README.md)
#   DIST        output directory              (default dist)
#   MAINTAINER  .deb Maintainer field         (default: Blacki73, GitHub no-reply address)
#   TOOLS_DIR   cache for downloaded tools    (default ~/.cache/jammeeter-packaging)
set -euo pipefail

FORMATS=(deb appimage)

here=$(cd "$(dirname "$0")" && pwd)
top=$(dirname "$here")
cd "$top"

BIN=${BIN:-target/release/gui2}
DIST=${DIST:-dist}
MAINTAINER=${MAINTAINER:-Blacki73 <144556210+Blacki73@users.noreply.github.com>}
TOOLS_DIR=${TOOLS_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/jammeeter-packaging}
SUMMARY="VoiceMeeter-style virtual audio mixer for PipeWire"

# Pinned AppImage tooling (checked by SHA-256; bump both together).
APPIMAGETOOL_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
APPIMAGETOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

# Libraries the AppImage carries: lilv and its RDF stack, for the user LV2
# plugins (docs/PlanEigenePlugins.md; the built-in effects need none).
# Everything else (glibc, PipeWire, display stack, GPU) comes from the host.
APPIMAGE_LIBS=(liblilv-0.so.0 libserd-0.so.0 libsord-0.so.0 libsratom-0.so.0 libzix-0.so.0)

log() { printf '\033[1m==>\033[0m %s\n' "$*" >&2; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

version() {
    if [ -n "${VERSION:-}" ]; then echo "$VERSION"; return; fi
    # First `version = "…"` of the gui2 manifest (its [package] section).
    local v; v=$(sed -n 's/^version *= *"\(.*\)"/\1/p' crates/gui2/Cargo.toml | head -n1)
    [ -n "$v" ] || die "no version in crates/gui2/Cargo.toml; set VERSION"
    echo "$v"
}

arch_deb() { dpkg --print-architecture 2>/dev/null || echo amd64; }

# Stage the install tree under $1 with prefix /usr.
stage() {
    rm -rf "$1"
    "$here/stage.sh" "$1" /usr "$BIN"
}

# Download a pinned tool once into TOOLS_DIR and verify it.
fetch() { # url sha256 name
    local url=$1 sum=$2 out="$TOOLS_DIR/$3"
    mkdir -p "$TOOLS_DIR"
    if [ ! -f "$out" ] || ! echo "$sum  $out" | sha256sum -c --status; then
        log "downloading $3"
        curl -sSfL -o "$out.part" "$url" || die "download of $url failed"
        echo "$sum  $out.part" | sha256sum -c --status || die "checksum mismatch for $3 ($url)"
        mv "$out.part" "$out"
    fi
    chmod +x "$out"
    echo "$out"
}

# ---------------------------------------------------------------------------
# .deb for the build host's release (reference: Ubuntu 26.04 LTS)
# ---------------------------------------------------------------------------
package_deb() {
    command -v dpkg-deb >/dev/null || die "dpkg-deb not found (apt install dpkg-dev)"
    local ver arch work root
    ver=$(version)
    arch=$(arch_deb)
    work=$(mktemp -d)
    root="$work/root"
    stage "$root"

    # Shared-library dependencies of the binary, as dpkg computes them
    # (libc6, libpipewire-0.3-0, libgcc-s1 …).
    local shlibs=""
    if command -v dpkg-shlibdeps >/dev/null; then
        mkdir -p "$work/debian"
        printf 'Source: jammeeter\n\nPackage: jammeeter\nArchitecture: any\n' > "$work/debian/control"
        shlibs=$(cd "$work" && dpkg-shlibdeps -O "root/usr/bin/jammeeter" 2>/dev/null \
            | sed -n 's/^shlibs:Depends=//p')
    fi
    [ -n "$shlibs" ] || shlibs="libc6 (>= 2.35), libpipewire-0.3-0"

    # Runtime pieces the binary does not link but needs: the session
    # (PipeWire + WirePlumber) and the display stack winit/wgpu load at run
    # time. Gate, compressor, EQ and limiter are built in: no plugins. lilv
    # (user LV2 plugins) comes in through shlibs; LSP is only a suggestion,
    # a ready set of effects to insert.
    # GPU: wgpu tries Vulkan, then EGL/GL; without either iced renders in
    # software, so neither is a hard dependency.
    local depends="$shlibs, pipewire, wireplumber, libxkbcommon0"
    local suggests="lsp-plugins-lv2"
    local recommends="pipewire-pulse, pulseaudio-utils, libvulkan1 | libegl1, libwayland-client0, libwayland-egl1, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0"
    local size; size=$(du -sk "$root" | cut -f1)

    mkdir -p "$root/DEBIAN"
    cat > "$root/DEBIAN/control" <<EOF
Package: jammeeter
Version: $ver
Conflicts: linuxmeeter
Replaces: linuxmeeter
Architecture: $arch
Maintainer: $MAINTAINER
Installed-Size: $size
Depends: $depends
Recommends: $recommends
Suggests: $suggests
Section: sound
Priority: optional
Homepage: https://github.com/Blacki73/JamMeeter
Description: $SUMMARY
 Input strips (hardware capture or virtual sinks applications play into) run
 gate, compressor and EQ, feed a routing matrix and land on four buses:
 A1/A2 to hardware outputs, B1/B2 as virtual microphones. All effects are
 built in, no plugins needed; installed LV2 effects can be inserted per
 strip. Native Rust GUI.
 .
 Developed largely with AI assistance (Claude Code), as was LinuxMeeter, the
 project it derives from; tested automatically, not reviewed line by line.
EOF
    mkdir -p "$DIST"
    local out="$DIST/jammeeter_${ver}_${arch}.deb"
    dpkg-deb --root-owner-group -Zxz --build "$root" "$out" >/dev/null
    rm -rf "$work"
    log "deb      -> $out"
}

# ---------------------------------------------------------------------------
# AppImage (x86_64): any distribution with the build host's glibc or newer
# (Ubuntu 26.04: 2.43) and PipeWire.
# ---------------------------------------------------------------------------
package_appimage() {
    [ "$(uname -m)" = x86_64 ] || die "AppImage build is x86_64 only for now"
    command -v file >/dev/null || die "appimagetool needs the 'file' command (apt install file)"
    local ver tool runtime work appdir
    ver=$(version)
    tool=$(fetch "$APPIMAGETOOL_URL" "$APPIMAGETOOL_SHA256" appimagetool-1.9.1-x86_64.AppImage)
    runtime=$(fetch "$RUNTIME_URL" "$RUNTIME_SHA256" runtime-20251108-x86_64)
    work=$(mktemp -d)
    appdir="$work/JAMMeeter.AppDir"
    stage "$appdir" # → AppDir/usr/{bin,share}

    # Bundle the listed libraries from wherever the binary resolves them.
    mkdir -p "$appdir/usr/lib"
    local lib path
    for lib in "${APPIMAGE_LIBS[@]+"${APPIMAGE_LIBS[@]}"}"; do
        path=$(ldd "$appdir/usr/bin/jammeeter" | awk -v l="$lib" '$1 == l { print $3 }')
        if [ -z "$path" ]; then
            # Indirect dependency (e.g. serd via sord): search the linker cache.
            path=$(ldconfig -p | awk -v l="$lib" '$1 == l { print $NF; exit }')
        fi
        if [ -n "$path" ]; then
            cp -L "$path" "$appdir/usr/lib/$lib"
        elif [ "$lib" != libzix-0.so.0 ]; then # zix only exists in newer lilv
            die "$lib not found on the build host (install liblilv-dev)"
        fi
    done

    install -m755 "$here/appimage/AppRun" "$appdir/AppRun"
    cp "$appdir/usr/share/applications/jammeeter.desktop" "$appdir/jammeeter.desktop"
    cp "$appdir/usr/share/icons/hicolor/512x512/apps/jammeeter.png" "$appdir/jammeeter.png"
    ln -s jammeeter.png "$appdir/.DirIcon"

    mkdir -p "$DIST"
    local out="$DIST/JAMMeeter-${ver}-x86_64.AppImage"
    # Built next to the target, then renamed over it: an AppImage that is
    # still running from dist/ cannot be overwritten ("Text file busy"), but
    # it can be replaced; the running copy keeps its old file.
    local tmp="$DIST/.JAMMeeter-${ver}-x86_64.AppImage.new"
    rm -f "$tmp"
    # Extract-and-run: works without FUSE (containers, CI).
    APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 VERSION="$ver" \
        "$tool" --no-appstream --runtime-file "$runtime" "$appdir" "$tmp" >"$work/appimagetool.log" 2>&1 \
        || { rm -f "$tmp"; cat "$work/appimagetool.log" >&2; die "appimagetool failed"; }
    mv -f "$tmp" "$out"
    rm -rf "$work"
    log "appimage -> $out"
}

# ---------------------------------------------------------------------------

[ $# -gt 0 ] || die "usage: $0 FORMAT...   (${FORMATS[*]} | all)"
[ -x "$BIN" ] || die "$BIN not built (make build)"
requested=()
for f in "$@"; do
    if [ "$f" = all ]; then requested+=("${FORMATS[@]}"); else requested+=("$f"); fi
done
for f in "${requested[@]}"; do
    declare -F "package_$f" >/dev/null || die "unknown format '$f' (known: ${FORMATS[*]})"
    "package_$f"
done
