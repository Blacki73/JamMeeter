# Packaging

All packages contain the native Rust GUI (`crates/gui2`, built as
`target/release/gui2`) installed as `linuxmeeter`, plus desktop entry, icons
and the license. The file list lives in one place, `stage.sh`, which
`make install-app`, every package format and the PKGBUILD use.

## Building

```sh
make release                 # release build + every format into dist/
make release PACKAGES=deb    # only selected formats (space-separated)
make deb                     # shortcut: .deb
make appimage                # shortcut: AppImage
```

Output:

| File | For |
|---|---|
| `dist/linuxmeeter_<ver>_amd64.deb` | Ubuntu 26.04 LTS and newer (`sudo apt install ./linuxmeeter_*.deb`) |
| `dist/LinuxMeeter-<ver>-x86_64.AppImage` | any x86_64 distribution with glibc ≥ 2.43 |
| `packaging/PKGBUILD` | Arch / Manjaro (AUR package `linuxmeeter-git`, builds from git) |

The version comes from `crates/gui2/Cargo.toml`; override with
`make release VERSION=0.2.0`.

**Reference platform: Ubuntu 26.04 LTS.** Release packages are built in the
`Containerfile` image (`FROM ubuntu:26.04`: PipeWire 1.6, WirePlumber 0.5, glibc
2.43). The build host's glibc is the floor for both packages, and
`dpkg-shlibdeps` writes that release's library package names (e.g.
`libpipewire-0.3-0t64`) into the .deb, so a .deb built elsewhere is not
installable on 26.04 and vice versa.

```sh
podman build -t linuxmeeter-dev -f Containerfile .
podman run --rm -v "$PWD":/workspace:Z linuxmeeter-dev make release
```

Requirements on any other build host: the Rust build dependencies (see
`Containerfile`), `dpkg-deb` + `dpkg-shlibdeps` (package `dpkg-dev`) for the
.deb, `file` and `curl` for the AppImage. `appimagetool` 1.9.1 and the type2
runtime are downloaded once into `~/.cache/linuxmeeter-packaging`
(`TOOLS_DIR`) and checked against pinned SHA-256 sums in `build-packages.sh`.

## What each package expects from the system

LinuxMeeter is a client of the user's audio session, so some parts are never
bundled:

- **PipeWire** (`libpipewire-0.3` must match the running daemon) and
  **WirePlumber** (moving applications between strips, default output).
- **LSP plugins (LV2)**: gate, compressor, EQ (16-band), limiter. Without them
  the mixer runs, but strips and buses have no DSP.
- Display stack and GPU drivers (X11/Wayland, xkbcommon, Vulkan or EGL;
  software rendering is the fallback).

The AppImage additionally carries lilv, serd, sord and sratom (rarely
preinstalled) and sets `LV2_PATH` to the usual plugin directories of all
major distributions unless the user set one (`appimage/AppRun`).

The .deb declares these as `Depends` (PipeWire, WirePlumber, lsp-plugins-lv2,
xkbcommon, plus the shared libraries `dpkg-shlibdeps` finds) and
`Recommends` (pipewire-pulse, pactl, GPU/X11/Wayland libraries).

## Adding a format

1. Write a `package_<name>` function in `build-packages.sh`. Start from
   `stage "$dir"` (installs the tree with prefix `/usr`) and write the result
   to `$DIST`.
2. Add `<name>` to `FORMATS` at the top of the script; `make release` then
   builds it, and `make release PACKAGES=<name>` builds it alone.
3. Optionally add a `make <name>` shortcut next to `deb` / `appimage`.

Candidates: `rpm` (Fedora/openSUSE, via `rpmbuild` with a generated spec;
Fedora's lilv is `lilv-libs`, the LSP plugins `lsp-plugins-lv2`), Flatpak
(needs PipeWire portal access and an LV2 extension for the plugins).
