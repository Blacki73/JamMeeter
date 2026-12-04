# Packaging

All packages contain the native Rust GUI (`crates/gui2`, built as
`target/release/gui2`) installed as `linuxmeeter`, plus desktop entry, icons
and the license. The binary embeds the Antonio font (SIL Open Font License,
`crates/gui2/assets/fonts/`); its license is installed as
`share/doc/linuxmeeter/fonts/Antonio-OFL.txt`. The file list lives in one place, `stage.sh`, which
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
- Display stack and GPU drivers (X11/Wayland, xkbcommon, Vulkan or EGL;
  software rendering is the fallback).

Gate, compressor, EQ and limiter are built in (`crates/lm-dsp`): the mixer
needs no LV2 plugins. The *user* plugins per strip (FX,
`docs/PlanEigenePlugins.md`) need the LV2 host **lilv**: the AppImage bundles
it (lilv, serd, sord, sratom, zix) and its `AppRun` sets `LV2_PATH` to the
usual system plugin directories plus `~/.lv2` when it is unset, because the
bundled lilv would otherwise search the build host's paths. The plugins
themselves are the user's: `lsp-plugins-lv2` is a suggestion, not a
dependency.

Network audio (VBAN, `Manual/Netzwerk.md`) adds no dependency: it loads
PipeWire's own `libpipewire-module-vban-send`/`-recv` from the system
(Debian/Ubuntu: `libpipewire-0.3-modules`, pulled in by `pipewire`), only while
the user switches it on. No package opens a firewall port; receiving needs UDP
6980 (or the configured port) let through by the user.

The .deb declares these as `Depends` (PipeWire, WirePlumber, xkbcommon, plus
the shared libraries `dpkg-shlibdeps` finds, liblilv among them),
`Recommends` (pipewire-pulse, pactl, GPU/X11/Wayland libraries) and
`Suggests: lsp-plugins-lv2`. The PKGBUILD depends on `lilv` and lists
`lsp-plugins-lv2` as optional.

## Adding a format

1. Write a `package_<name>` function in `build-packages.sh`. Start from
   `stage "$dir"` (installs the tree with prefix `/usr`) and write the result
   to `$DIST`.
2. Add `<name>` to `FORMATS` at the top of the script; `make release` then
   builds it, and `make release PACKAGES=<name>` builds it alone.
3. Optionally add a `make <name>` shortcut next to `deb` / `appimage`.

Candidates: `rpm` (Fedora/openSUSE, via `rpmbuild` with a generated spec;
Fedora/openSUSE), Flatpak (needs PipeWire portal access).
