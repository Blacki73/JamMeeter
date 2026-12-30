<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Level meters

**English** | [Deutsch](de/Pegelanzeige.md)

Every channel (strip) and every output (bus) has a level meter to the left of its fader. It shows
how loud the signal is right now and whether it clips.

## Layout

```
   ┌──┬──┐  ◄── clip indicator (red strip = it has clipped)
   │  │  │
   │  │  │      area above 0: always stays empty
 0 ┼──┼──┼  ◄── 0 dBFS – digitally it cannot get louder
   │──│  │  ◄── white line: highest peak of the last seconds (peak hold)
   │▒▒│  │
   │▒▒│▒▒│  ◄── faint area: peaks
   │▒▒│▒▒│
   │██│██│  ◄── bright area: average (RMS)
   │██│██│
   └──┴──┘
    L   R      left and right channel
```

The meter consists of two narrow LED chains: the left stereo channel on the left, the right one on
the right. Unlit LEDs are visible dimmed; without a signal none is lit. Style, width and colors of
the meter are set by the theme (e.g. bars, gradient, LEDs in a frame; see
[Themes](Themes.md#shapes-the-shape-section)). Mono channels also show two (identical) bars.

**Surround** (channel format with more than two channels, see
[Channel format and surround](Channels.md#channel-format-and-surround)): one thin bar per channel,
in the order of the format, so for 5.1: FL FR FC LFE RL RR. The meter gets a little wider for this;
the channel itself keeps its width. Clip strip and scale apply to all bars together. For outputs,
the speaker picture in the [Upmix window](Channels.md#upmix-window) also shows how loud each
speaker is.

## Bright and faint – two measurements of the same signal

Music and speech fluctuate very quickly: a drum hit or a "p" in speech is very loud for an
instant, and quieter in between. The meter therefore shows two values on top of each other.

| Area | Meaning | Use |
|---|---|---|
| **Bright** | **Average (RMS).** How loud the signal is on average – roughly the perceived loudness. Moves calmly. | balancing the volume of the channels |
| **Faint** (above it) | **Peak.** The loudest single moment in the same short time span. Peaks are always higher than the average. | avoiding clipping |
| **Small colored line** | top edge of the peak | like the faint area |
| **White line** | **Peak hold.** The highest peak stays for 1.5 seconds and then sinks slowly. | seeing how high it last went, even if you looked away briefly |

Comparison: on a car trip, the bright bar would be the average speed, the faint area the top speed.

**The gap between bright and faint** shows how much the signal fluctuates:

- Speech and music: about 10–20 dB – normal.
- Both almost the same height: the signal is heavily compressed (e.g. radio, commercials) or a
  steady tone.

## Colors

The color depends only on the height, not on the type of measurement. The bright and faint areas
use the same colors.

| Color | Level | Meaning |
|---|---|---|
| Green | below −18 dBFS | normal working range |
| Yellow | −18 to −6 dBFS | loud |
| Red | above −6 dBFS | very loud, close to clipping |

These are the colors of the built-in themes (Starship Console: lavender, orange, red); your own themes can choose others (see
[Look by theme](#look-by-theme)).

## Reading the scale

The numbers between level meter and fader apply to **both**: to the position of the fader and to
the level. A deflection up to the mark "20" below 0 means −20 dBFS.

- **0** is the ceiling. There is nothing above 0 dBFS digitally – beyond it the signal distorts.
- The area **above 0** (up to +12) belongs to the fader only: it lets you raise a quiet signal. The
  level meter always stays empty there.
- The scale is not linear: the area around 0 is stretched, the quiet areas (−30 to −60) are
  compressed. So the important range can be read more precisely.

## Clip indicator

The short strip at the very top turns **red** as soon as a peak reaches −0.3 dBFS – practically the
ceiling. It stays red even if the signal gets quieter afterwards, so that a brief overload is not
missed.

On the **buses**, it turns red only **above 0 dBFS**: their meter measures behind the limiter, and
a limiter set to 0 dB lets peaks up to exactly 0 dBFS through without anything clipping.

- **Click** on the level meter: resets this channel's clip indicator.
- **Alt + click**: resets the clip indicators of all channels.

## Where it measures

| Meter | Measured signal |
|---|---|
| Input channel (System, Music, Chat, microphone …) | Output of the channel – after gate, compressor, EQ and fader. Pulling the fader down or muting also lowers the meter. |
| Output (A1, A2, B1, B2 …) | The finished signal after the limiter – what arrives at the device or the virtual microphone. |

## Look by theme

How the meter looks is set by the theme (field `meter_style`, see
[Themes](Themes.md#shapes-the-shape-section)). The meaning is the same for all styles:

| Style | Look |
|---|---|
| LED chain | small segments, unlit ones visible dimmed (default of the built-in themes except Starship Console) |
| LEDs in a frame | larger LEDs in a dark, rounded trough (e.g. Voicemeeter Style) |
| Round LEDs | round dots as wide as the bar, with small gaps (e.g. Midnight Studio, Tube Amp) |
| Bar | continuous bar; hardware inputs still show LEDs |
| Gradient | bar with a smooth transition from green through yellow to red, in the theme's three meter colors (e.g. Arctic Light, Neon Night) |
| Line | only a bright line at the level |
| Blocks | large blocks with narrow gaps, the chain rounded at top and bottom (Starship Console) |

A theme can also change the width of the meter (`meter_width`) and the colors of the three level
ranges and of the clip indicator (`meter_low`, `meter_mid`, `meter_high`, `meter_clip`), the
background (`meter_bg`) and how strong the faint peak area is (its opacity or own colors, see
[Themes](Themes.md#shapes-the-shape-section)). The boundaries −18 and −6 dBFS always stay the same.

What is drawn bright can be switched with `meter_mode`:

- **`"rms"`** (default): the bright bar is the average (RMS), the faint area above it reaches up to
  the peak, the thin line is the held peak.
- **`"peak"`:** the bright bar is the peak level, the average is a 2-pixel line (color
  `meter_rms_line`), the held peak stays a thin line (color `meter_hold`).

```toml
[shape]
meter_mode = "peak"
[colors]
meter_rms_line = "#00E0FF"
meter_hold     = "#FFFFFF"
```

## In practice

- **Balancing channels:** set the faders so that the *bright* areas of the channels stand as high
  relative to each other as you want to hear them.
- **Avoiding clipping:** the *faint* peaks should stay below 0, ideally with some headroom (the
  yellow area is fine). If the clip indicator lights up, pull the channel's fader back a little.
- **No deflection** although something is playing: check whether the channel is muted (M) and
  whether the application really outputs to this channel.

## Technical details

| Value | Setting |
|---|---|
| Update | 30 times per second |
| Peak | rises immediately, falls at 40 dB/s |
| Average (RMS) | power averaged over about 120 ms, falls at about 36 dB/s after silence |
| Peak hold | held for 1.5 s, then falls at 12 dB/s |
| Clip threshold | −0.3 dBFS (buses: above 0 dBFS), stays until reset |
| Display range | −60 to 0 dBFS |

*dBFS* (decibels relative to full scale): 0 dBFS is the largest value a digital signal can take;
all levels below it are negative.
