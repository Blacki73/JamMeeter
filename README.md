<img src="Assets/TitlebarLogoText.svg" alt="JAM|Meeter" height="64">

# Just Another (vibecoded) Mixer | Meeter

**English** | [Deutsch](README.de.md)

A VoiceMeeter-style virtual audio mixer for Linux, written entirely in Rust, running directly on **PipeWire**.

Microphones, line inputs and any application run through channels with gate, compressor and EQ and
end up on outputs: on real hardware (speakers, headphones) or as **virtual microphones** that
Discord, OBS, a browser or any recording program can select.

![JAMMeeter](docs/screenshot.png)

![Comactview](docs/screenshot-compact-view2.png)

> **Vibecoded – developed with AI:**
>
> - JAMMeeter is largely written in dialogue with an AI (Claude Code by Anthropic). The original
>   LinuxMeeter was already written with AI assistance. Commits with AI involvement carry the line
>   `Co-Authored-By: Claude …`.
> - The code is checked by automated tests (including tests with real PipeWire audio) and by trying
>   it out, but it is **not reviewed line by line by experts**. Every change is logged with its
>   reason and tests in [`docs/projektumwandlung-protokoll.txt`](docs/projektumwandlung-protokoll.txt)
>   (in German).
> - Turn headphones and speakers down the first time you try it: a bug in the mixer can get loud.
>   As with all GPL software, there is no warranty.
> - The project is young: please report bugs as an issue, ideally with a diagnostic log (see
>   [Reporting bugs](#reporting-bugs)).

## Features

### Short overview

- Extendable input channels: hardware inputs and virtual channels.
- Multichannel support up to surround 7.2, with upmix and downmix.
- Built-in effects per channel: gate, compressor, 15-band EQ.
- Plugins per channel, with built-in plugin hosts (switchable):
  - LV2
  - CLAP, including the bundled JAM Voice Changer plugin.
- Send/return to external plugin hosts (e.g. Carla).
- FX presets: store plugin chains and load them into any channel.
- Effect switcher window: switch the FX presets of every channel with one click.
- Extendable buses.
- Network audio (VBAN).
- MIDI control with MIDI learn.
- Quick takeover of the default output.
- Multilingual: English, German, French, Spanish, Italian and Danish.
- Mixer profiles: save different setups.
- Themes.

### Details

- **Input channels**
  - _Hardware_: real capture devices (microphone, line in, audio interface, including "Pro Audio"
    profiles).
  - _Virtual_: appear in the system as output devices that applications play into. Out of the box
    there are System, Music and Chat. Applications and individual streams (e.g. one browser tab) can
    be assigned to a channel by dragging; JAMMeeter remembers the assignment.
- **Built-in effects per channel, no plugins needed:** gate (with range and hold), compressor with a
  curve editor, 15-band EQ with a live spectrum, a color pad for the voice tone, and presets.

  ![EQ](docs/screenshot-eq.png)

  ![Dynamics](docs/screenshot-dyn.png)

- **Your own LV2 and CLAP plugins per channel (FX)**, see [Plugins](Manual/Plugins.md):
  - Installed LV2 effects (e.g. LSP, Calf) and CLAP effects can be inserted before the fader,
    reordered and bypassed individually; both formats work the same way, CLAP is switched on
    under ⚙ → Plugins.
  - Gate, compressor and EQ stand in the same chain and can be moved between the plugins.
  - FX presets save a channel's plugin chain with all settings and load it into any channel of
    any profile.
    The **effect switcher** (own window, from the tray menu) shows every channel side by side and
    switches their presets with one click.
    <img src="docs/screenshot-effect-switcher.png" width="520">
  - A plugin's own window can be opened; its latency is compensated.
  - After a crash, JAMMeeter starts with plugins switched off.
  - **JAM Voice Changer** (included, CLAP): changes the voice on the microphone channel, chosen
    from a list of 24: from Mouse, Chipmunk and Dark Lord over Big Robot, Speech Computer and
    Alien to Walkie-Talkie, Police Radio, Megaphone and Vintage Broadcast. Saved with the profile and in FX presets, see
    [Plugins](Manual/Plugins.md#jam-voice-changer).
  - **External plugin hosts:** an external insert sends the channel to another program (e.g.
    Carla, for VST2/VST3, LADSPA or Windows plugins) and plays its return; MEASURE times the round
    trip. Other programs can also be the target of an A bus and the source of a hardware channel
    (aux send/return).
    ![Plugins](docs/screenshot-plugins.png)

![Plugins2](docs/screenshot-cardinal.png)

- **Buses:**
  - A1, A2 … go to hardware outputs, B1, B2 … are virtual microphones.
  - Four buses out of the box, up to eight; every bus has a limiter.
  - Per channel, A1 … B2 switch the routing; plus mute, solo and a level meter with peak hold and
    clip indicator.
- **Multichannel:** channels and buses from mono to 7.1, following the device automatically or set
  to a fixed format, with downmix and upmix (stereo → surround).
- **Network audio (VBAN):** send buses to other computers (including Voicemeeter on Windows) and
  receive streams as input channels.

  ![VBAN](docs/screenshot-vban.png)
  ![VBAN Settings](docs/screenshot-vban2.png)

- **MIDI control:** link faders, knobs, buttons and pads of any MIDI controller in learn mode:
  click a control, move one on the device. Links belong to the profile; soft takeover keeps faders
  from jumping.
  ![MIDI learn mode](docs/screenshot-midi-learn.png)

![MIDI settings](docs/screenshot-midi-settings.png)

- **Take over the default output:** one click (DEFAULT OUT) makes the System channel the default
  output, so all desktop sound runs through the mixer.
- **Six languages:** English, German, French, Spanish, Italian and Danish; the interface follows the system language (English when there
  is no translation for it) and can be switched by hand under ⚙ → User interface.
- **Tray icon:** optionally an icon in the system tray (KDE, Cinnamon, GNOME with the AppIndicator
  extension); closing the window can hide it there while the audio keeps running.

  **Note on "Hide from the taskbar" in a Wayland session:** hiding the window from the taskbar is
  only possible under X11, so with this option JAMMeeter starts through **XWayland**. That has two
  effects: resizing the window is noticeably less smooth than natively under Wayland, but the
  window reliably opens at its last position again. Without the option JAMMeeter runs natively
  under Wayland (smoother); the position is then restored by the desktop only if it supports
  Wayland window sessions (`xdg-session-management`: KDE Plasma from 6.7, on 6.4–6.6 only with
  `KWIN_WAYLAND_SUPPORT_XX_SESSION_MANAGER=1`; GNOME depending on the Mutter version), otherwise
  the desktop places the window itself. See [Title bar](Manual/TitleBar.md#window-position).

- **Profiles:** everything is stored as TOML under `~/.config/jammeeter/` and restored at start.
  Profiles can be created, copied and switched at runtime.

  ![Profiles](docs/screenshot-profiles.png)

- **Themes:** seven built-in themes (including Light and High Contrast) and your own themes as TOML
  files, with colors and shapes down to faders, knobs, level meters and channel width. Examples are
  in [`Manual/themes/`](Manual/themes):
  ![Themes](docs/screenshot-themes.png)

  | Voicemeeter Style (user theme)                              | Starship Console (built in)                             |
  | ----------------------------------------------------------- | ------------------------------------------------------- |
  | ![Voicemeeter Style](docs/screenshot-theme-voicemeeter.png) | ![Starship Console](docs/screenshot-theme-starship.png) |

- **Clean:** all effects run in a single PipeWire node. No virtual device is left behind after
  quitting.

## Requirements

- Linux with **PipeWire ≥ 1.0** and **WirePlumber**. `pipewire-pulse` is recommended so that
  PulseAudio applications can play into the channels too.
- **liblilv** (host for your own LV2 plugins).
- Optional: `lsp-plugins-lv2` or other LV2 effects, or CLAP effects, for the FX button.
- The reference platform is **Ubuntu 26.04 LTS** (PipeWire 1.6, WirePlumber 0.5).

## Installation

Ready-made packages are on the [releases page](https://github.com/Blacki73/JamMeeter/releases)
(built on Ubuntu 24.04). You can also build them from source (`make release`, see
[BUILD.md](BUILD.md), in German):

| Package                                    | For                                                                           |
| ------------------------------------------ | ----------------------------------------------------------------------------- |
| `jammeeter_<version>_amd64.deb`            | Ubuntu 24.04 LTS and newer: `sudo apt install ./jammeeter_*.deb`              |
| `JAMMeeter-<version>-x86_64.AppImage`      | x86_64 distributions with glibc ≥ 2.39                                        |
| `JAMMeeter-<version>-x86_64.flatpak`       | any distribution with Flatpak: `flatpak install --user ./JAMMeeter-*.flatpak` |
| [`packaging/PKGBUILD`](packaging/PKGBUILD) | Arch / Manjaro: `makepkg -si` in the `packaging/` folder                      |

Without a package, straight from source:

```sh
git clone https://github.com/Blacki73/JamMeeter.git
cd JamMeeter
make install-app          # builds and installs into ~/.local (no root needed)
jammeeter
```

The build packages you need (Rust, Clang, PipeWire, lilv and Wayland headers) are listed in
[BUILD.md](BUILD.md). The [`Containerfile`](Containerfile) provides a ready-made Ubuntu 26.04
environment.

**Flatpak:** system plugins are not visible in the sandbox; install them as Flathub extensions,
e.g. `flatpak install flathub org.freedesktop.LinuxAudio.Plugins.LSP//26.08`. Profiles live in
`~/.var/app/io.github.Blacki73.JamMeeter/config/jammeeter`, separate from a native installation.
More in [packaging/README.md](packaging/README.md#flatpak).

**Moving from LinuxMeeter:** on first start, JAMMeeter takes over `~/.config/linuxmeeter`
(profiles, themes, window settings) and an enabled autostart entry.

## Usage

The manual is in [`Manual/`](Manual/README.md):

- [Title bar](Manual/TitleBar.md): profiles, window size, settings, tray icon.
- [Channels](Manual/Channels.md): channels, buses, routing, EQ, dynamics, surround.
- [Plugins and the effect chain](Manual/Plugins.md): FX window, LV2/CLAP plugins, chain order, FX
  presets, external hosts (send/return).
- [Network](Manual/Network.md): sending and receiving VBAN.
- [MIDI control](Manual/Midi.md): MIDI controllers and learn mode.
- [Themes](Manual/Themes.md): choosing themes and writing your own.
- [Level meters](Manual/Meters.md): what the level meter shows.

The German manual is in [`Manual/de/`](Manual/de/README.md).

## Development

Everything goes through the `Makefile` (`make` without a target lists all targets):

```sh
make app          # GUI as a debug build against the running PipeWire graph
make test         # unit tests, no audio system needed
make test-audio   # integration tests against a private throwaway PipeWire daemon
make build        # release binary into target/release/gui2
make release      # .deb and AppImage into dist/
```

Structure:

| Crate                | Purpose                                                     |
| -------------------- | ----------------------------------------------------------- |
| `crates/lm-protocol` | Shared types between engine and GUI                         |
| `crates/lm-engine`   | All PipeWire code; also runs without the GUI (`make graph`) |
| `crates/lm-dsp`      | Built-in effects: gate, compressor, EQ, limiter, up/downmix |
| `crates/lm-host`     | LV2 and CLAP host for your own plugins                      |
| `crates/gui2`        | The interface, built with [iced](https://iced.rs)           |

More details: [BUILD.md](BUILD.md) and [CLAUDE.md](CLAUDE.md) (architecture and conventions).

## Reporting bugs

Please open an issue at <https://github.com/Blacki73/JamMeeter/issues>. Helpful are:

- the output of `jammeeter --verbose`;
- a diagnostic log: `LM_DIAG=1 jammeeter` writes `jammeeter-diag-<time>.log` into the current
  directory (PipeWire and WirePlumber state).

## Origin and license

JAMMeeter is a modified continuation of [LinuxMeeter](https://github.com/dslapelis/linuxmeeter) by
Daniel Slapelis. Parts of the engine and the protocol still come from there. Since 2026 the project
has been rebuilt around a native Rust interface and built-in effects.

License: **GNU General Public License v3.0 or later** ([LICENSE](LICENSE)).

- The embedded Antonio font is licensed under the SIL Open Font License 1.1.
- The licenses of all embedded Rust packages are in
  [`crates/gui2/assets/licenses/THIRD-PARTY-LICENSES.txt`](crates/gui2/assets/licenses/THIRD-PARTY-LICENSES.txt)
  and in the program under ⚙ → Lizenzen (licenses).

"VoiceMeeter" is a trademark of VB-Audio Software. JAMMeeter is not affiliated with VB-Audio.
