<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Themes (color schemes)

**English** | [Deutsch](de/Themes.md)

Under **⚙ → Themes** you choose the color scheme of the whole app. Each tile shows the theme in its
own colors; a click switches at once. The choice applies to all profiles and is kept after a
restart (`~/.config/jammeeter/window.json`, field `theme`).

## Built-in themes

| Theme            | Id                 | Description                                                                                                                                                                                                       |
| ---------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Dark Amber       | `dark-amber`       | default: dark, amber accent, blue controls                                                                                                                                                                        |
| Dark Blue        | `dark-blue`        | dark, blue accent, turquoise controls                                                                                                                                                                             |
| Graphite Green   | `graphite-green`   | neutral gray, green accent, sand-colored controls                                                                                                                                                                 |
| Light            | `light`            | bright, for bright surroundings                                                                                                                                                                                   |
| High Contrast    | `high-contrast`    | black/white with strong borders, for poor visibility                                                                                                                                                              |
| Starship Console | `starship-console` | starship console: dark gray background, colored frame bars around channels and dialogs, pill buttons, knobs as bars, level meters as a chain of blocks, settings tabs as color blocks, condensed font in capitals |
| Studio           | `studio`           | bright studio desk: cream surfaces, raised dome knobs, fader caps with grip ridges, glowing pill buttons (routing green, accent orange), level meters in a dark trough                                            |

## Also shiped custom themes

| Theme           | Id              | Preview                                                                                            |
| --------------- | --------------- | -------------------------------------------------------------------------------------------------- |
| Arctic Light    | arctic-light    | <img src="../docs/themes/arctic-light-main.png" alt="JAM\|Meeter Arctic Light" height="240">       |
| LED             | led             | <img src="../docs/themes/led-dark-main.png" alt="JAM\|Meeter LED" height="240">                    |
| LED2            | led2            | <img src="../docs/themes/led2-dark-main.png" alt="JAM\|Meeter LED" height="240">                   |
| LED3            | led3            | <img src="../docs/themes/led3-dark-main.png" alt="JAM\|Meeter LED" height="240">                   |
| Studio          | studio          | <img src="../docs/themes/studio-main.png" alt="JAM\|Meeter Studio" height="240">                   |
| Midnight Studio | midnight-studio | <img src="../docs/themes/midnight-studio-main.png" alt="JAM\|Meeter Midnight Studio" height="240"> |
| Vintage Console | vintage-console | <img src="../docs/themes/vintage-console-main.png" alt="JAM\|Meeter Vintage Console" height="240"> |
| Neon Night      | neon-night      | <img src="../docs/themes/neon-night-main.png" alt="JAM\|Meeter Neon Night" height="240">           |
| Voicemeeter     | led3            | <img src="../docs/themes/voice-meeter-main.png" alt="JAM\|Meeter Studio" height="240">             |

Besides the colors, Starship Console also changes the shapes: the channel name is in the top frame
bar (input channels orange, buses lavender), buttons are colored pills with dark text (active light
blue), knobs show their value as a horizontal bar. The fader is a wide track,
rounded at top and bottom, filled light blue up to the set value; the top rounding of the fill is
the knob. The level meters are a
chain of large blocks with narrow gaps, rounded at the top and bottom, in lavender, orange and
red. In the settings the tabs on the left are color blocks with dark text (lavender, the selected
one pink). Sizes and layout stay those of the default theme; operation (drag, mouse wheel,
double-click) is the same.

Studio shows the raised styles: knobs are cream domes lit from the top left with a notch as
pointer (orange, gray when the function is off), the fader is a narrow dark groove in a sunken frame with a raised
cap with grip ridges, buttons are white pills that glow in their color when switched on (routing
green, M red, S yellow, dialog buttons orange). The same styles work in any theme via `[shape]`
(`knob = "dome"`, `fader_cap = "grip"`, `button = "glow"`, `fader_well = true`), dark ones too.

All built-in themes meet fixed contrast rules (values at least 7:1 against the background, labels
4.5:1).

## Your own themes

Your own themes are TOML files in `~/.config/jammeeter/themes/`. They appear in the tab under
**USER THEMES**. The easiest way:

1. Choose a built-in theme that comes close to what you want.
2. Press **EXPORT**: the chosen theme is written completely, with a description of every color, as
   a new file into the folder (e.g. `dark-blue-eigen.toml`).
3. **OPEN FOLDER** opens the folder in the file manager. Edit the file and save it.
4. **RELOAD** reads the files again. If your theme is currently selected, the change is visible at
   once.

The files are also read at start and when the tab is opened.

### Examples

[`themes/voicemeeter-style.toml`](themes/voicemeeter-style.toml) is a complete user theme in the
color mood of Voicemeeter Banana: slate blue, buttons with borders (active mint green, inactive
gray), mint green fader track with a round knob, knob rings, segmented green meters, cyan accent.
It uses `[colors]` for all roles and `[shape]` for round fader knobs, ring knobs, triangles before
A1 … B2, LEDs in a frame, wider meters and channels and square corners. The arrangement follows
Voicemeeter Potato: color pad and knobs at the top, meter, fader and buttons at the bottom
(`strip_sections`, `bus_sections`), channels without gaps (`*_spacing = 0`) and the captions
"Mute" and "solo" (`[buttons_control.replace]`).

[`themes/starship-console.toml`](themes/starship-console.toml) is the built-in theme Starship
Console as a complete user file ("Starship Console (eigen)", own), with all colors and shapes, every
field commented. It is a starting point for your own console variants.

Four more show other level meter styles (`meter_style`, see [Level meters](Meters.md#look-by-theme)):

| File                                                         | Name            | Look                                                                                        | Meter                                         |
| ------------------------------------------------------------ | --------------- | ------------------------------------------------------------------------------------------- | --------------------------------------------- |
| [`themes/midnight-studio.toml`](themes/midnight-studio.toml) | Midnight Studio | night blue, cool blue controls, ring knobs, pill fader knob                                 | round LEDs (`led_round`)                      |
| [`themes/tube-amp.toml`](themes/tube-amp.toml)               | Tube Amp        | warm brown like a tube amplifier, amber controls, cream text                                | round LEDs (`led_round`)                      |
| [`themes/arctic-light.toml`](themes/arctic-light.toml)       | Arctic Light    | light and cool, ice blue controls, dark meter trough                                        | gradient green → yellow → red (`gradient`)    |
| [`themes/neon-night.toml`](themes/neon-night.toml)           | Neon Night      | synthwave violet, magenta controls, cyan accent, pill buttons, fader filled up to the value | gradient cyan → violet → magenta (`gradient`) |

[`themes/vintage-console.toml`](themes/vintage-console.toml) (Vintage Console) shows graphics
(`[images]`, see below): dark wood brown with chrome knobs and chrome fader caps drawn as SVG
files in [`themes/vintage-console/`](themes/vintage-console/), glowing orange buttons.
[`themes/vintage-console-full.toml`](themes/vintage-console-full.toml) ("Vintage Console (all
options)") is the same theme with **every option** a theme file knows, each with a short
description: the lines Vintage Console sets are active, all others are commented out and show the
value that applies without them. Remove the `#` in front of a line to try an option; a good
template for your own theme.

[`themes/led.toml`](themes/led.toml) (LED) is built from SVG graphics in
[`themes/led/`](themes/led/): knobs with a blue LED ring, a blue fader cap and button pictures whose
caption sits inside the SVG (`id="label"`, see "Buttons" below), with its own font next to them
(Ubuntu Sans Bold, Ubuntu Font Licence 1.0, `led/UFL-1.0.txt`).

**All of them are already in the theme folder:** JAMMeeter puts them into `~/.config/jammeeter/themes/` at
first start, so they show up under **USER THEMES** right away; examples added in a later version
arrive with the next start, and an example you did not change is replaced by its newer version. An
edited file is never overwritten, a deleted one does not come back by itself (the list and a
checksum of each file are kept in the hidden file `.bundled` in the folder). **EXAMPLES** next to
RELOAD brings deleted examples back (and updates unchanged ones); edited files stay untouched.

### File format

```toml
name = "My Studio"        # display name; without it: the file name
base = "dark-blue"        # missing colors come from here; without it: dark-amber
[colors]
accent    = "#FF6A00"
rack_bg   = "#101418"
scrim     = "#0A0B0DB3"   # #RRGGBB or #RRGGBBAA (AA = opacity)
```

A file does not need to contain all colors: whatever is missing comes from `base`. So two lines are
enough for a new accent theme. The shapes (frames, buttons, knobs, font) also come from `base`; with
`base = "starship-console"` you get a console in your own colors.

### Shapes: the `[shape]` section

Individual shapes can be set independently of `base`, e.g. a light theme with frame bars and pill
buttons:

```toml
name = "Light Console"
base = "light"
[colors]
frame_input = "#1A63C4"
frame_bus   = "#A85F00"
[shape]
frame  = "elbow"
button = "filled"
pill   = true
knob   = "bar"
border = 0
```

| Field                 | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `radius_small`        | buttons, fields, routing (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `radius_mid`          | fields in the channel header, tooltips, tabs (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `radius_large`        | channel and bus box, profile menu (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `radius_dialog`       | dialogs (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `border`              | border width (px, 0–4)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `button`              | "outline" (border), "filled" (colored area, the border color becomes the fill) or "glow" (raised: light-to-dark gradient and a small shadow; switched on, filled in its color with a colored glow)                                                                                                                                                                                                                                                                                                                      |
| `pill`                | buttons fully rounded (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `knob`                | knobs: "arc", "bar", "ring" (full ring with a dot; colored as soon as it is turned) or "dome" (raised dome in `knob_body` with a notch in `knob_accent`)                                                                                                                                                                                                                                                                                                                                                                |
| `fader_cap`           | fader: "classic", "pill", "round" (wide track, round knob with the dB value) or "track" (wide track rounded at top and bottom, filled in `control` from the bottom up to the value; the top rounding of the fill is the knob) or "grip" (narrow groove in `fader_slot`, raised cap in `fader_cap` with grip ridges)                                                                                                                                                                                                     |
| `meter_style`         | level meter: "bar" (continuous bar; hardware inputs still show LEDs), "led" (LED chain, default), "led_framed" (larger LEDs in a dark, rounded frame), "led_round" (LEDs with round corners), "gradient" (bar with a smooth color gradient), "line" (only a bright line at the level), "blocks" (large blocks with narrow gaps, the chain rounded at top and bottom, no trough). The older field `meter_segmented` (true = "led", false = "bar") is still read                                                          |
| `meter_mode` | what the meter shows bright: "rms" (default: average as bar, faint up to the peak) or "peak" (peak as bar, average as a line in `meter_rms_line`); see [Level meters](Meters.md#look-by-theme) |
| `meter_peak`          | the faint area between average (RMS) and peak: "opacity" (the range color with `meter_peak_opacity`, default) or "colors" (own colors `meter_peak_low` … `meter_peak_clip`)                                                                                                                                                                                                                                                                                                                                             |
| `meter_peak_opacity`  | opacity of that area with `meter_peak = "opacity"` (0.05–1, default 0.35; Light: 0.6)                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `meter_unlit_opacity` | opacity of unlit LEDs, in the range color (0–1, default 0.16)                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `meter_width`         | width of a stereo level meter (px, 6–30, default 10)                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `header`              | dialog title: "line" (text) or "bar" (color bar)                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `frame`               | frame: "box" or "elbow" (color bars, name in the bar)                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `group_frame` | frame around the channel groups: "none" (default) or "elbow", see below |
| `bus_frame_split` | A and B buses in separate group frames (true/false) |
| `hardware_frame_left` | left bar of the hardware group frame (true/false; false: only top and bottom) |
| `virtual_frame_left` | left bar of the virtual group frame (true/false) |
| `bus_frame_left` | left bar of the bus group frame (split: of the A buses; true/false) |
| `bus_b_frame_left` | left bar of the separate B group frame (true/false) |
| `font`                | font: "system" or "condensed" (narrow, bundled)                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `uppercase`           | fixed labels in capitals (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `route_arrow`         | triangle ▶ before the routing buttons A1 … B2 (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `fader_scale`         | dB scale next to the fader (true/false). `false`: no scale, the fader gets wider by its width; the channel width stays                                                                                                                                                                                                                                                                                                                                                                                                  |
| `fader_well`          | sunken frame around the fader (true/false): a recess over the fader's whole width, darker than the channel, shadow on the top and left edge, light edge bottom and right; the fader sits inside it and the scale moves along. Works with every `fader_cap` and with a cap graphic. With the well, `grip` or a cap graphic, bus faders are drawn as wide as those of the input channels                                                                                                                                  |
| `fader_well_width`    | width of the sunken frame in px: 0 = as wide as the input channels' fader (24 px; default), otherwise 12–60. Wider than the fader: the fader area grows, the buttons next to it get narrower (`strip_width` makes up for it)                                                                                                                                                                                                                                                                                            |
| `fader_cap_width`     | width of the fader cap in px with `classic`, `pill`, `grip` and a cap graphic: 0 = the style's default, otherwise 6–60; never wider than the room. With `fader_well` the cap may be wider than the well: it then sticks out on both sides (like a console fader in a narrow slot), and the fader area grows with it                                                                                                                                                                                                     |
| `fader_travel_inset`  | distance of the outermost value marks (cap middle at maximum and minimum) from the ends of the track or well, in px: `"auto"` (default) = as before, the cap stays completely inside the track, so with a tall cap its middle stops short of the outermost marks; 0–60 = the cap's middle always sits on the value and may stick out over the ends of the track and well. The marks then move inwards by half the cap height, and the track/well ends this many px beyond them. Good for cap graphics and `fader_well`. |
| `knob_size`           | diameter of the knobs GATE, COMP, LIM and DELAY in px, 20–48 (default 28). Arc, body, pointer and `[images]` pictures grow with it; the strips stay as wide, the faders get a little shorter.                                                                                                                                                                                                                                                                                                                           |
| `fader_readout`       | dB value below the fader (true/false). `false` leaves the line empty, matching `fader_cap = "round"`, which shows the value in the knob                                                                                                                                                                                                                                                                                                                                                                                 |
| `strip_width`         | width of an input channel (px, 60–200, default 120); the window adapts                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `bus_width`           | width of a bus (px, 60–200, default 120)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `tabs`                | settings tabs: "list" (list, default) or "blocks" (color blocks across the full width, colors `tab_block` and `tab_block_active`, text `text_on_color`)                                                                                                                                                                                                                                                                                                                                                                 |

Sizes are only changed by the fields meant for it: `strip_width` and `bus_width` (the window gets
wider or narrower accordingly when the theme is chosen, unless ↔ is off), `meter_width` and
`fader_scale = false` (fader instead of scale). All other shapes change neither size nor layout.

### Gaps between groups and channels

Also under `[shape]`, in px from 0 to 60; 0 lets the channels touch:

| Field                      | Gap                                             | Default |
|----------------------------|-------------------------------------------------|---------|
| `hardware_spacing`         | after the hardware channels                     | 16      |
| `hardware_channel_spacing` | between hardware channels                       | 8       |
| `virtual_spacing`          | after the virtual channels                      | 16      |
| `virtual_channel_spacing`  | between virtual channels                        | 8       |
| `bus_spacing`              | after the buses (right edge of the window)      | 16      |
| `bus_a_spacing`            | between A buses                                 | 8       |
| `bus_b_spacing`            | between B buses                                 | 8       |
| `bus_ab_spacing`           | between the last A bus and the first B bus      | 8       |

The window width follows them (unless ↔ is off).

### Order of the parts of a channel

`strip_sections` and `bus_sections` under `[shape]` set the order from top to bottom:

| Channel part | `strip_sections` name | Bus part | `bus_sections` name |
|---|---|---|---|
| name, device and format | `header` | name, device and format | `header` |
| meter, fader, buttons beside it, dB value | `fader` | meter, fader, dB value | `fader` |
| EQ, DYN, FX | `functions` | latency line, LIM, DELAY | `knobs` |
| GATE, COMP | `knobs` | UPMIX, M, NET | `buttons` |
| color pad | `color` | | |
| list of programs | `apps` | | |

Parts not listed follow in this order, so a part cannot get lost. The fader part takes the
remaining height; the line below it moves with it. The compact views hide the same parts wherever
they stand.

```toml
[shape]
strip_sections = ["header", "color", "knobs", "functions", "fader"]
bus_sections   = ["header", "buttons", "knobs", "fader"]
```

### Views: `[shape.compact]` and `[shape.ultra]`

The two compact views (↓ in the title bar) can have their own shapes: every `[shape]` field written
under `[shape.compact]` or `[shape.ultra]` applies only in that view, everything else comes from
`[shape]`. Without `[shape.ultra]` the ultra compact view is narrow: channels 84 px, buses 94 px
(meter, scale and fader; wider with a wide `fader_well`). Narrower than that cuts off the fader.

```toml
[shape]
strip_width = 150
[shape.compact]
strip_width = 120
[shape.ultra]
strip_width = 84
bus_width   = 94
virtual_channel_spacing = 2
```

The colors of the level ranges are under `[colors]`: `meter_low` (up to −18 dB), `meter_mid` (up to
−6 dB), `meter_high` (up to 0 dBFS) and `meter_clip` (clipping and clip indicator). They apply to
every style; `gradient` blends smoothly between them. `meter_bg` is the meter's background.

The faint area above the average (peak) is drawn in one of two ways, switched by `meter_peak`
under `[shape]`:

- **`"opacity"`** (default): the range color, made transparent by `meter_peak_opacity`. On a light
  background a low value looks pale; Light therefore uses 0.6.
- **`"colors"`:** fixed colors from `[colors]`: `meter_peak_low`, `meter_peak_mid`,
  `meter_peak_high`, `meter_peak_clip`.

```toml
[shape]
meter_peak = "colors"

[colors]
meter_bg        = "#D0D6DE"
meter_peak_low  = "#6CC48C"
meter_peak_mid  = "#D9B64C"
meter_peak_high = "#E5807A"
meter_peak_clip = "#E5606E"
```

If a theme file changes `panel_deep` or a range color but does not set `meter_bg` or the
`meter_peak_*` colors, they follow: `meter_bg` takes `panel_deep`, each peak color is its range
color at 35 % on `meter_bg`.

Notes on how shapes and colors work together:

- **`button = "filled"`:** a button's border color becomes its fill, so inactive buttons use
  `border` (main window), `panel_border` (dialogs) and `button_border` (M/S), active ones `control`
  or `accent`. JAMMeeter picks the text color itself: `text_on_color` or `text_1`, whichever is more
  readable. The text roles of active buttons (`control_text`, `accent_text`, `mute_text`,
  `solo_text`) therefore apply to `button = "outline"` (and to dialog buttons that are not filled).
- **`button = "glow"`:** a button counts as switched on when its border color is colorful
  (`control`, `accent`, `mute`, `solo` …); it is then filled in that color and glows, with the
  text chosen like for "filled". Gray borders stay unlit buttons on their own background. The
  shading comes from mixing the theme colors with white and black, so it fits light and dark
  themes.
- **`frame = "elbow"`:** the frames use `frame_input`, `frame_bus` and `frame_dialog`. The channel
  name in the bar is drawn in `text_on_color`; the colors should match it (dark text on light bars
  or vice versa).
- **`tabs = "blocks"`:** the tabs use `tab_block`, the selected one `tab_block_active`; their text
  is drawn in `text_on_color`.
- **`group_frame = "elbow"`:** a frame around each group of channels like the channels' elbow frame:
  a top bar with the group name and its "+" buttons, a left and a bottom bar, in `frame_hardware`,
  `frame_virtual`, `frame_bus_a` (all buses, or the A buses with `bus_frame_split = true`) and
  `frame_bus_b`. `hardware_frame_left`, `virtual_frame_left`, `bus_frame_left` and
  `bus_b_frame_left = false` drop a frame's left bar (only top and bottom). With
  `bus_frame_split = true`, `bus_ab_spacing = 0` and `bus_b_frame_left = false` the B frame continues
  the A frame seamlessly; with a left bar and a gap the two stand apart. The window gets 22 px
  taller so the faders keep their length. Starship Console uses it.

```toml
[shape]
group_frame      = "elbow"
bus_frame_split  = true
bus_ab_spacing   = 0
bus_b_frame_left = false
```

### Graphics: the `[images]` section

Knobs and fader caps can be your own pictures (SVG). The paths are relative to the theme file;
an entry replaces the drawn part, whatever `[shape]` says:

```toml
[images]
knob_back     = "my-theme/knob-back.svg"      # stands still under the knob (scale, shadow, rim)
knob_back_lit = "my-theme/knob-back-lit.svg"  # lit version of knob_back, up to the value (LED ring)
knob          = "my-theme/knob.svg"           # turned with the value
fader_cap     = "my-theme/fader-cap.svg"      # the fader cap
```

| Field           | Drawn                                                                                                                                                                                                                                                                                                                                                                             |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `knob`          | square, 28 × 28 px on screen (`knob_size`); turned around its middle: drawn pointing up = middle of the range, the range runs from −135° to +135°. Dimmed when the effect is off.                                                                                                                                                                                                 |
| `knob_back`     | square like `knob`, below it, not turned. Light and shadow belong here, so they stay in place while the knob turns.                                                                                                                                                                                                                                                               |
| `knob_back_lit` | the lit version of `knob_back`: same size and position, e.g. with the LEDs of a ring switched on. It is shown only in the pie slice from the start of the range (−135°) up to the current value, on top of `knob_back`; knobs that run from the middle (± values) light from the top. Dimmed while the effect is off, like the knob. Needs a `viewBox` (or `width` and `height`). |
| `fader_cap`     | as wide as the fader (at most 34 px), the height from the SVG's aspect ratio (8–60 px); its middle sits on the value. The groove is drawn as with `grip`, in `fader_slot`.                                                                                                                                                                                                        |

Draw them larger (e.g. 100 × 100) — they are scaled down sharply. A missing or unreadable file is
reported under **USER THEMES** with its line, and the drawn shape stays. The colors of the
pictures are their own: they do not follow `[colors]`. The example theme **Vintage Console** shows
an LED ring with `knob_back` and `knob_back_lit` (and `knob_size = 45`); `knob-back-lit-blue.svg` in
its folder is the same ring in blue, for `knob_back_lit` instead of the orange one. EXPORT writes the `[images]` entries of the
current theme (without them, commented examples); the SVG files themselves stay where they are.

### Buttons: the `[buttons_target]`, `[buttons_control]` and `[buttons_function]` sections

The buttons of the channels come in three groups, each with its own section:

| Section              | Buttons                                                              |
| -------------------- | -------------------------------------------------------------------- |
| `[buttons_target]`   | the routing buttons A1 … B… beside the fader                         |
| `[buttons_control]`  | M, S and SYNC beside the fader; UPMIX, NET and M below the bus knobs |
| `[buttons_function]` | EQ, DYN and FX above the knobs                                       |

Everything is optional; without an entry the button looks as in `base`:

```toml
[buttons_target]
align          = "left"                  # text: "left", "center" (default), "right"
font_size      = 11                      # px, 6–20
text_active    = "#FFFFFF"               # text color when on
text_inactive  = "#9A9A9A"               # text color when off
text_hover     = "#FFD060"               # text color when off and under the mouse
image_active   = "my-theme/route-on.svg"     # picture when on
image_inactive = "my-theme/route-off.svg"    # picture when off
image_hover    = "my-theme/route-hover.svg"  # picture when off and under the mouse
height         = "auto"                  # "auto" or px 10–80
text_area      = [4, 2, 32, 16]          # where the text sits, in the picture's coordinates
width          = 40                      # button width in px, 10–200
position       = "right"                 # "left", "center" (default), "right"
spacing        = 2                       # gap between the buttons in px, 0–20

[buttons_target.replace]                 # other captions
"A{n}" = "> Out{n}"                      # every A bus: A1 → "> Out1", A2 → "> Out2" …
A2 = "Phones"                            # an exact entry wins over a pattern
B2 = ""                                  # "" = no text
```

- The pictures (SVG, relative to the theme file) are stretched to the size of the button; the text
  lies on top. With a picture the button draws no background, border or shadow of its own.
- A missing variant falls back: `image_hover` → `image_inactive`; if only one of `image_active`
  and `image_inactive` exists, it is used for both states.
- A button that is on keeps its active text color and picture under the mouse.
- **Text inside the picture:** if a picture has an element with `id="label"` (usually a
  `<text>`), the button's caption is written into it, e.g.
  `<text id="label" x="20" y="14" text-anchor="middle" font-size="9" fill="#EEE">A1</text>`.
  Font, size, color and position then come from the SVG; `align`, `font_size` and `text_*` only
  apply to buttons without such a picture. Fonts: everything installed on the system, the bundled
  `Antonio` (the condensed theme font), and every font file (`.ttf`, `.otf`, `.ttc`) lying in the
  same folder as the button pictures, e.g. `my-theme/MyFont.ttf` → `font-family="My Font"` (the
  family name stored in the file). The text is turned into outlines when the theme loads, so the
  font does not have to be installed. Generic names (`sans-serif`, `serif`, `monospace`) become an
  installed font. Mind the license of a font you pass on with a theme.
- `height`: `"auto"` makes the button as high as its picture at the button's width (the picture
  keeps its aspect ratio; measured on `image_inactive`), a number sets the height in px. Without
  it the buttons keep their normal height (22 px, EQ/DYN/FX 19 px).
- `width`: the button's width in px. Without it a button takes its whole room: the button column
  beside the fader, or its share of a row (EQ/DYN/FX, UPMIX/NET/M). If the room is narrower, the
  button shrinks to fit. `position` places a narrower button in its room: `"left"`, `"center"`
  (default) or `"right"` (`align` places the text inside the button). With `height = "auto"` the
  height follows this width.
- `spacing`: the gap between neighbouring buttons of the group in px (0 = touching): between the
  routing buttons (default 4), between M and S and between UPMIX, NET and M of a bus (4), between
  EQ, DYN and FX (8). The larger gaps between the groups in the button column stay.
- `text_area = [x, y, width, height]`: the part of the picture the caption is placed in, in the
  picture's own coordinates (its `viewBox`); it scales with the picture. Without it the whole
  button is used.
- `[buttons_….replace]`: replaces captions, key = the caption shown normally (`A1` … `B8`, `M`,
  `S`, `SYNC`, `UPMIX`, `NET`, `EQ`, `DYN`, `FX`), value = the new text, `""` hides it. The new text
  is shown exactly as written, also in themes with capital captions.
  - A key with `{n}` is a pattern for every number: `"A{n}"` matches A1, A2 … A8 (not A or AX),
    `{n}` in the value is the number: `"B{n}" = "Mic {n}"`. Keys with braces need quotes in TOML.
  - `{text}` in any value is the original caption: `"B{n}" = "▶ {text}"` → "▶ B1".
  - An exact key (`A2`) wins over a pattern.
- EXPORT writes the three sections (unset fields as commented examples).

### Errors

Errors are shown in the file's tile, with the line number, and in the console:

- **Unknown color role** (typo): the line is skipped, with a suggestion ("did you mean "accent"?").
- **Invalid color** (not `#RRGGBB`/`#RRGGBBAA`): the role keeps the color from `base`.
- **Unknown `base`:** Dark Amber applies.
- **Invalid shape field** (typo, wrong value, number out of range): the message names the allowed
  values; the value from `base` applies.

The theme stays selectable despite these errors. Only a file with a TOML syntax error (e.g. a
missing `]` or `"`) is "not readable" and cannot be selected. If the chosen user theme is missing
at start or unreadable, JAMMeeter starts in Dark Amber.

Your own themes are not checked for contrast.

### All color roles

Two surface families: the **main window** (channels, buses, title bar; accent `control`) and the
**dialogs** (EQ, DYN, FX, upmix, settings, profile menu; accent `accent`). An exported file contains
all roles with their current values.

**Main window**

- `rack_bg` – background of the window and the top bar.
- `strip_bg` – background of a channel / bus.
- `surface` – fields, buttons, tooltips in the main window.
- `surface_hover` – hover / pressed in the main window.
- `border` – borders in the main window.
- `border_soft` – soft border (tooltips of the group headers).
- `text_1` – values, names.
- `text_2` – labels.
- `text_3` – secondary information.
- `text_dim` – muted (missing device, notes in the channel header).
- `text_disabled` – not available.
- `field_off_bg` – fixed, non-selectable field (device of a virtual channel): background, text.
- `field_off_text`
- `control` – accent of the controls: routing A1…B2, knobs, color pad, bus short names, fill of the fader with `fader_cap = "track"`.
- `control_glow` – muted background of an active control button.
- `control_text` – text of an active control button (routing A1 …, EQ/DYN/FX, title bar buttons).
- `alert` – warning in the channel (no link, confirm removal).
- `ok` – positive / fine (additional delay > 0).
- `logo` – logo and lettering (title bar, About); brand color orange.

**Controls**

- `knob_body` – knob body.
- `knob_track` – knob track and rim.
- `knob_accent` – knob arc (active); with `knob = "dome"` the notch.
- `knob_label` – knob label, scale label, arc when bypassed.
- `knob_hover` – hover background of the knob label.
- `fader_slot` – fader slot (with `fader_cap = "track"` the unfilled track).
- `fader_cap` – fader cap.
- `fader_border` – fader border.
- `scale_zero` – scale: 0 dB label.
- `scale_tick` – scale: ticks.
- `pad_bg` – background of the color pad.
- `button_bg` – M/S button off: background, text, border.
- `button_text`
- `button_border`
- `mute` – M on.
- `solo` – S on.
- `mute_text`, `solo_text` – text on an active M / S.
- `text_on_color` – text on color blocks (elbow frames, tab blocks, filled buttons).

**Dialogs**

- `panel_deep` – deepest background (graphs, meter trough).
- `panel_side` – sidebar (settings).
- `panel_bg` – background of the dialogs.
- `panel_surface` – fields and buttons in dialogs.
- `panel_hover` – hover in dialogs.
- `panel_border` – borders in dialogs.
- `panel_text_1`
- `panel_text_2`
- `panel_text_3`
- `accent` – main accent: active function, focus, main buttons.
- `accent_glow` – muted background of an active accent button.
- `accent_text` – text of an active accent button (SYNC, UPMIX, switches in the dialogs, the selected
  settings tab).
- `error` – error.
- `danger` – dangerous action, plugin error.
- `warn` – note.
- `scrim` – dimming behind dialogs.
- `frame_input`, `frame_bus`, `frame_dialog` – frame bars (`frame = "elbow"`) of input channels,
  buses and dialogs; text on them in `text_on_color`.
- `frame_hardware`, `frame_virtual`, `frame_bus_a`, `frame_bus_b` – group frames
  (`group_frame = "elbow"`) around the hardware channels, the virtual channels, the buses (with
  `bus_frame_split`: the A buses) and the B buses; text on them in `text_on_color`. Not set in a
  theme file: they follow `frame_input` and `frame_bus`.
- `strip_frame_hardware`, `strip_frame_virtual`, `strip_frame_bus_a`, `strip_frame_bus_b` – the
  elbow frame of each channel by kind (hardware, virtual, A bus, B bus); not set in a theme file:
  `frame_input` and `frame_bus`.
- `tab_block`, `tab_block_active` – settings tabs as color blocks (`tabs = "blocks"`), the
  selected one; text on them in `text_on_color`.

**Meters and graphs**

- `meter_low`
- `meter_mid`
- `meter_high`
- `meter_clip`
- `meter_bg` – background of the level meters.
- `meter_peak_low`, `meter_peak_mid`, `meter_peak_high`, `meter_peak_clip` – the area between
  average and peak with `meter_peak = "colors"`.
- `meter_hold`, `meter_rms_line` – level meter: line of the held peak, and the RMS line with
  `meter_mode = "peak"`. Not set in a theme file: `meter_hold` is `ink` at 85 % on `meter_bg`.
- `ink` – base color for grids, ticks, axes, peak hold (used with alpha): white in dark themes,
  black in light ones.
- `graph_ref` – reference curve (spectrum before the EQ, input histogram).

**iced's own widgets (lists, scrollbars, togglers)**

- `base_bg`
- `base_text`
- `base_success`
- `base_warning`
- `base_danger`
