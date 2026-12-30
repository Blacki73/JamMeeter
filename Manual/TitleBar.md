<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Title bar

**English** | [Deutsch](de/Titelleiste.md)

From left to right: the logo (**JAM|Meeter**, in the theme's `logo` color), **profile**, **DEFAULT OUT**, on the right **MIDI**
(only while MIDI is on), **⇄ VBAN** (only while network audio is on), **↓** (view: normal, compact, ultra compact), **↔** (window width), **⚙** (settings, see
[below](#settings-)) and the window buttons.

## Profiles

A profile stores all mixer settings:

- the channels (hardware and virtual) with names, devices, faders, mute, outputs A1–B2, SYNC;
- EQ, gate, compressor, color pad and your own plugins (FX) with their values;
- the outputs with their devices, faders, limiters and delays;
- DEFAULT OUT and which application plays into which channel.

Changes are saved continuously into the active profile; there is no save button.

Clicking the profile name opens the list (a long name is cut off on the button):

| Action | How |
|---|---|
| Switch | Click a name. The mixer is rebuilt from that profile. |
| New profile | **+ New profile (default configuration)**, enter a name, Enter or OK. The new profile looks like the very first start (Mic, System, Music, Chat; A1/A2 on the detected outputs) and becomes active at once. |
| Copy | **COPY** next to a profile, enter a name. The copy becomes active. The active profile is copied as it is currently set. |
| Rename | **RENAME**, enter the new name. |
| Delete | **×**, then confirm with **Delete**. If the active profile is deleted, JAMMeeter switches to the first other one. The last profile cannot be deleted. |

- Esc or a click beside the list closes it.
- Names: 1–40 characters, no `/` or `\`, not starting with a dot, no duplicates. Otherwise a red
  message appears in the list.
- When switching, applications keep playing if their channel exists in the new profile with the
  same number and name. Otherwise they briefly land on another device and are then moved, as at
  start, into the channel the new profile has for them.
- Open EQ, DYN and FX windows close when switching.
- At the next start, the last active profile is back.

Profiles are stored in `~/.config/jammeeter/profiles/<name>.toml`.

## DEFAULT OUT

- **Lit (on):** The first virtual channel ("System" out of the box) becomes the **system's
  default output**. All applications without their own device choice then play into the mixer, so
  all desktop sound runs through JAMMeeter. Applications you assigned to a channel (see
  [Channels](Channels.md)) go to that channel, also those already playing.
- **Off:** The previous default output (e.g. the speakers) is restored. If JAMMeeter did not know
  one, the system picks a device itself. All applications playing into a virtual channel move back
  to it. Your channel assignments are kept in the profile but apply only while DEFAULT OUT is on;
  until then the system's own assignment applies.
- The setting belongs to the profile and is applied again at start.
- If the first virtual channel is removed, the next one takes over; without any virtual channel,
  the previous default output applies again.
- **Quitting** with DEFAULT OUT on hands everything back first, as switching it off would: the
  previous default output is restored and all applications move back to it. DEFAULT OUT itself
  stays on, so the next start takes the sound over again.

## MIDI learn mode (MIDI)

The button appears only while MIDI is switched on (⚙ → MIDI).

- **Click:** learn mode on or off. While it is on, the button is lit, every control that can be
  learned has a frame, and clicks no longer change values: a click picks the control to link, a
  right click removes its link. **Esc** also ends learn mode.
- **Mouse over it:** a short explanation. More in [MIDI control](Midi.md).

## Network audio (⇄ VBAN)

The badge appears only while network audio is switched on (⚙ → Network (VBAN)).

- **Color:** in the accent color of active switches (like DEFAULT OUT when on) as soon as at least
  one sender or receiver is running; gray when none is running.
- **Mouse over it:** a short list of all senders (bus → address:port, stream name, format), all
  receivers (port, buffer, whether format changes are caught) and the incoming streams with the
  channel using them. "(off)" = switched off, "(not running)" = on but not
  active (e.g. no address).
- **Click:** opens the settings on the Network (VBAN) page. More in [Network](Network.md).

## View (↓): normal, compact, ultra compact

Each click switches to the next view: normal → compact → ultra compact → normal.

- **↓ gray: normal** (default).
- **↓ lit: compact.** Everything below each fader and its dB readout is hidden:
  - in the input channels EQ/DYN/FX, GATE/COMP, the color pad and the application list,
  - in the buses the latency line, LIM/DELAY and M.

  Header (name, device), level meter, fader and the buttons beside it (A1–B2, M/S, SYNC) remain
  visible. The window gets lower by that part (270 pixels); the faders of the input channels keep
  their length.
- **⇊ lit: ultra compact.** Only the channel name, the level meter and the fader remain: the
  device/format line in the header, the buttons beside the fader (A1–B2, M/S, SYNC) and the dB
  readout are hidden too. The window gets another 58 pixels lower, however many buses there are.
  Channels and buses get narrower (84 and 94 pixels: just meter, scale and fader; a theme can set
  other widths, see [Themes](Themes.md#views-shapecompact-and-shapeultra)).
- Back to normal, the window gets taller again by the same amount.
- With ↔ on the width follows the channel widths of the view, otherwise it stays. A height you
  dragged yourself is kept relative. The window may be as
  low as 330 pixels in compact view and 272 in ultra compact view (normal: 600).
- Open windows (EQ, DYN, FX) stay open. They cannot be opened in the compact views because their
  buttons are hidden.
- Mouse over the button: the current view and what the next click does.

The setting applies to the app, not per profile, and is kept after a restart
(`~/.config/jammeeter/window.json`).

## Window width (↔)

- **↔ lit (on, default):** The window width adapts automatically whenever channels are added or
  removed, so that all controls are visible.
- **↔ gray (off):** The window keeps the width you dragged it to, also after a restart. If it is
  not wide enough for all channels, the mixer scrolls horizontally.
- **Dragging the width switches ↔ off:** If you drag the window's width wider or narrower while ↔
  is lit, ↔ switches off by itself and the dragged width stays (also after a restart). Maximizing
  and restoring do not count as dragging, nor does changing only the height.
- Switching it back on makes the window jump to the matching width at once.

The setting applies to the app, not per profile (`~/.config/jammeeter/window.json`).

## Window height

The window starts 670 pixels high (400 in compact view, 342 in ultra compact view). Dragged taller, only the faders get more
room; the height is kept until you quit.

## Window position

The window remembers where it was: after quitting and after hiding it in the tray it opens at the
same place again. If that place is no longer visible – a screen was unplugged or its resolution got
smaller – the window comes to a comparable place on a screen that is there (e.g. top right stays top
right) and lies completely on it. A window you left partly outside the screen on purpose stays that
way as long as the screens are the same.

This works on X11 and under XWayland. Stored in `window.json` (`position`).

In a native Wayland session programs may not place their windows themselves. There the desktop
restores position and size, if it supports Wayland window sessions (`xdg-session-management`):
KDE Plasma 6.7 and newer; Plasma 6.4–6.6 only with the preliminary version of the protocol, which
KWin offers only when the session sets `KWIN_WAYLAND_SUPPORT_XX_SESSION_MANAGER=1` (e.g. a file
`~/.config/plasma-workspace/env/xx-session.sh` with `export …=1`, then log in again); GNOME with a
Mutter that offers it. JAMMeeter only stores the session id the desktop gives it (`window.json`,
`wayland_session`). Desktops without it (older Plasma/GNOME …) place the window themselves as
before. Cinnamon normally runs on X11, where the position above applies. The very first
start after this change opens where the desktop wants; from then on the place is kept.

## Settings (⚙)

⚙ opens the settings: the pages on the left, the content on the right (scrollable if needed). Esc
or **X** closes them.

| Page | Contents |
|---|---|
| **Audio** | PipeWire's clock and buffer, see below |
| **User interface** | Language, scale, tray icon, window list, closing, see below |
| **Network (VBAN)** | Network audio, see [Network](Network.md) |
| **MIDI** | MIDI controllers, see [MIDI control](Midi.md) |
| **Plugins** | Which plugin formats (LV2, CLAP) are loaded, see below |
| **Themes** | Color scheme and shapes, see below and [Themes](Themes.md) |
| **About** | Version, project page, origin, license |
| **Licenses** | Licenses of all included parts |

### User interface

| Setting | Meaning |
|---|---|
| Language | **System language** (default; the list shows which one that is), **English**, **Deutsch**, **Français**, **Español**, **Italiano** or **Dansk**. The system language comes from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` or `LANG`; without a translation for it, JAMMeeter is shown in English. Takes effect at once, also in the tray menu; stored in `window.json`. Messages that are already shown keep their language. |
| Scale | Size of the whole window relative to the system setting: **100 %** (default) = as the system scales it, 75 % to 200 % smaller or larger. The line below shows the system's own scaling and the result (e.g. system 130 % × 125 % = 162 %). Takes effect at once; the window keeps its content and changes its size; stored in `window.json` (`ui_scale`). |
| Start JAMMeeter when logging in (autostart) | JAMMeeter starts by itself when you log in to the desktop. For this it creates `~/.config/autostart/jammeeter.desktop` with the path of the currently running program; for the AppImage, the path of the `.AppImage` file. Unticked, the file is deleted. On automatic start (option `--minimized` in the entry), the window stays in the system tray if the tray icon is switched on; otherwise it opens minimized. If the program in the entry no longer exists (e.g. the AppImage was moved), JAMMeeter corrects the entry the next time you start it by hand. With several copies (package and AppImage), untick and tick it once in the copy that should start. |
| Show tray icon | JAMMeeter icon in the panel's system tray. **Click** shows or hides the window, **right click** opens a menu with "Show window"/"Hide window", **Effect switcher** (see [Plugins → Effect switcher](Plugins.md#effect-switcher)) and **Quit**. |
| Icon | Look of the icon: **Colored** (the instrument icon in orange), **Monochrome light (for dark panels)** or **Monochrome dark (for light panels)**. The monochrome variants show the same icon in one light or dark color, like the other icons in the tray. Takes effect at once. |
| Hide from the window list (taskbar) | The open window does not appear in the taskbar or in Alt+Tab; you reach it through the tray icon. Only available with the tray icon. |
| Closing hides the window in the tray instead of quitting | X, Alt+F4 and "Close" from the taskbar only hide the window; sound and routing keep running. Quit through the tray icon's menu. Only available with the tray icon. |

- Below the checkboxes it says whether the icon is registered.
- **KDE Plasma and Cinnamon** show the icon out of the box.
- **GNOME** needs the extension "AppIndicator and KStatusNotifierItem Support"; on Ubuntu it is
  preinstalled and enabled. If it is missing, a red message appears there.
- As long as no icon is registered, JAMMeeter never hides the window: closing quits as usual, and
  autostart opens the window too. So JAMMeeter can never run unreachable in the background.
- **Wayland:** Wayland has no way to hide a window from the window list. With the option on,
  JAMMeeter therefore starts through XWayland; after switching it on, restart once (the page
  points this out). With fractional scaling (e.g. 125 %) the window may look slightly blurry under
  XWayland.
- These settings are stored per user (`~/.config/jammeeter/window.json`), not in the profile.

### Plugins

One switch per plugin format. Effects of every format that is on appear together in the FX
window of a channel ([Plugins](Plugins.md#fx-window)); in use there is no
difference between them.

| Format | Default | Where JAMMeeter looks |
|---|---|---|
| **LV2** | on | the usual LV2 folders (`LV2_PATH`, `~/.lv2`, `/usr/lib/lv2` …) |
| **CLAP** | off | `CLAP_PATH`, `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap` (with subfolders) |

- A format that is off is **not loaded** at all. Its plugins stay in the profiles, marked
  "(CLAP off)" or "(LV2 off)", and pass the sound through unchanged until it is switched on again.
  Switching a format off gives its memory back.
- The scan runs in a separate helper process (JAMMeeter starts itself once more for it). What the
  plugins take up while being scanned goes away with that process; only plugins that sit in a
  channel take memory in the mixer.
- Below a format that is on, it says how many plugins were found and how many of them fit into a
  channel. **RESCAN** reads the format's folders again, e.g. after installing a plugin.
- CLAP plugins tell what they can do only once they are loaded, so the first CLAP scan loads each
  of them once. JAMMeeter remembers the result (`~/.config/jammeeter/plugin-cache/`) and from then
  on loads only new or changed files. If a plugin crashes the scan, only the helper process ends;
  the plugin is skipped, the scan continues with the others, and it is listed here; **RESCAN** tries it again (as does a newer version of
  the file).
- The switches are stored per user (`~/.config/jammeeter/config.toml`), not in the profile.

### Audio

At the top it shows what PipeWire is currently running with:

- **Processing rate** (sample rate, e.g. 48 kHz), **Buffer size** (buffer in frames) and
  **Buffer duration** (the same buffer size in milliseconds). A smaller buffer means less delay,
  but more load and dropouts become more likely.
- How many real audio devices were detected.
- **AUDIO SERVICES:** whether the PipeWire and WirePlumber services are running (via
  `systemctl --user`; without systemd it says "unknown").
- **REFRESH** reads everything again.

Under **PIPEWIRE SESSION OVERRIDES** you can set the sample rate and buffer size for the **whole
audio session**, not just for JAMMeeter:

- **Sample rate:** "Follow PipeWire" (PipeWire decides) or one of the rates PipeWire allows.
- **Buffer size:** "Follow PipeWire" or 32 to 8192 frames.
- **APPLY** sets the values at once (PipeWire settings `clock.force-rate` and
  `clock.force-quantum`). They apply until PipeWire restarts or you reset them.
- **FOLLOW PIPEWIRE** removes both settings again.
- **Apply these overrides when JAMMeeter starts:** JAMMeeter sets the values again at every start
  (stored in `~/.config/jammeeter/audio-settings.json`).

This needs the tool `pw-metadata` (part of PipeWire). If it is missing, an error message appears
below the buttons.

## Themes (color schemes)

Under **⚙ → Themes**, each tile shows a color scheme in its own colors. A click switches at once,
without a restart:

- **Dark Amber** – the default, the familiar look.
- **Dark Blue** – dark, blue accent, turquoise controls.
- **Graphite Green** – neutral gray, green accent.
- **Light** – bright, for bright surroundings.
- **High Contrast** – black/white with strong borders, for poor visibility.
- **Starship Console** – starship console on a dark gray background with colored frame bars, pill
  buttons, level meters as a chain of blocks, tabs as color blocks and a condensed font.

Below, under **USER THEMES**, are your own themes from `~/.config/jammeeter/themes/`, with the
buttons **EXPORT**, **OPEN FOLDER** and **RELOAD** (see [Themes](Themes.md)). Besides colors, a
theme can also set shapes: faders, knobs, level meters, buttons, frames and the width of the
channels. If the width changes, the window adapts (unless ↔ is off).

The theme applies to the app, not per profile, and is kept after a restart
(`~/.config/jammeeter/window.json`, field `theme`).

## About and Licenses

**⚙ → About** shows the version, the project page (<https://github.com/Blacki73/JamMeeter>) and
the license of JAMMeeter (GNU GPL v3 or later), its origin in LinuxMeeter and the note on
AI-assisted development. **OPEN GPL** opens the license text.

**⚙ → Licenses** lists everything from others that JAMMeeter contains or uses:

- the bundled Antonio font (SIL Open Font License 1.1),
- the LV2 host lilv with serd, sord, sratom and zix (ISC; included in the AppImage),
- PipeWire, WirePlumber and the graphics libraries (from the system, not bundled),
- all embedded Rust packages with version and license.

**OPEN** and **OPEN ALL LICENSE TEXTS** put the text into
`~/.cache/jammeeter/` and open it in the default program for text files. After installation the
same texts are in `/usr/share/doc/jammeeter/` (`copyright`, `THIRD-PARTY-LICENSES.txt`,
`fonts/Antonio-OFL.txt`).
