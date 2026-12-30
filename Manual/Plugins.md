<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Plugins and the effect chain

**English** | [Deutsch](de/Plugins.md)

Every input channel runs its sound through an **effect chain** before the fader. Three kinds of
effects can sit in it:

| Kind | What | Where it runs |
|---|---|---|
| **Built in** | **GATE**, **COMP** and **EQ** (see [Channels](Channels.md#dyn-window)) | inside JAMMeeter, always present |
| **Plugins (internal host)** | installed **LV2** and **CLAP** effects | loaded by JAMMeeter itself |
| **External insert (external host)** | any plugin host such as **Carla** (VST2/VST3, LADSPA, Windows plugins via yabridge …) | in another program; JAMMeeter sends the sound there and takes it back |

All three are shown and ordered in one list, the **FX window** of the channel. The fader, the
level meter and the routing (A1 … B2) always come after the whole chain.

## Opening the FX window

- **Right click on FX** in a channel opens the FX window.
- **Left click on FX** bypasses the channel's own plugins or switches them back on (the built-in
  effects keep running). **FX** is lit when the channel has plugins and they are not bypassed.

## Plugin formats (⚙ → Plugins)

JAMMeeter is the host for two plugin formats. Which of them are loaded is set under
**⚙ → Plugins**: **LV2** is on, **CLAP** is off until you switch it on there. Plugins of every
format that is on appear together in the FX window; in use there is no difference. The settings
page also shows how many plugins were found, lists plugins skipped because they crashed the scan,
and has **RESCAN** for newly installed plugins. Details: [Title bar → Plugins](TitleBar.md#plugins).

**Where JAMMeeter looks for CLAP plugins**, in this order (a plugin found in two places counts
where it is found first):

1. `plugins/` next to the program, for a portable copy: next to the `jammeeter` file, for the
   AppImage next to the `.AppImage` file;
2. the folders in the environment variable `CLAP_PATH` (several separated by `:`);
3. the plugins installed with JAMMeeter (`lib/clap` beside the program's `bin` folder);
4. the standard places `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap`.

Subfolders are searched too. After copying a plugin there, press **RESCAN**. LV2 plugins are
found in the usual LV2 folders (`~/.lv2`, `/usr/lib/lv2` …, or `LV2_PATH`).

JAMMeeter ships one plugin of its own, the [JAM Voice Changer](#jam-voice-changer) (CLAP). A large
selection of further effects comes, for example, with the package `lsp-plugins-lv2`.

## FX window

The FX window inserts installed **LV2 or CLAP effects** into the channel, e.g. reverb, delay, noise
suppression or another EQ. They run **before the fader**, by default after the EQ, so the
channel's level meter already shows their result.

- **On the left the chain:** everything in it runs from top to bottom.
  - **GATE**, **COMP** and **EQ** are the built-in effects (marked "built in"). They are always
    there and have no **×**. **ON/OFF** switches them like the knobs and buttons on the channel; a
    click on the name opens the DYN or EQ window. A new channel starts with GATE → COMP → EQ →
    plugins, as before.
  - **ON/OFF** switches a single plugin (smoothly crossfaded, without clicks).
  - **↑ ↓** change the order, for the built-in effects too: e.g. a noise suppression plugin
    before the gate, or the EQ before the compressor. The order is saved in the profile.
  - **Drag and drop:** grab a row by its handle **⠿** on the left and drag it up or down; a line
    shows where it will land. The effect moves only when you let go there; letting go outside the
    list or pressing Esc cancels.
  - **×** removes the plugin.
  - A click on the name shows its controls on the right.
  - The fader always comes after the whole chain.
  - The head of the window shows the latency of the chain, **PRESETS** (see
    [FX presets](#fx-presets)) and **ACTIVE/BYPASS**.
- **+ Plugin** opens the selection on the right.
  - The search field finds plugins by name, type (e.g. "Reverb", "Delay") or maker. Every word
    entered must occur, so "comp stereo" finds "LSP Compressor Stereo".
  - A click adds the plugin at the end of the chain.
  - With more than one format switched on, **ALL · LV2 · CLAP** next to the count shows only the
    plugins of one format, and every row names its format. The filter is kept until JAMMeeter is
    closed.
  - Offered are stereo effects (2 inputs, 2 outputs) and mono effects (1 input, 1 output) without
    sidechain. Instruments, plugins with sidechain inputs and those that turn mono into stereo
    (1 → 2) are missing from the list.
  - Mono plugins are marked "Mono". They run **twice** in each channel, once for left and once for
    right, with the same settings; the sides are not mixed. The own window of a mono plugin shows
    graphs and levels of the left channel.
  - Right after the program starts, reading in the plugins takes a few seconds. Until then it says
    "Loading the plugin list …". The first CLAP scan loads every CLAP plugin once and can take
    longer; after that JAMMeeter remembers the result and loads only new or changed files.
- **On the right the controls** of the selected plugin: sliders for numeric values, **ON/OFF** for
  switches, lists for operating modes.
  - The search field filters the controls; large plugins have over a hundred.
  - **Double-click a control's name** to set this control to its default value.
  - **RESET** resets all controls of the plugin.
  - **PLUGIN WINDOW** (only for plugins with their own interface, e.g. all LSP plugins)
    opens the plugin's own interface in a separate window; a second click closes it again. What you
    turn there is taken over by JAMMeeter at once, and conversely the window shows changes from the
    control list and RESET. The plugin's graphs, spectrum and level meters run live; with LSP EQs
    the spectrum analysis is off by default (switch it on in the plugin window under "FFT" or in the
    control list under "FFT analysis"). After every version change, LSP shows a welcome dialog once;
    close it with "Close".
    Some interfaces work directly on the running plugin (e.g. Cardinal FX), and so does every
    CLAP plugin window. They open only while the plugin is running. If the chain is rebuilt
    (another plugin inserted or removed, sample rate changed), such a window closes briefly and
    opens again.
    Under Wayland the window runs through XWayland, like LV2 windows; CLAP plugins without an X11
    interface have no **PLUGIN WINDOW** button.
- **ACTIVE/BYPASS** (top right) bypasses the plugins and the external insert, like a left click on
  **FX**; GATE, COMP and EQ keep running.
- **×** or **Esc** closes the window.

The chain and the control values are stored in the profile. If a plugin is missing at the next
start (e.g. uninstalled), it stays in the chain grayed out with "(missing)" and lets the
sound through unchanged. The same happens to plugins of a format that is switched off; they are
marked "(CLAP off)" or "(LV2 off)" and run again as soon as the format is switched back on.
If a plugin delivers invalid values, JAMMeeter switches it off and shows a note at the top of the
window.

## Load and protection against faulty plugins

- Next to every plugin that is on is its **load**: how much computing time it needs relative to the
  duration of the sound (LSP effects mostly below 1 %). Above 50 % the number turns red.
- If a plugin constantly needs more than half the time for about half a second, JAMMeeter switches
  it off before the sound drops out on all channels, and reports this in the FX window.
- If JAMMeeter crashes while your own plugins are loaded, it starts the next time with **all your
  own plugins switched off** and shows a red note at the top. The plugins are then only loaded when
  you switch them back on one by one in the FX window. That way you can find out which one caused
  the crash. **OK** hides the note.
- Quitting normally (closing the window, logging out, Ctrl+C in the terminal) does not count as a
  crash.

## Latency

A plugin's latency is shown next to its name ("Latency 5.0 ms"), that of the whole chain at
the top of the window. SYNC compensates for it between channels (see
"[Syncing outputs](Channels.md#syncing-outputs-sync)").

## Plugin state

The **internal state** of a plugin beyond its controls is stored in the profile too, e.g. the file
of a convolution loaded in the plugin window (LSP Impulse Responses). JAMMeeter reads it from the
running plugin every few seconds and when saving; after a restart or a profile switch, the plugin
loads the file again. Only the **path** is stored: if the file is moved or deleted, the plugin
misses it at the next start. **RESET** resets only the controls; a loaded file stays. CLAP plugins
keep their state the same way; what it contains is up to the plugin.

## FX presets

An FX preset stores a channel's plugin chain under a name, so a set of plugins can be called up
again later or used in another channel. Presets belong to no profile: every channel of every
profile can load them.

- **PRESETS** in the head of the FX window opens the management on the right; a second click
  closes it. After loading or saving, the button reads **PRESET: name** with the name of the
  channel's preset (it stays shown even if you change the chain afterwards).
- A preset holds the plugins with all their settings and their internal state (e.g. a loaded
  impulse response), the external insert with its programs and latency, and the places of
  **GATE**, **COMP** and **EQ** in the chain. The settings of gate, compressor and EQ themselves
  stay with the channel.
- **+ Save chain as preset** asks for a name. If a preset of that name exists, JAMMeeter asks
  before overwriting it.
- A click on a preset's name loads it into the channel. Loading **replaces** the channel's
  plugins; if the channel has any, JAMMeeter asks first. The currently loaded preset is marked
  with ●.
- **SAVE** next to a preset overwrites it with the channel's chain (after a question),
  **RENAME** renames it, **×** deletes it (after a question). Deleting a preset does not change
  the channels that use its plugins.
- The **switch** in front of each preset decides whether it appears in the
  [effect switcher](#effect-switcher): on (default) = shown, off = only here in the FX window. The
  switch is stored in the preset and stays when the preset is overwritten or renamed.
- Plugins of a preset that are not installed on this computer (or whose format is switched off)
  stay in the chain as "missing", as in a profile.
- The presets are files in `~/.config/jammeeter/fx-presets/` (one `.toml` per preset); they can
  be copied to another computer.

## JAM Voice Changer

A voice changer that comes with JAMMeeter: put it on the microphone channel and you speak with a
different voice, e.g. as a cartoon mouse in a stream or as a radio announcer in a voice chat. It is
a CLAP plugin, so **switch on CLAP** under **⚙ → Plugins** first; then it appears in the FX
window's selection as "JAM Voice Changer" (maker JAMMeeter, marked "Mono").

| Control | What it does |
|---|---|
| **Voice** | The voice, a list of 24 (see below). Switching is smooth, without clicks. |
| **Amount** | 0 … 100 %: how much of the changed voice is heard. 100 % = only the changed voice, lower values mix in your own. |
| **Pitch** | −12 … +12 semitones on top of the voice's own shift, e.g. an even higher mouse or a less deep lord. |
| **Output** | −24 … +12 dB. Every voice is set to about the level of your own voice; adjust here if one is too loud or too quiet for you. |

| Voice | Sound |
|---|---|
| **Mouse** | Small cartoon animal: much higher (+8 semitones), thin, a little nasal. |
| **Dark Lord** | Big villain behind a mask: deeper (−4), chesty, helmet resonance, a little room. |
| **Hell Lord** | Demon: deep (−6) with a voice an octave lower mixed in, growl, distortion, large hall. |
| **Cyborg** | Robot: slightly lower, metallic, ring-modulated, coarser. |
| **Sponge** | Cartoon sponge: higher (+5), nasal, wobbly. |
| **Fairground Announcer** | Horn loudspeaker over a fairground: only midrange, strongly compressed, distorted, echo. |
| **Walkie-Talkie** | Narrow, distorted, coarse, hiss while talking and a short noise burst when you stop. |
| **Radio** | Old AM radio: midrange only, slight distortion, quiet hiss, crackle and hum. |
| **Police Radio** | Police radio: narrow and hard, hiss while talking, a beep and a noise burst when you stop. |
| **Chipmunk** | Cartoon chipmunk: an octave higher, bright, slightly doubled. |
| **Masked Hero** | Masked hero: lower (−3), gravelly, pressed, very close. |
| **Brute** | Raging giant: much lower (−7), growling, distorted, huge. |
| **Alien** | Alien: wobbling pitch, a wandering ring modulator, flanger, space. |
| **Action Hero** | Action film hero: a bit lower, raspy, close and present. |
| **Nasal Villager** | Through the nose: hollow, nasal, a little higher. |
| **Big Robot** | Giant robot: lower (−5), metallic, doubled by a chorus, a short hall. |
| **Cartoon Dad** | Cartoon dad: a bit lower, dull, from the belly. |
| **Raspy Mom** | Cartoon mom: a bit higher, hoarse, nasal. |
| **Megaphone** | Megaphone: horn sound, heavily distorted, no echo (unlike the Fairground Announcer). |
| **Storm** | Electric storm: crackling sparks while you talk, crushed, flanged. |
| **Puppet Master** | Horror voice disguiser: low (−6), distorted, dark. |
| **Vintage Broadcast** | A 1960s speech on radio and TV: narrow, tape wow, quiet hiss and hum, a hall. |
| **Symbiote Beast** | Monster with two voices: low plus an even lower one, growling and rough. |
| **Speech Computer** | 1980s speech computer: the voice is held at one pitch (110 Hz; Pitch moves it), coarse and narrow. |

Good to know:

- **Saving and switching:** the chosen voice and the controls are saved in the profile like any
  plugin setting. Save the chain as an [FX preset](#fx-presets) per voice (e.g. "Voice Mouse",
  "Voice Radio") to switch between them with two clicks, or keep one profile per voice.
- **Latency:** the voice is 27.6 ms late (at 48 kHz), the same for every voice, also at Amount 0;
  SYNC compensates for it. You hear yourself slightly delayed if you monitor your own microphone.
- **Not a voice clone:** it is classic effects processing (pitch shift, filters, distortion, echo),
  no AI. It sounds clearly like "cartoon", "robot" or "radio", not like a particular person or
  character.
- **Placement:** after the built-in GATE works best (the gate keeps room noise out of the
  walkie-talkie hiss). The compressor and EQ of the channel can stay after it.
- A stereo channel runs the plugin twice (left and right), like every mono plugin; on a microphone
  both sides are the same.
- The plugin also works in other CLAP hosts (e.g. Bitwig, REAPER, Carla): the .deb installs it as
  `/usr/lib/clap/jam-voice.clap`, `make install-app` as `~/.local/lib/clap/jam-voice.clap`, and
  the AppImage keeps it inside.

## Effect switcher

A window of its own for switching FX presets quickly, e.g. during a stream: **right click on the
tray icon → Effect switcher** (the tray icon is switched on under ⚙ → **User interface**). It is a
normal window beside the mixer, not inside it; it stays open when the mixer window is hidden in
the tray, and it can be moved to another screen.

- Every input channel (hardware inputs and virtual channels) is a column, side by side, with
  its name on top.
- Below it the channel's FX state: **ACTIVE** or **BYPASS** switches its plugins on and off
  like a left click on **FX**; "no plugins" when the channel has none.
- Below that every [FX preset](#fx-presets) as a button, except those whose switch is off in
  the FX window's preset list. **A click loads the preset into that
  channel at once**, without the question the FX window asks. The preset loaded last is marked
  (● and highlighted).
- The window grows when channels or presets are added. Close it with its X; the mixer keeps
  running.

Presets are made in the FX window (**PRESETS → + Save chain as preset**); with no presets yet,
the switcher says so. A preset that cannot be loaded shows its error at the bottom of the window.

## Profiles, presets and settings: what is stored where

| What | Stored in | Switches with |
|---|---|---|
| A channel's chain: plugins, their values and state, the external insert, the order including GATE/COMP/EQ, bypass | the **profile** (`~/.config/jammeeter/profiles/<name>.toml`) | the profile |
| Values of GATE, COMP and EQ | the **profile** | the profile |
| FX presets | `~/.config/jammeeter/fx-presets/<name>.toml` | nothing: every channel of every profile can load them |
| Plugin formats on/off, scan cache, skipped plugins | `~/.config/jammeeter/config.toml`, `plugin-cache/` | nothing: per user |

So there are two ways to switch between plugin setups:

- **Per profile:** every profile keeps its own chains. Switching the profile (title bar, see
  [Title bar → Profiles](TitleBar.md#profiles)) switches the plugins of all channels at once, e.g.
  a "Streaming" profile with noise suppression and a "Music" profile without.
- **Per channel with FX presets:** a preset puts one stored chain into one channel, in any
  profile, e.g. the same voice chain for the microphone in every profile, or for a second
  microphone.

## Effects in another program (external hosts)

Plugins can also run in a separate program instead of inside JAMMeeter, e.g. in **Carla**. Carla
can host VST2/VST3 and LADSPA plugins as well, and Windows plugins through yabridge. If a plugin
crashes there, only that program goes down; the mixer keeps playing. The plugins' memory is then
used by that program, not by JAMMeeter.

There are two ways:

**External insert (in series, inside one channel).** In the FX window, **+ External insert** adds
an entry "⇄ External insert" to the chain. It can be switched on and off and moved like a plugin;
a channel has at most one.

- **Send to:** the program whose inputs get the channel's sound at this point of the chain.
- **Return from:** the program whose outputs come back into the chain.
- **By hand (patchbay)** leaves the connections to you, e.g. in Carla's patchbay or in qpwgraph.
  The ports are `lm.engine:insert.<channel>.send.FL/FR` and `lm.return:insert.<channel>.return.FL/FR`.
- If nothing is connected to the return, the sound passes the insert **unchanged**, no silence.
  "Return connected" shows when something is connected.
- **Round trip:** the way out and back takes at least **one audio cycle** (the PipeWire quantum,
  e.g. 21.3 ms at 1024 samples and 48 kHz), plus whatever the program itself adds. **MEASURE**
  sends a click through the program and times its return; for about a second you hear the channel
  without the insert. You can also type the value in (Enter). SYNC uses this value like the
  latency of a plugin.
- When an external insert is added or removed, the mixer rebuilds its engine: the sound drops out
  briefly and your own plugins are loaded again.

**Aux send and return (in parallel, e.g. one reverb for several channels).** Choose the program as
the device of an **A bus** (it gets the mix of every channel routed to that bus) and as the device
of a **hardware channel** (its output comes back there and can be routed on with A1 …, like any
channel). Do not route that channel to the same A bus, or the sound runs in a circle.

A channel whose sound comes from another program reaches the mixer through the node `lm.return`,
one audio cycle late. That is deliberate: when a program has separate nodes for its input and
output, PipeWire cannot see the loop through the mixer, and the whole audio graph would stop.

### Example: Carla as an external insert

The steps on the JAMMeeter side; how plugins are added in Carla is described in its own
documentation.

1. Start Carla and add the effects there. Carla must run with audio inputs and outputs in the
   PipeWire graph (through PipeWire's JACK support).
2. In JAMMeeter, open the FX window of the channel and click **+ External insert**.
3. Choose Carla under **Send to** and under **Return from**. It appears in the lists with its
   name; if not, choose **By hand (patchbay)** and connect the ports in Carla's patchbay or in
   qpwgraph.
4. "Return connected" appears. Click **MEASURE** so that SYNC knows the round trip.
5. Move the entry in the chain to the place where the effects should act, e.g. after the EQ.

**Several channels, different effects.** Carla in rack mode has exactly one stereo pair of inputs
and outputs for the whole rack. If several channels send to the same Carla, their sound is mixed
in Carla and its output goes back to every one of them. For different effects per channel, start
one Carla per channel (each with its own client name, so the lists can tell them apart), or use
Carla's patchbay mode, choose **By hand (patchbay)** for send and return and wire each channel
yourself.

So far this has been tested with `pw-loopback` and a test host standing in for the program; a
test with Carla itself is still to be done.
