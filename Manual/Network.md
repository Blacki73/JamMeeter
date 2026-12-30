<img src="../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Network audio (VBAN)

**English** | [Deutsch](de/Netzwerk.md)

JAMMeeter can **send** and **receive** sound over the local network. For this it uses VBAN, the
network protocol of Voicemeeter. The other end can be a second computer running JAMMeeter, a
Windows computer running Voicemeeter, or another VBAN program.

The feature is **off by default**. As long as it is off, JAMMeeter opens no network port and loads
nothing.

> **Only for your own network.** VBAN is unencrypted and has no authentication. Anyone on the same
> network can listen to what is sent and send to an open receiver. VBAN should not run over the
> internet.

## Switching it on

**⚙** (title bar) opens the settings. On the left are the pages, among them **Audio** and
**Network (VBAN)**; a right click on **NET** in a bus opens the network page directly. Next to the
tab it says **ON** while network audio is on, and a red dot marks an open message.

- The switch at the top right turns network audio on or off.
- The switch applies to **all profiles**.
- The senders and receivers themselves belong to the **profile**. Another profile can have other
  destinations.

## Sending

Every output (A1, A2 …, B1 …) can send to the network in addition to its device.

1. **+ SEND** creates a sender.
2. Choose the bus on the left.
3. Enter the **stream name**. The other end finds the stream under this name (Voicemeeter:
   "Stream Name").
   - 1–16 characters, ASCII only (no umlauts).
   - The default is `JAM-<bus>`, e.g. `JAM-A1` (`LM-<bus>` until version 0.13.1; existing senders keep their name).
4. Enter the **IP address** of the target computer, e.g. `192.168.1.20`.
   - Host names do not work, only addresses.
   - A broadcast address such as `192.168.1.255` sends to all computers on the network.
5. **Port**: the default is 6980, the usual VBAN port.

JAMMeeter only takes over text fields with **Enter**. Until then the field is outlined in amber and
"Enter applies" is shown next to it. Lists and checkboxes take effect at once.

More settings:

| Setting | Meaning |
|---|---|
| Format (16 bit, 24 bit, 32 float) | Resolution on the network. 16 bit needs half the data and is enough for listening; 24 bit for recordings. After a change, a PipeWire receiver on the other end has to restart once, unless **Catch format changes** is on there (see [Receiving](#receiving)). |
| on | sender on/off without deleting it |
| × | delete the sender |

The stream has the bus's channel format (stereo, 5.1 …) and runs at 48 kHz.

The state is shown on the right:

| Display | Meaning |
|---|---|
| sending | The sender is running. |
| needs an address | The IP address is still missing. |
| off | The sender or network audio is switched off. |
| not running | The sender should be running but could not be loaded (message at the top of the section). |

### NET button on a bus

While network audio is switched on, a bus with a sender shows the button **NET** in its own line
at the bottom, below **UPMIX** and **M** (the other buses keep that line free, so all faders stay
level):

- **Amber:** the bus is sending right now.
- **Gray:** the senders are off or an address is missing.
- **Click:** all senders of this bus on or off.
- **Right click:** opens the settings.
- The tooltip shows the destinations (stream name → address:port).

Buses without a sender have no NET button; with network audio switched off no bus shows one.

## Receiving

Out of the box there is one receiver on **UDP port 6980**. As soon as network audio is switched on,
it accepts every VBAN stream sent to this computer.

| Setting | Meaning |
|---|---|
| UDP port | Port to receive on (Enter applies). There is one receiver per port. |
| buffer | Buffer against unevenly arriving packets. The sound arrives this much later. On a wired network 20–50 ms is enough, on Wi-Fi rather 100 ms or more. |
| on / × | receiver on/off or delete |
| Catch format changes | Catch format changes, see below. Default: off. |
| + RECEIVER | another receiver on the next free port |

**Catch format changes:** PipeWire's VBAN receiver, which JAMMeeter uses, remembers the format
(16 bit, 24 bit, float) of a stream from its first packet. If the sender switches afterwards, loud,
stuttering noise arrives. With the checkbox set, JAMMeeter accepts the packets on this port itself,
checks the format of every packet and, on a change, restarts the reception of only that one stream:

- The sound drops out for a moment and then comes back in the new format, without noise. The
  channel using the stream reconnects by itself.
- This works for every sender (JAMMeeter, Voicemeeter, others), also for a change in the number of
  channels or the sample rate.
- Additional delay: measured at about 0.02 ms per packet, at most 0.1 ms. Next to the buffer
  (buffer, default 50 ms) that is not noticeable.
- Only audio streams (PCM) are accepted; VBAN MIDI, text and other codecs are ignored on this port.
  At most 32 different streams per receiver.
- If the port is already taken by another program, a red message appears.

Under **INCOMING STREAMS** are the streams currently arriving, with their number of channels.
Behind each one it shows which channel uses it.

### Bringing a stream into the mixer

An incoming stream is a device like a microphone:

1. Click **+** next to **Hardware** (new hardware channel).
2. In the channel's device selection, choose the stream, e.g.
   **VBAN: Wohnzimmer from 192.168.1.20**.
3. Route the channel to A1 … B2 like any other and process it with gate, EQ and so on.

Notes:

- The channel format then switches to **Auto** ("A Stereo", "A 5.1"). VBAN transmits only the
  number of channels; Auto adapts the channel to it.
- The channel remembers the stream by **stream name and sender address**. If the sender restarts,
  the stream is back in the same channel.
- If the stream stops arriving, the channel turns gray ("Nicht verbunden", not connected) and
  continues as soon as the stream is back.
- JAMMeeter **never connects** an incoming stream by itself. An unknown sender on the network only
  appears in the list.
- Do not route a channel to the bus that sends exactly this stream. That would create a feedback
  loop.

## Firewall

The **receiver** needs incoming UDP packets on its port (6980). With an active firewall, for
example:

```sh
sudo ufw allow 6980/udp            # Ubuntu (ufw)
sudo firewall-cmd --add-port=6980/udp --permanent && sudo firewall-cmd --reload   # Fedora
```

For **sending**, usually nothing is needed. The port must be open on the target computer, though;
with Voicemeeter, the Windows firewall there has to let VBAN through.

## With Voicemeeter

- **From Voicemeeter to JAMMeeter:**
  - In Voicemeeter, create an outgoing stream under **VBAN**: IP of this computer, port 6980, any
    stream name.
  - In JAMMeeter it appears under INCOMING STREAMS and in the device selection.
- **From JAMMeeter to Voicemeeter:**
  - In JAMMeeter, create a sender with the IP of the Windows computer.
  - In Voicemeeter, create an incoming stream with the same stream name and the IP of this
    computer.
- Remote control of Voicemeeter over VBAN (VBAN text) and MIDI over VBAN are not supported by
  JAMMeeter, only sound.

Working together with Voicemeeter has not yet been tested with real devices.

## When something does not work

| Problem | Cause / fix |
|---|---|
| Red message "Network audio: port … cannot be opened" (with Catch format changes) | Another program is already receiving on this port. Quit it or choose another port. |
| Red message "… could not be loaded" | PipeWire without the VBAN modules. On Debian/Ubuntu they are in the package `libpipewire-0.3-modules` (comes with `pipewire`); very old PipeWire versions do not have them yet. |
| Note "Another program also receives VBAN" | Another program (or your own PipeWire configuration) is receiving VBAN as well. If two receivers run on the same port, only one gets the packets. Switch the other one off or choose another port here. |
| Stream does not appear | Network audio on? Receiver "listening"? Firewall open? Is the other end sending to the right address and port? |
| Dropouts, clicks | Increase the buffer (buffer), especially on Wi-Fi. |
| Loud noise after the sender changed the format (16/24 bit, float) | PipeWire's receiver, and therefore JAMMeeter's, keeps the format the stream first arrived with. Permanent fix: switch on **Catch format changes** on the receiver. Otherwise switch the receiver off and on once (checkbox "on"), and pull down the channel's volume on the receiver before changing the format. |
| Sound slightly too high/low in the first seconds | The receiver aligns the clocks of both computers; after a few seconds this is over. |
