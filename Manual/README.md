<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="64">

# JAMMeeter – Manual

**English** | [Deutsch](de/README.md)

User guide for the mixer. Each chapter covers one part of the interface.

JAMMeeter shows its interface in English, German, French, Spanish, Italian or Danish: it follows the system language, and English
applies when there is no translation for it. The language can also be chosen by hand (⚙ → **User
interface** → **Language**, see [Title bar](TitleBar.md)). This manual quotes the English labels.

Until December 2026, JAMMeeter was called LinuxMeeter. On first start it moves the previous
settings (profiles, themes, window settings) from `~/.config/linuxmeeter` to
`~/.config/jammeeter` and replaces an enabled autostart entry. The program is now called
`jammeeter`.

JAMMeeter is a modified continuation of [LinuxMeeter](https://github.com/dslapelis/linuxmeeter) by
Daniel Slapelis and, like the original, is licensed under the GNU GPL v3 (or later). Origin and
licenses are also shown under ⚙ → About and ⚙ → Lizenzen (licenses).

JAMMeeter is developed with AI assistance (Claude Code), as LinuxMeeter was. The code is checked by
automated tests and by trying it out, but it is not reviewed line by line by experts. So turn
headphones and speakers down the first time you try it, and please report bugs (see the project's
README).

Started from a terminal, `jammeeter` prints only a few status lines (profile, devices, audio clock,
plugins, network) plus warnings and errors. `jammeeter --verbose` shows everything,
`jammeeter --debug` even more; that helps with bug reports. `jammeeter --help` lists the options.

| Chapter | Contents |
|---|---|
| [Title bar](TitleBar.md) | Profiles (switch, new, copy, rename, delete), DEFAULT OUT, MIDI learn mode, VBAN badge, views (normal, compact, ultra compact), window width and height, settings (Audio, User interface with language, scale, autostart and tray icon, MIDI, Themes, About, Licenses) |
| [Channels](Channels.md) | Input channels and outputs: adding/removing channels and buses, assigning applications and single tabs to channels, fader, A1… B1…, M/S, EQ, DYN, GATE/COMP, color pad, EQ and DYN windows, LIM, channel format and surround, upmix |
| [Plugins and the effect chain](Plugins.md) | FX window: LV2 and CLAP plugins (internal host), order of the chain with GATE/COMP/EQ, plugin windows, load and crash protection, latency, plugin state, FX presets, effect switcher (own window from the tray menu), JAM Voice Changer (voice changer: mouse, dark lord, radio …), what is stored in profiles and presets, external hosts such as Carla (external insert, aux send/return) |
| [Network](Network.md) | Network audio (VBAN): sending buses to other computers, receiving streams and using them as channels, NET button, firewall, Voicemeeter |
| [MIDI control](Midi.md) | Linking faders, knobs and pads of a MIDI controller (learn mode), modes, soft takeover, the MIDI settings page, devices |
| [Themes](Themes.md) | Choosing color schemes, creating your own themes as files: colors, shapes (faders, knobs, level meters, channel width), examples, errors, all color roles |
| [Level meters](Meters.md) | What the meter next to each fader shows, how to read it, display styles |
