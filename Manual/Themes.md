<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Themes (color schemes)

**English** | [Deutsch](de/Themes.md)

Under **⚙ → Themes** you choose the color scheme of the whole app. Each tile shows the theme in its
own colors; a click switches at once. The choice applies to all profiles and is kept after a
restart (`~/.config/jammeeter/window.json`, field `theme`).

## Built-in themes

| Theme | Id | Description |
|---|---|---|
| Dark Amber | `dark-amber` | default: dark, amber accent, blue controls |
| Dark Blue | `dark-blue` | dark, blue accent, turquoise controls |
| Graphite Green | `graphite-green` | neutral gray, green accent, sand-colored controls |
| Light | `light` | bright, for bright surroundings |
| High Contrast | `high-contrast` | black/white with strong borders, for poor visibility |
| Starship Console | `starship-console` | starship console: dark gray background, colored frame bars around channels and dialogs, pill buttons, knobs as bars, level meters as a chain of blocks, settings tabs as color blocks, condensed font in capitals |
| Studio | `studio` | bright studio desk: cream surfaces, raised dome knobs, fader caps with grip ridges, glowing pill buttons (routing green, accent orange), level meters in a dark trough |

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
A1 … B2, LEDs in a frame, wider meters and channels and rounded corners. The layout stays that of
JAMMeeter: a theme changes colors and shapes, not the layout.

[`themes/starship-console.toml`](themes/starship-console.toml) is the built-in theme Starship
Console as a complete user file ("Starship Console (eigen)", own), with all colors and shapes, every
field commented. It is a starting point for your own console variants.

Four more show other level meter styles (`meter_style`, see [Level meters](Meters.md#look-by-theme)):

| File | Name | Look | Meter |
|---|---|---|---|
| [`themes/midnight-studio.toml`](themes/midnight-studio.toml) | Midnight Studio | night blue, cool blue controls, ring knobs, pill fader knob | round LEDs (`led_round`) |
| [`themes/tube-amp.toml`](themes/tube-amp.toml) | Tube Amp | warm brown like a tube amplifier, amber controls, cream text | round LEDs (`led_round`) |
| [`themes/arctic-light.toml`](themes/arctic-light.toml) | Arctic Light | light and cool, ice blue controls, dark meter trough | gradient green → yellow → red (`gradient`) |
| [`themes/neon-night.toml`](themes/neon-night.toml) | Neon Night | synthwave violet, magenta controls, cyan accent, pill buttons, fader filled up to the value | gradient cyan → violet → magenta (`gradient`) |

[`themes/vintage-console.toml`](themes/vintage-console.toml) (Vintage Console) shows graphics
(`[images]`, see below): dark wood brown with chrome knobs and chrome fader caps drawn as SVG
files in [`themes/vintage-console/`](themes/vintage-console/), glowing orange buttons.

**All of them are already in the theme folder:** JAMMeeter puts them into `~/.config/jammeeter/themes/` at
first start, so they show up under **USER THEMES** right away; examples added in a later version
arrive with the next start. Each only once: an edited file is
never overwritten, a deleted one does not come back (the list is kept in the hidden file `.bundled`
in the folder). To get them back, delete `.bundled` and restart JAMMeeter; existing files with the
same name stay untouched.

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

| Field | Meaning |
|---|---|
| `radius_small` | buttons, fields, routing (px, 0–40) |
| `radius_mid` | fields in the channel header, tooltips, tabs (px, 0–40) |
| `radius_large` | channel and bus box, profile menu (px, 0–40) |
| `radius_dialog` | dialogs (px, 0–40) |
| `border` | border width (px, 0–4) |
| `button` | "outline" (border), "filled" (colored area, the border color becomes the fill) or "glow" (raised: light-to-dark gradient and a small shadow; switched on, filled in its color with a colored glow) |
| `pill` | buttons fully rounded (true/false) |
| `knob` | knobs: "arc", "bar", "ring" (full ring with a dot; colored as soon as it is turned) or "dome" (raised dome in `knob_body` with a notch in `knob_accent`) |
| `fader_cap` | fader: "classic", "pill", "round" (wide track, round knob with the dB value) or "track" (wide track rounded at top and bottom, filled in `control` from the bottom up to the value; the top rounding of the fill is the knob) or "grip" (narrow groove in `fader_slot`, raised cap in `fader_cap` with grip ridges) |
| `meter_style` | level meter: "bar" (continuous bar; hardware inputs still show LEDs), "led" (LED chain, default), "led_framed" (larger LEDs in a dark, rounded frame), "led_round" (LEDs with round corners), "gradient" (bar with a smooth color gradient), "line" (only a bright line at the level), "blocks" (large blocks with narrow gaps, the chain rounded at top and bottom, no trough). The older field `meter_segmented` (true = "led", false = "bar") is still read |
| `meter_width` | width of a stereo level meter (px, 6–30, default 10) |
| `header` | dialog title: "line" (text) or "bar" (color bar) |
| `frame` | frame: "box" or "elbow" (color bars, name in the bar) |
| `font` | font: "system" or "condensed" (narrow, bundled) |
| `uppercase` | fixed labels in capitals (true/false) |
| `route_arrow` | triangle ▶ before the routing buttons A1 … B2 (true/false) |
| `fader_scale` | dB scale next to the fader (true/false). `false`: no scale, the fader gets wider by its width; the channel width stays |
| `fader_well` | sunken frame around the fader (true/false): a recess over the fader's whole width, darker than the channel, shadow on the top and left edge, light edge bottom and right; the fader sits inside it and the scale moves along. Works with every `fader_cap` and with a cap graphic. With the well, `grip` or a cap graphic, bus faders are drawn as wide as those of the input channels |
| `fader_well_width` | width of the sunken frame in px: 0 = as wide as the input channels' fader (24 px; default), otherwise 12–60. Wider than the fader: the fader area grows, the buttons next to it get narrower (`strip_width` makes up for it) |
| `fader_cap_width` | width of the fader cap in px with `classic`, `pill`, `grip` and a cap graphic: 0 = the style's default, otherwise 6–60; never wider than the room (inside the well: its width minus 8 px) |
| `fader_readout` | dB value below the fader (true/false). `false` leaves the line empty, matching `fader_cap = "round"`, which shows the value in the knob |
| `strip_width` | width of an input channel (px, 100–200, default 120); the window adapts |
| `bus_width` | width of a bus (px, 100–200, default 120) |
| `tabs` | settings tabs: "list" (list, default) or "blocks" (color blocks across the full width, colors `tab_block` and `tab_block_active`, text `text_on_color`) |

Sizes are only changed by the fields meant for it: `strip_width` and `bus_width` (the window gets
wider or narrower accordingly when the theme is chosen, unless ↔ is off), `meter_width` and
`fader_scale = false` (fader instead of scale). All other shapes change neither size nor layout.

The colors of the level ranges are under `[colors]`: `meter_low` (up to −18 dB), `meter_mid` (up to
−6 dB), `meter_high` (up to 0 dBFS) and `meter_clip` (clipping and clip indicator). They apply to
every style; `gradient` blends smoothly between them.

Notes on how shapes and colors work together:

- **`button = "filled"`:** a button's border color becomes its fill, so inactive buttons use
  `border` (main window), `panel_border` (dialogs) and `button_border` (M/S), active ones `control`
  or `accent`. JAMMeeter picks the text color itself: `text_on_color` or `text_1`, whichever is more
  readable.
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

### Graphics: the `[images]` section

Knobs and fader caps can be your own pictures (SVG). The paths are relative to the theme file;
an entry replaces the drawn part, whatever `[shape]` says:

```toml
[images]
knob_back = "my-theme/knob-back.svg"  # stands still under the knob (scale, shadow, rim)
knob      = "my-theme/knob.svg"       # turned with the value
fader_cap = "my-theme/fader-cap.svg"  # the fader cap
```

| Field | Drawn |
|---|---|
| `knob` | square, 28 × 28 px on screen; turned around its middle: drawn pointing up = middle of the range, the range runs from −135° to +135°. Dimmed when the effect is off. |
| `knob_back` | square like `knob`, below it, not turned. Light and shadow belong here, so they stay in place while the knob turns. |
| `fader_cap` | as wide as the fader (at most 34 px), the height from the SVG's aspect ratio (8–60 px); its middle sits on the value. The groove is drawn as with `grip`, in `fader_slot`. |

Draw them larger (e.g. 100 × 100) — they are scaled down sharply. A missing or unreadable file is
reported under **USER THEMES** with its line, and the drawn shape stays. The colors of the
pictures are their own: they do not follow `[colors]`. EXPORT writes the `[images]` entries of the
current theme (without them, commented examples); the SVG files themselves stay where they are.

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
- `text_on_color` – text on `mute` / `solo`.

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
- `error` – error.
- `danger` – dangerous action, plugin error.
- `warn` – note.
- `scrim` – dimming behind dialogs.
- `frame_input`, `frame_bus`, `frame_dialog` – frame bars (`frame = "elbow"`) of input channels,
  buses and dialogs; text on them in `text_on_color`.
- `tab_block`, `tab_block_active` – settings tabs as color blocks (`tabs = "blocks"`), the
  selected one; text on them in `text_on_color`.

**Meters and graphs**

- `meter_low`
- `meter_mid`
- `meter_high`
- `meter_clip`
- `ink` – base color for grids, ticks, axes, peak hold (used with alpha): white in dark themes,
  black in light ones.
- `graph_ref` – reference curve (spectrum before the EQ, input histogram).

**iced's own widgets (lists, scrollbars, togglers)**

- `base_bg`
- `base_text`
- `base_success`
- `base_warning`
- `base_danger`
