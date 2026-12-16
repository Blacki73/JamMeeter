<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# MIDI control

**English** | [Deutsch](de/Midi.md)

Faders, knobs, buttons and pads of a MIDI controller can move the mixer. You link them in
**learn mode**: click a control in JAMMeeter, move a control on your device, done. Any device
that sends control changes (CC) or notes works; nothing is preset for particular models.

## Requirements

- The controller is plugged in and appears in PipeWire. WirePlumber does this by itself: all
  USB MIDI devices hang off one node called **Midi-Bridge**. `pw-link -o | grep Midi-Bridge`
  shows them, e.g. `Midi-Bridge:Oxygen Pro 49: USB MIDI (capture)`.
- MIDI is switched on. It is **off by default**: switch it on under ⚙ → **MIDI** (switch at the
  top right); only then does the **MIDI** button appear in the title bar. The switch applies to
  **all profiles**.
- JAMMeeter connects every MIDI port of every device by itself, also when a device is plugged in
  later. Ignored: "Midi Through" (an echo of other programs, not a device) and JAMMeeter's own ports.

The links belong to the **profile**: another profile can link the same controller differently.
MIDI also works while the window is hidden in the tray.

## Learning

1. Click **MIDI** in the title bar (only shown while MIDI is on). The button lights up. Every
   control that can be learned gets a frame, and clicks no longer change values.
2. Click a control in the mixer, e.g. a fader. Its frame blinks.
3. Move a fader or knob, or press a button or pad, on the device. The control gets a **badge**
   with the message, e.g. **CC 7**, and stops blinking.
4. Learn more controls the same way, then click **MIDI** again or press **Esc**.

More in learn mode:

- **Click the blinking control again:** cancels waiting. **Esc** does the same; a second Esc ends
  learn mode.
- **Right click** on a control with a badge: removes its links.
- **Mouse over a badge:** message, device and mode of every link of the control.
- Releasing a key or pad (note off) does not learn anything; a press or a moved control does.

The badge names the message: **CC 7** = control change 7, **N 36** = note 36. A channel other
than 1 follows after a slash: **N 36/10** = note 36 on MIDI channel 10 (where many pads send).
On small buttons the badge fills the button and drops spaces (**N36/10**); **+1** means one more
link on the same control.

- One device control moves exactly one mixer control: learning the same knob again moves the link
  to the new control.
- One mixer control can have several device controls (e.g. a fader and a pad).

## What can be learned

| Where | Control | Device control |
|---|---|---|
| Input channel | Fader | fader or knob |
| | A1 … B… (routing), **M**, **S**, **SYNC** | button or pad |
| | **EQ**, **DYN** (gate and compressor together), **FX** (own plugins, on = not bypassed) | button or pad |
| | **GATE**, **COMP**: knob and caption together = threshold | knob |
| Bus | Fader | fader or knob |
| | **M** | button or pad |
| | **LIM**: knob and caption together = threshold (ceiling) | knob |
| | **DELAY** (A buses) | knob |

Links to switch GATE, COMP or LIM on/off that were learned with an older version keep working;
new ones can no longer be learned.

Not yet: the controls inside the EQ, DYN, FX and upmix windows, parameters of your own plugins,
profile switching.

## Modes

Faders and knobs always work **absolutely**: the device position (0–127) becomes the value. A
fader follows the same curve as the on-screen fader: all the way down is off, just above it
−72 dB, all the way up +12 dB.

Buttons have a mode, chosen under ⚙ → **MIDI**:

| Mode | Behaviour |
|---|---|
| **Toggle** (default) | Each press switches on or off: a note, or a CC that rises past the middle (64). |
| **Momentary** | On while held: note on/off, or CC at or above 64 / below 64. |
| **Absolute** | Follows a CC: from 64 on, below 64 off (a note: like Momentary). For switches that send their position. |

## Soft takeover

Faders without a motor usually stand somewhere else than the value in the mixer, e.g. after a
profile switch. With **Soft takeover** (on by default) the mixer does not jump to the device
position at the first touch. The control only takes over once the device fader or knob reaches
or passes the current value; until then nothing changes. Switched off, the value jumps at once.

## The MIDI page (⚙)

- **Switch at the top right:** MIDI on or off (off by default). Off, JAMMeeter listens to no
  device; the links are kept.
- **DEVICES:** the connected device ports. A device with several ports appears several times, e.g.
  the Oxygen Pro 49 as "USB MIDI", "MIDI DIN", "Mackie/HUI" and "Editor".
- **Soft takeover:** see above; per profile.
- **LINKS IN THIS PROFILE:** one line per link: message, control (channel or bus name · control),
  device, mode, **×** removes it.
  - **Device:** a link only reacts to the device it was learned on. **Any device** makes the same
    message of any device trigger it. "Device not connected" means the device is unplugged; the
    link stays and works again when it comes back.
  - **Mode:** only for buttons, see above.
  - **REMOVE ALL** asks once more and then removes every link of the profile.

A red dot on the tab means a MIDI message (e.g. the input could not be started).

## Tips

- **The device does not appear:** check `pw-link -o` for `Midi-Bridge`. If it is missing,
  WirePlumber does not see the device; replug it or restart WirePlumber
  (`systemctl --user restart wireplumber`).
- **Several ports:** controllers often send faders and knobs on one port and DAW control
  (Mackie/HUI) on another. After learning, the device column under ⚙ → MIDI shows which port a
  control came from. If a
  controller has a DAW mode, its controls may send other messages there.
- **Endless knobs (encoders)** that send relative steps instead of a position do not work properly
  yet. Many controllers can switch them to absolute values in their own settings.
- **No feedback to the device:** LEDs, motor faders and displays of the controller do not follow
  the mixer.
