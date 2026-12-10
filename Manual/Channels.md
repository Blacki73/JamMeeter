<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Channels

**English** | [Deutsch](de/Kanalbedienung.md)

The mixer consists of vertical strips. On the left are the **input channels** – everything that
goes into the mixer –, on the right under "Buses" the **outputs**.

- **Hardware**: inputs from real devices, e.g. a microphone.
- **Virtual**: virtual output devices (e.g. "System", "Music", "Chat"). Applications select them as
  their output device in the system's audio settings; there they are called "JAM System",
  "JAM Music" …
- **Buses**: A buses (A1, A2 …) play to real devices (speakers, headphones), B buses (B1, B2 …) are
  virtual microphones that other applications (Discord, OBS …) can select as their microphone.

## Adding and removing channels

- **Add:** Click **+** next to "Hardware" or "Virtual". The new channel appears at the right end of
  its group, and the window gets wider.
  - **Hardware** ("Input 4" …): starts **without a device** ("—"); choose the input device in the
    list. Out of the box it goes to **B1**.
  - **Virtual** ("Virtual 5" …): gets its own output device "JAM Virtual 5" that applications can
    select. Out of the box it goes to **A1**.
- **Remove:** Click **×** at the top right of the channel – **remove?** appears – and
  click again to confirm. The channel disappears along with its settings; for a virtual channel
  also its output device (applications that played into it move to another device). Another
  **×** or **+** cancels the question.
- If **DEFAULT OUT** is on and the first virtual channel is removed, the next virtual channel takes
  over that role; if there is none left, the previous default output is restored.
- While a channel is added or removed, the sound of all channels is interrupted briefly (a fraction
  of a second).

## Adding and removing buses

- **Add:** Next to **Buses** are **+A** and **+B**:
  - **+A** creates a hardware output ("A3 Output 3"). It initially plays to the system's default
    output; choose the device in the list in its header, as with A1. Without an output device in
    the system, no A bus can be created.
  - **+B** creates a new virtual microphone ("B3 Mic 3", in the system "JAM Mic 3") that
    applications can select as their microphone.
  - New buses get the next free number and are sorted: first all A buses, then all B buses. No
    channel goes to a new bus at first.
- **At most 8 buses** (A and B together); then +A and +B are grayed out.
- Every additional bus adds one button to the button column next to each fader. From the fifth bus
  on, the window therefore gets 26 pixels taller per bus so the faders do not get shorter (also in
  compact view); with fewer buses it gets lower accordingly.
- **Remove:** **×** at the top right of the bus, **remove?** appears, click again.
  The bus disappears along with its settings, all channels lose this output; for a B bus its
  virtual microphone disappears too (applications recording from it get another microphone). The
  **last bus** cannot be removed (no ×).
- Every profile can have a different set of buses; they are stored in the profile.
- Adding or removing a bus also interrupts the sound briefly.

## Renaming channels and buses

- **Double-click** the name of a channel (hardware or virtual, e.g. "Music") or of a bus (e.g.
  "Speakers"; the short name A1 stays) to open an input field with the old name selected.
- **Enter** applies the new name, **Esc** cancels. Empty names are ignored; names are at most 32
  characters long.
- The name in the mixer changes at once and is stored in the profile.
- Virtual channels: the name of the output device in the system follows ("JAM Music" →
  "JAM Games"):
  - If **no** application is playing into the channel, it changes at once.
  - If an application is playing into it, the old system name stays until JAMMeeter is started
    again – otherwise the application would be disconnected from the device.
- B buses: likewise, the name of the virtual microphone follows ("JAM Stream Mic" → "JAM Stream"),
  at once if **no** application is recording from it, otherwise at the next start.
- Hardware channels and A buses: only the name in the mixer changes; the devices (microphone,
  speakers) keep their system names.

## Moving applications between channels

Below the color pad of every virtual channel it shows which applications are currently playing
into that channel, e.g. "Firefox" or "Spotify". An application with several streams appears once,
with the count in parentheses ("▸ Firefox (2)"). If nothing is playing, it says
"no playback".

![JAMMeeter](../docs/screenshot-appstream-DnD.png)

Below each application name is a horizontal volume slider with a percentage. It controls the
volume of that application itself, independent of the channel's fader. The scale matches the
system's volume control (pavucontrol, KDE): 100 % = unchanged, 50 % ≈ −18 dB. Changes made there
show up here and vice versa; WirePlumber remembers the volume per application.

To route an application into another channel, drag its entry with the mouse onto another virtual
channel and release it. The target channel is outlined in amber while dragging. Releasing anywhere
else or pressing **Esc** cancels.

This is the same as moving it in the system's volume control (e.g. pavucontrol): the session
manager (WirePlumber) reconnects the stream.

**JAMMeeter remembers the choice** in the profile, per application (under the name shown in the
channel). It routes the application back to that channel:

- when it plays again later,
- when it opens more streams,
- after JAMMeeter is restarted, even if the application was already running before.

This applies even if the application itself asks for another output device. If an application is
needed elsewhere, simply drag it onto another channel again. If a channel is removed, JAMMeeter
forgets the applications that belonged to it.

Moves made in pavucontrol are **not** remembered by JAMMeeter. A stream started later then lands
on the remembered channel again.

### Expanding groups: single streams

A **right click** on an application with several streams expands the group ("▾ Firefox (3)"),
another one collapses it. Below it, every stream is listed indented with its **title** as the
application reports it (in Firefox the title of the tab or page; if it changes, the display
follows). If a stream reports no title, it shows "Stream <number>".

- Every stream has **its own volume slider**. The group's slider still sets all streams to the
  same level and shows the **loudest** stream.
- **Dragging a stream by its title onto another channel** moves only that stream. The
  application's channel stays; new tabs keep landing there. How the moved tab is recognized after a
  reload or a page change is explained in the next section.
- Dragging the group's name moves the whole application, as before, and remembers it.

### How JAMMeeter recognizes applications and tabs

**Whole applications** are recognized by their name (`application.name`, e.g. "Firefox"). This
assignment is stored in the profile and applies permanently (see above).

**Single tabs or windows** cannot be recognized as reliably. A browser reports every tab as a
separate stream, but without any identifier for the tab or window. In `pactl list sink-inputs`,
Firefox's streams differ only in:

| Entry           | Meaning                          | Usable for recognition?                                                                                                 |
| --------------- | -------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `media.name`    | Title of the page or video       | only as long as the title stays the same                                                                                |
| `object.id`     | Number of the stream in PipeWire | no: freed numbers are reused immediately; a new stream often gets the old number, even if it belongs to a different tab |
| `object.serial` | running number, never reused     | shows whether it is a **new** stream, but not which tab it belongs to                                                   |
| `pulse.corked`  | playback paused                  | no                                                                                                                      |

`client.id` and `application.process.id` are the same for **all** tabs: Firefox talks to PipeWire
over a single connection (one "client") for all tabs.

**When a new stream appears:** on a **reload** and when **navigating to another page**, the
browser ends the stream and opens a new one (new `object.serial`). On **pause** it stays. With the
**next video** in a YouTube playlist, presumably only the title of the same stream changes; you can
check this by an unchanged `object.serial`.

**How the assignment follows a moved tab:**

1. As long as its stream is running, it stays on the channel, even if the title changes.
2. When the stream ends, a new stream **of the same application** takes over the channel if it
   - has **the same title** the moved stream last had (reload; even if the video only starts much
     later), or otherwise
   - starts **within 10 s** after the end (another page in the same tab that plays right away).
3. A new stream to which neither applies goes to the application's channel.

**Limits:**

- If **another** tab of the same application starts within those 10 s, it lands on the moved
  tab's channel.
- If two tabs have the same title (e.g. the same video), the wrong one may take over.
- A new page where you only press play after more than 10 s and that has a different title lands
  with the application again. Then simply drag the tab once more.
- The assignment of single tabs is **stored in the profile**, with the application name and the
  last **page title** (so the title is in the profile file under `~/.config/jammeeter/`). After a
  restart of JAMMeeter, of Firefox or of the computer, a tab with that title comes back to its
  channel. After a restart **only the title** counts: the 10 s rule applies again only to tabs
  that were moved in this session or took over their rule.
- At most 32 tabs are remembered; after that the oldest drop out. Tabs without a title are not
  stored. Every profile has its own assignments.
- The assignment is cleared when you drag the tab back onto the application's channel, move the
  whole group, switch the profile or remove the channel.

**See for yourself:** `pactl list sink-inputs` in a terminal shows all streams with these entries.
Run it before and after reloading a tab, and `object.serial` tells you whether a new stream was
created.

## Syncing outputs (SYNC)

If a virtual channel plays on two devices at once (e.g. A1 = speakers, A2 = Bluetooth speaker), the
sound arrives later on the slower device – with Bluetooth often 200–300 ms. **SYNC** (below M/S in
the channel) compensates for this: the sound on the faster output is delayed until both play at
the same time.

- SYNC delays **only this channel**. Channels without SYNC are never delayed.
- Only the A outputs the channel currently goes to count. For device latency, B buses (virtual
  microphones) are not delayed.
- **Latency of your own plugins:** plugins with lookahead (limiters, some noise suppressors) delay
  their channel by a few milliseconds. If channels share an output (including a B bus), a channel
  with SYNC waits there for the slower one: if, for example, a noise suppressor with 10 ms runs on
  the microphone and microphone and game both play to B1, the game arrives on B1 10 ms later with
  SYNC, i.e. at the same time as the voice. The channel with the plugin does not need SYNC itself
  (hardware channels have none). Below SYNC it then shows e.g. "B1 +10". The FX window shows the
  latency per plugin and for the whole chain; it follows the settings (e.g. lookahead)
  automatically and does not count while the plugin is off or the chain is bypassed.
- Below SYNC, when it is on, it shows **what is being delayed right now**, e.g. "A1 +243" = the
  sound of this channel arrives 243 ms later on A1. "±0" = nothing is delayed (the channel goes to
  only one A output, or both devices report the same latency).
- In every A bus, below the volume on the left, is the **latency the device reports** (e.g.
  "21 ms" for speakers, "264 ms" for a Bluetooth speaker; "– ms" = not reported). SYNC compensates
  for these differences automatically.
- To the right of it is the field **[ 0 ] ms**: an **additional delay of this output** for all
  channels with SYNC. It **takes effect while you type**; Enter is not needed. Range −500 …
  1500 ms.
- The knob **DELAY** next to **LIM** sets the same value (A buses only). **0 is at the top
  center**, positive to the right (green arc), negative to the left (red arc). Around 0 it is fine
  (a few ms per mouse movement), towards the ends coarse. It works like the other knobs: drag
  (up/down), mouse wheel, arrow keys (finer with Shift), **double-click = 0**. When hovered it shows
  the value ("+34 ms"). Field and knob always show the same value.
- Below SYNC is the **total** delay: automatic compensation + additional delay. Example: speakers
  21 ms, Bluetooth speaker 264 ms, additional delay on A1 = 30 → "A1 +273" (243 + 30).
- **Fine-tuning by ear:** if the speakers (A1) are still **too early** despite SYNC, enter e.g.
  `30` on A1. If they are **too late**, enter a negative value on A1 (e.g. `-20`) or a positive one
  on A2. Without SYNC the field has no effect.
- The compensation follows automatically when the reported latency changes (different device,
  different Bluetooth codec, different buffer size).
- To set it by ear: play something with a clear attack (clapping, a metronome) and change the
  additional delay in 10–20 ms steps until you no longer hear an echo.
- Note: because of the delay, the sound of this channel arrives later on the faster device than
  before. With videos the picture may then run slightly ahead of the sound.

## Input channel at a glance

```
┌───────────────────────┐
│ System             ×  │ ◄ name, × = remove channel
│ [lm.strip.1 ] [Stereo]│ ◄ device (selectable for hardware inputs only), channel format
│                       │
│ ▌▌ 12 ┃       [A1]    │
│ ▌▌  6 ┃       [A2]    │ ◄ outputs the channel goes to
│ ▌▌  0─╂─      [B1]    │
│ ▌▌  6 ┃       [B2]    │
│ ▌▌ 12 ┃       [M ]    │ ◄ mute
│ ▌▌ 20 ┃       [S ]    │ ◄ solo
│ ▌▌ …  ┃               │
│  ▲  ▲  ▲              │
│  │  │  └ volume control (fader)
│  │  └ scale
│  └ level meter
│        0.0            │ ◄ set volume in dB
│ ───────────────────── │
│ [EQ]  [DYN]  [FX]     │ ◄ equalizer / dynamics / your own plugins
│    (◠)      (◠)       │
│   GATE     COMP       │ ◄ noise gate / compressor
│ ┌───────────────────┐ │
│ │         •         │ │ ◄ tone (color pad)
│ └───────────────────┘ │
│        COLOR          │
└───────────────────────┘
```

The level meter is described in the chapter [Level meters](Meters.md).

The picture shows the default theme. Other [themes](Themes.md) draw the same elements differently,
but they are always operated the same way:

- **Fader:** narrow cap, pill, round knob on a wide track, or a wide track filled up to the value
  whose top rounding is the knob; with the round knob the dB value is shown in the knob instead of
  below it.
- **Scale:** without a scale the fader gets wider accordingly.
- **Knobs:** arc, horizontal bar or ring with a dot.
- **Output buttons:** optionally with a triangle in front (▶ A1).
- **Width:** channels and buses can be wider or narrower.

## Device

- **Hardware input**: choose the input device in the list (e.g. the microphone).
- **Virtual channel**: the field is grayed out and shows the internal name (`lm.strip.1` …).
  Which applications arrive here is set in the application or in the system's audio settings by
  choosing "JAM System", "JAM Music" … as the output device.
- **Device switched off or unplugged** (e.g. a Bluetooth speaker): the field keeps showing the last
  known name ("JBL Grip"), but in **gray**. A tooltip says "Not connected". The
  assignment stays: when the device is back, JAMMeeter plays on it again. The same applies to the
  output devices of A1 and A2. The name is stored in the profile; for that, the device must have
  been connected once while JAMMeeter was running.
- **Other programs** appear in the list after the devices as "Program: …", e.g. a plugin host such
  as Carla. A hardware channel can take its sound from one, and an A bus can play into one. See
  "[Effects in another program](#effects-in-another-program-send-and-return)".

## Channel format and surround

To the right of the device selection, every channel and every output shows its **channel format**:
how many channels the signal has and which speakers they are. The default is **Stereo**; existing
profiles do not change.

| Format | Channels | Speakers                                   |
| ------ | -------- | ------------------------------------------ |
| Mono   | 1        | mono                                       |
| Stereo | 2        | front left/right (FL FR)                   |
| 2.1    | 3        | FL FR + subwoofer (LFE)                    |
| 4.0    | 4        | FL FR + rear left/right (RL RR)            |
| 4.1    | 5        | FL FR LFE RL RR                            |
| 5.1    | 6        | FL FR + center (FC) + LFE + RL RR          |
| 5.1S   | 6        | like 5.1, but side (SL SR) instead of rear |
| 7.1    | 8        | FL FR FC LFE RL RR SL SR                   |
| 7.2    | 9        | like 7.1 + a second subwoofer              |

- **Click the format** to open the list.
- **Auto** (hardware inputs and A buses only): the format follows the device. The button then shows
  e.g. **A 5.1**. If you change the device, the format adapts by itself, e.g. from 5.1 to Stereo for
  headphones. A surround sound card usually only delivers 5.1 when its profile in the system's
  audio settings is set to "Surround 5.1" (or 4.1, 7.1 …); otherwise it reports itself as stereo.
- **Colors**: formats with more than two channels are shown in amber. **Red** means: the fixed
  format does not match the device (e.g. Stereo on a 5.1 card). Channels without a counterpart then
  stay unconnected; the tooltip names the device's format. Fix: choose Auto.
- **Virtual channel** (System, Music …): the format determines the output device applications see.
  With 5.1, "JAM System" appears as a 5.1 device, and games or video players output real 5.1. When
  switching, the device is recreated; the sound drops out briefly, and running applications are put
  back onto the channel automatically afterwards.
- **B buses**: the format determines the virtual microphone (default Stereo; OBS, for example, can
  record 5.1).
- **Mixing together**: a channel with more channels than the output is downmixed (5.1 → headphones:
  center and rear channels proportionally to the front, according to ITU-R BS.775). A channel with
  fewer channels lands only on its own speakers – stereo on front left/right –, unless the output
  has **UPMIX** switched on (see [Upmix window](#upmix-window)).
- Your own plugins (FX) process only front left/right on surround channels; the other channels
  pass through unprocessed but delayed by the same amount.

## Volume control (fader)

| Action                     | Effect                         |
| -------------------------- | ------------------------------ |
| Drag                       | set the volume (−72 to +12 dB) |
| Mouse wheel over the fader | in steps of 0.5 dB             |
| Double-click               | back to 0 dB                   |
| Right click                | back to 0 dB                   |

0 dB means: unchanged. Above it the signal gets louder, below it quieter. The number below the
fader shows the set value. In themes with a round fader knob (e.g. Voicemeeter Style) the value is
shown in the knob, and the line below stays empty.

## Outputs A1, A2, B1, B2 …

The buttons to the right of the fader (one per bus) determine **where the channel goes**. Each
button switches one output on or off; a channel can go to any number of outputs at once. A lit
button means: the channel can be heard on this output.

Example: music should go to speakers and headphones, but not into the stream → on "Music", A1 and
A2 on, B1 off.

## Mute (M) and solo (S)

- **M** mutes the channel.
- **S** (solo) mutes all **other** channels while it is active. If several channels are on solo,
  exactly those can be heard. Handy for quickly listening to a single channel.
- Solo is not saved on quit; after a restart it is off.

## EQ, DYN and FX

| Button  | Left click                                             | Right click                                                  |
| ------- | ------------------------------------------------------ | ------------------------------------------------------------ |
| **EQ**  | channel equalizer on/off                               | open the equalizer window                                    |
| **DYN** | noise gate and compressor together on/off              | open the dynamics window                                     |
| **FX**  | bypass the channel's own plugins / switch them back on | open the FX window (see [FX window](#fx-window-own-plugins)) |

**FX** is lit when the channel has its own plugins and they are not bypassed.

A button is lit when the function is on. **DYN** is lit as soon as the noise gate _or_ the
compressor is on; a left click then switches both off, otherwise both on. To switch them
individually, click the label below the respective knob (see below).

## GATE and COMP knobs

- **GATE (noise gate)**: everything quieter than the set threshold is suppressed – e.g. noise or
  keyboard clatter between spoken sentences. Range −70 to 0 dB, default −40 dB.
- **COMP (compressor)**: everything louder than the threshold is attenuated. Loud and quiet passages
  move closer together. Range −60 to 0 dB, default −18 dB.

| Action                              | Effect                                                                |
| ----------------------------------- | --------------------------------------------------------------------- |
| Mouse over the knob                 | the label shows the current value instead of the name (e.g. −40.0 dB) |
| Drag up/down                        | set the threshold                                                     |
| Mouse wheel over the knob           | in small steps                                                        |
| Arrow up/down (mouse over the knob) | in small steps, very fine with Shift                                  |
| Double-click                        | back to the default value                                             |
| Click the label GATE/COMP           | switch the function on/off individually                               |

When the function is off, the knob is gray; when it is on, it is colored. Depending on the theme,
the knob is an arc, a horizontal bar or a ring with a dot; it works the same way.

## Tone (color pad)

The field at the bottom of the channel is a quick tone control for voices. Drag the dot with the
mouse to the desired position:

```
          present
             ▲
             │
   dark ◄────┼────► bright
             │
             ▼
            soft
```

- **Left/right**: darker ↔ brighter (lows and highs are tilted against each other, up to ±10 dB).
- **Up**: more present, the voice cuts through better (boost around 3 kHz up to +10 dB, at the same
  time less "boom" around 400 Hz).
- **Down**: softer, warmer (the reverse).
- **Right click** on the field: back to the center (neutral).

Moving the dot switches the channel's equalizer (EQ) on automatically. The color pad and the EQ
window work independently of each other: settings in one do not change the other.

## EQ window

![JAMMeeter](../docs/screenshot-eq.png)

Open it with a **right click on EQ**. The window shows the channel's frequency curve with eleven
points, distributed from 32 Hz to 16 kHz out of the box: at the very bottom the lows (100 Hz,
"LOW"), at the very top the highs (8 kHz, "HIGH"), in between nine bells ("PEAK"). All start at
0 dB.

Above the curve, **PRESET** chooses a ready-made tone setting: Normal (flat), Classical, Dance,
Heavy Metal, Hip Hop, Jazz, Pop, Rock, Acoustic, Vocal Boost, Bass Boost, Treble Boost, R&B,
Reggae, Country, K-Pop. A preset sets all eleven bands to its factory frequencies and levels and
switches the EQ on. Preamp and color pad stay as they are. As soon as you change something yourself
(drag a point, Q, double-click), the field shows **Manual**. If you restore a preset's values
exactly, its name appears again. Normal corresponds to RESET but leaves the preamp alone.

Behind the curve runs a **live analysis** of what is currently playing through the channel:

- **gray**: the signal **before** the EQ;
- **green**: the signal **after** the EQ, i.e. what the channel outputs.

So you see directly what a setting does. The analysis scale is on the right edge (−20 / −40 /
−60 dBFS; top = full scale). The analysis runs only while the window is open.

| Action                        | Effect                                                                            |
| ----------------------------- | --------------------------------------------------------------------------------- |
| Drag a point                  | left/right: frequency, up/down: boost or cut (±18 dB)                             |
| Mouse wheel over a point      | bandwidth (Q): narrower or wider                                                  |
| Double-click a point          | this band to 0 dB                                                                 |
| Click a field below the curve | select the band; type, frequency, gain and Q are shown at the bottom right        |
| PREAMP                        | level before the EQ, −24 to +12 dB; Ctrl+click sets it to 0                       |
| RESET                         | reset all eleven bands and the preamp (on/off stays unchanged)                    |
| ON/OFF                        | equalizer on/off (like a left click on EQ); off = the preamp has no effect either |
| × or Esc                      | close the window                                                                  |

The points may overtake each other; the fields below the curve always sort themselves by frequency.
The fields show "+" before boosts; unchanged bands stay gray.

## DYN window

![JAMMeeter](../docs/screenshot-dyn.png)

Open it with a **right click on DYN**. At the top is the preset selection, below it the compressor
("Compressor") and the noise gate ("Gate") – each with a heading, on the left its own curve (input
level → output level of this stage), to the right of it its knobs. Identical knobs (THRESH, ATTACK,
RELEASE) are aligned exactly above each other. In the channel the noise gate comes first, then the
compressor: so the compressor's curve receives the signal the noise gate let through.

**Presets:** the **PRESET** dropdown sets gate and compressor in one go – values and on/off:

| Preset      | Gate                 | Compressor           | Intended for                    |
| ----------- | -------------------- | -------------------- | ------------------------------- |
| Normal      | off                  | off                  | factory setting, no dynamics    |
| Voice       | −45 dB               | −20 dB, 3:1, +4 dB   | speech in general               |
| Podcast     | −50 dB               | −18 dB, 4:1, +6 dB   | evenly loud speech              |
| Streaming   | −40 dB               | −22 dB, 4:1, +6 dB   | microphone in a stream          |
| Gaming Chat | −38 dB               | −20 dB, 3:1, +4 dB   | headset, hiding keyboard/fan    |
| Vocals      | off                  | −16 dB, 3:1, +3 dB   | singing                         |
| Noise Gate  | −35 dB, range −60 dB | off                  | only hiding noise               |
| Gentle      | off                  | −24 dB, 2:1, +2 dB   | light compression               |
| Broadcast   | −45 dB               | −28 dB, 8:1, +8 dB   | radio voice, heavily compressed |
| Music       | off                  | −20 dB, 2.5:1, +2 dB | music                           |
| Brickwall   | off                  | −6 dB, 20:1          | hard limiting of peaks          |

As soon as a knob is changed or a stage is switched on/off and the setting no longer matches any
preset, the dropdown shows **Manual**.

**Live analysis:** behind each curve, the level of the last 5 seconds or so scrolls from right to
left – gray ("in") the level _before_ this stage, green ("out") _after_ it. Where gray
sticks out above green, this stage is attenuating right now. The **green dot** ("now") shows
where on the curve the signal is working at the moment; below it on the right are the two values
("−12.0 → −15.3 dB"), in silence "no signal". The analysis runs only while the window
is open.

**Compressor (COMP)** – five knobs in a row:

| Knob                 | Meaning                                                         | Default  |
| -------------------- | --------------------------------------------------------------- | -------- |
| THRESH (threshold)   | the level from which it attenuates                              | −18.0 dB |
| RATIO                | how strongly: at 4:1, 4 dB above the threshold become only 1 dB | 4.0:1    |
| MAKEUP (makeup gain) | compensates the loss of volume caused by the attenuation        | 0.0 dB   |
| ATTACK               | how fast the compressor reacts                                  | 20 ms    |
| RELEASE              | how fast it lets go again                                       | 100 ms   |

You can drag directly in the compressor's curve: the **knee point** (circle) moves threshold and
makeup gain, the **line to the right of the knee** changes the ratio. A double-click in this curve
resets the compressor values (on/off stays unchanged).

**Noise gate (GATE)** – five knobs:

| Knob               | Meaning                                                                      | Default  |
| ------------------ | ---------------------------------------------------------------------------- | -------- |
| THRESH (threshold) | below it the signal is suppressed                                            | −40.0 dB |
| RANGE              | how far the closed gate attenuates; all the way left (−∞) = complete silence | −24 dB   |
| ATTACK             | how fast it opens when the signal gets louder                                | 20 ms    |
| RELEASE            | how fast it closes again                                                     | 100 ms   |
| HOLD               | how long it stays open at least after the signal got quieter                 | 50 ms    |

The noise gate opens at the threshold and only closes 3 dB below it (after the hold time has
passed). So it does not flutter when the signal hovers around the threshold.

In the noise gate's curve, the line drops below the threshold by the RANGE value – that is how far
the closed gate attenuates. The **square** at the threshold can be dragged horizontally; a
double-click in this curve resets the noise gate. Curves that are on are orange, curves that are
off are gray.

Below every knob is its name; when you move the mouse over it, the current value appears there.
They work like the knobs in the channel (drag, mouse wheel, double-click = default value).
**ON/OFF** switches compressor or noise gate individually – the matching knob in the channel turns
gray or colored. **RESET** resets only the values; whether the function is on or off stays
unchanged. **×** (top right) or **Esc** closes the window.

## FX window (own plugins)

A right click on **FX** opens the window. Here you insert installed **LV2 or CLAP effects** into
the channel, e.g. reverb, delay, noise suppression or another EQ. They run **before the fader**, by
default after the EQ, so the channel's level meter already shows their result. JAMMeeter does not ship any
such plugins itself. A large selection comes, for example, with the package `lsp-plugins-lv2`.
Both formats work the same way in the channel; which formats are loaded is set under
**⚙ → Plugins** (LV2 is on, CLAP is off until you switch it on there, see
[Title bar](TitleBar.md#plugins)).

- **On the left the chain:** everything in it runs from top to bottom.
  - **GATE**, **COMP** and **EQ** are the built-in effects (marked "built in"). They are always
    there and have no **×**. **ON/OFF** switches them like the knobs and buttons on the channel; a
    click on the name opens the DYN or EQ window. A new channel starts with GATE → COMP → EQ →
    plugins, as before.
  - **ON/OFF** switches a single plugin (smoothly crossfaded, without clicks).
  - **↑ ↓** change the order, for the built-in effects too: e.g. a noise suppression plugin
    before the gate, or the EQ before the compressor. The order is saved in the profile.
  - **×** removes the plugin.
  - A click on the name shows its controls on the right.
  - The fader always comes after the whole chain.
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
- **ACTIVE/BYPASS** (top right) bypasses the whole chain, like a left click on
  **FX**.
- **×** or **Esc** closes the window.

The chain and the control values are stored in the profile. If a plugin is missing at the next
start (e.g. uninstalled), it stays in the chain grayed out with "(missing)" and lets the
sound through unchanged. The same happens to plugins of a format that is switched off; they are
marked "(CLAP off)" or "(LV2 off)" and run again as soon as the format is switched back on. If a plugin delivers invalid values, JAMMeeter switches it off and shows a
note at the top of the window.

**Protection against faulty plugins:**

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

A plugin's latency is shown next to its name ("Latency 5.0 ms"), that of the whole chain at
the top of the window. SYNC compensates for it between channels (see
"[Syncing outputs](#syncing-outputs-sync)").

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
- Plugins of a preset that are not installed on this computer (or whose format is switched off)
  stay in the chain as "missing", as in a profile.
- The presets are files in `~/.config/jammeeter/fx-presets/` (one `.toml` per preset); they can
  be copied to another computer.

## Effects in another program (send and return)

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

## Outputs (buses)

```
┌───────────────────────┐
│ A1 Speakers           │ ◄ short name and name
│ [ Arctis Nova ▾][A5.1]│ ◄ target device (A buses only), channel format
│ ▌▌ scale  fader       │
│        0.0            │
│ 21 ms      [  0 ] ms  │ ◄ device latency, additional delay (A buses only)
│ ───────────────────── │
│   (◠)        (◠)      │
│   LIM       DELAY     │ ◄ limiter, delay (DELAY on A buses only)
│ [UPMIX] [NET] [M    ] │ ◄ upmix, network (only with a VBAN sender), mute
└───────────────────────┘
```

- **Target device** (A buses): which device the output plays on. "none" = no device. B buses show
  "virtual source": they are virtual microphones and have no target device.
- **Fader**: overall volume of the output, operated like on an input channel.
- **LIM (limiter)**: keeps the output from exceeding the set ceiling – protection against clipping.
  Quieter signals stay unchanged; the limiter does not boost anything. Range −12 to 0 dB, default
  −1 dB. Mouse over the knob shows the value, a click on the label LIM switches the limiter on/off.
- **Latency line and DELAY** (A buses): on the left the device's latency, on the right and on the
  DELAY knob an additional delay of the output, see [Syncing outputs (SYNC)](#syncing-outputs-sync).
- **NET** (only buses with a VBAN sender): a click switches sending on/off, a right click opens the
  network page, see [Network](Network.md#net-button-on-a-bus).
- **M**: mute the output. Outputs have no solo.
- **UPMIX**: a click switches the upmix on/off (lit amber when on), a right click opens the
  [Upmix window](#upmix-window). It only has an effect when the output has a surround format.
- Level meter: shows the finished signal after the limiter, with surround a narrow bar per channel.

## Upmix window

![JAMMeeter](../docs/screenshot-upmix.png)

Upmix spreads stereo (and mono) over all speakers of a surround output, e.g. music on a 5.1
system. Without upmix, stereo plays only on front left/right. Channels that already have a surround
format themselves are never upmixed.

Open: right click on **UPMIX** in the output. Close: × or Esc.

- **FORMAT**: channel format of the output, like the button in its header (Auto shows the detected
  format next to it). If the output is stereo, the window points out that upmix only works with a
  surround format.
- **METHOD**:

  | Method     | Center                                    | Subwoofer (LFE) | Surround                                             |
  | ---------- | ----------------------------------------- | --------------- | ---------------------------------------------------- |
  | **Off**    | –                                         | –               | –                                                    |
  | **Copy**   | –                                         | –               | copy of left/right                                   |
  | **Simple** | (L+R)/2                                   | lows of L+R     | copy of left/right                                   |
  | **PSD**    | what L and R have in common, up to C-BAND | lows of L+R     | difference L−R, damped above 7 kHz, delayed by DELAY |

  **PSD** (passive surround decoding) puts voices and everything that is the same on left and right
  into the center, and room, reverb and effects to the rear – the most natural for films and
  concert recordings. **Simple** and **Copy** sound fuller but less spacious. The methods
  correspond to PipeWire's `simple` and `psd`. Switching does not click.

- **Knobs** (double-click = default; knobs the chosen method does not use are gray):

  | Knob   | Effect                               | Range       | Default |
  | ------ | ------------------------------------ | ----------- | ------- |
  | CENTER | level of the center                  | −24 … +6 dB | −3 dB   |
  | C-BAND | upper limit of the center (PSD)      | 1 … 20 kHz  | 12 kHz  |
  | SURR   | level of the surround channels       | −24 … +6 dB | −3 dB   |
  | DELAY  | delay of the surround channels (PSD) | 0 … 50 ms   | 12 ms   |
  | LFE    | level of the subwoofer               | −24 … +6 dB | 0 dB    |
  | LFE-HZ | crossover frequency of the subwoofer | 40 … 300 Hz | 150 Hz  |

- **RESET**: all knobs to default; method and LFE option stay.
- **Speaker picture**: every speaker of the format with its current level – the brighter, the
  louder (colors as in the level meter). So you see at once whether, e.g., center and rear speakers
  get anything.
- **Mix in the LFE when downmixing (−10 dB)**: if a source has a
  subwoofer channel and the output has none (a 5.1 game on headphones), it is normally dropped, as
  the standard prescribes. With the checkbox it comes in more quietly on front left/right.
- Upmix can sound louder than stereo; the limiter (LIM) catches peaks.
- A click on **UPMIX** in the output switches between "Off" and the method used last
  (initially **Simple**). JAMMeeter remembers the method used last only until you quit; the chosen
  state itself is stored in the profile.

## Keyboard shortcuts

| Key           | Effect                                              |
| ------------- | --------------------------------------------------- |
| Esc           | close an open EQ, DYN, FX, upmix or settings window |
| Arrow up/down | adjust the knob under the mouse pointer             |
| Shift + arrow | the same, very fine                                 |
