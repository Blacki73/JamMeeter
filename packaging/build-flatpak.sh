#!/bin/sh
# Build the Flatpak bundle dist/JAMMeeter-<version>-x86_64.flatpak
# (manifest: packaging/flatpak/io.github.Blacki73.JamMeeter.yml).
#
# Needs flatpak and flatpak-builder. The SDK, its Rust and LLVM extensions and
# the runtime are installed from Flathub into the user's installation on the
# first run (about 3 GB). Work files go to target/flatpak (FLATPAK_WORK).
#
# Environment:
#   VERSION        version in the file name (default: crates/gui2/Cargo.toml)
#   FLATPAK_WORK   build, state and repo folder (default: target/flatpak)
set -eu

here=$(cd "$(dirname "$0")" && pwd)
top=$(dirname "$here")
id=io.github.Blacki73.JamMeeter
manifest="$here/flatpak/$id.yml"
flathub=https://dl.flathub.org/repo/flathub.flatpakrepo
version=${VERSION:-$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$top/crates/gui2/Cargo.toml" | head -n1)}
work=${FLATPAK_WORK:-$top/target/flatpak}
out="$top/dist/JAMMeeter-$version-x86_64.flatpak"

for tool in flatpak flatpak-builder; do
    command -v "$tool" >/dev/null || { echo "build-flatpak.sh: $tool missing (apt install flatpak flatpak-builder)" >&2; exit 1; }
done

flatpak remote-add --user --if-not-exists flathub "$flathub"
# Sources first, up to three tries: a short outage of one download server
# (lv2plug.in timed out on GitHub's runner) must not fail the release.
for try in 1 2 3; do
    flatpak-builder --user --install-deps-from=flathub --download-only --disable-rofiles-fuse \
        --state-dir="$work/state" "$work/build" "$manifest" && break
    [ "$try" = 3 ] && { echo "build-flatpak.sh: sources could not be downloaded" >&2; exit 1; }
    echo "build-flatpak.sh: download failed (try $try), retrying in 60 s" >&2
    sleep 60
done
# --disable-rofiles-fuse: also works where FUSE is missing (containers, CI).
flatpak-builder --user --install-deps-from=flathub --force-clean --disable-rofiles-fuse \
    --state-dir="$work/state" --repo="$work/repo" "$work/build" "$manifest"
mkdir -p "$top/dist"
# --runtime-repo: `flatpak install` of the bundle fetches the runtime from Flathub.
flatpak build-bundle --runtime-repo="$flathub" "$work/repo" "$out" "$id"
echo "==> flatpak  -> ${out#"$top"/}"
