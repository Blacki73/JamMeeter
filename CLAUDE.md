# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A VoiceMeeter-style virtual audio mixer for Linux, all Rust: a native iced GUI
(`crates/gui2`) and a PipeWire engine. Input strips (hardware capture or virtual sinks apps play into)
run gate → comp → EQ, feed a routing matrix, and land on buses: A1, A2 … → hardware sinks,
B1, B2 … → virtual microphones (four by default, `AddBus`/`RemoveBus`, at most
`lm_protocol::MAX_BUSES` = 8; `BusId` is kind + number, serialized "A3"). Everything runs in one PipeWire `pw_filter` node
(`lm.engine`); the effects are built-in Rust (`crates/lm-dsp`), no plugins needed.
Optionally each strip carries user LV2 or CLAP plugins (FX, after the EQ, before the fader).
The former Tauri/Svelte frontend (`src/`, `src-tauri/`, `mockup/`) was removed on
2026-12-04 and lives only in git history.

## Commands

Use the Makefile; it is the canonical entry point. `make` with no target lists everything.

```sh
make app          # native GUI (crates/gui2, debug) against the live PipeWire graph (+ jam-voice in target/debug/plugins/)
make test         # cargo test --workspace (no audio system; lm-host's tests need lsp-plugins-lv2)
make test-audio   # integration tests against a private throwaway PipeWire daemon
make check        # cargo check --workspace --all-targets
make build        # program icons (make icons) + release binary -> target/release/gui2 (+ libjam_voice.so)
make install-app  # build + install as `jammeeter` with desktop entry/icons (PREFIX=~/.local)
make release      # build + all packages into dist/: .deb and AppImage (packaging/README.md)
make flatpak      # Flatpak bundle into dist/ (flatpak-builder, Freedesktop SDK 26.08, own build)
make graph        # headless engine REPL — `state`, `route 1 a1 0`, `gain 1 -6`, `meters 1`, `q`
```

Also available: `icons`, `test-all`, `clippy`, `licenses` (regenerate third-party license list/texts), `fmt`, `fmt-check`, `run` (already-built release
binary), `uninstall-app`, `clean`. Environment variables pass through from the command line:
`make app LM_DIAG=1`. The app icons (`install-app`, .deb, AppImage) are rendered from
`Assets/Icon.svg` into `packaging/icons/*.png` by `make icons` (`gui2` example `render-icons`; part of
`make build`, the PKGBUILD runs it too; the PNGs are not in git).

`LM_DIAG=1` (gui2) additionally writes `jammeeter-diag-<UTC>.log` into the current
directory: engine logs at debug (target `lm_diag`: `default.*` metadata, new streams,
`lm.engine` driver/quantum and skipped/slow cycles) plus system snapshots (pactl,
pw-dump excerpt with port latencies, pw-top, wpctl, WirePlumber journal) at 5 s, 20 s,
then every minute. See `crates/gui2/src/diag.rs`.

Console output of gui2: by default only status lines (log target `lm_engine::STATUS` =
`jammeeter`: engine start/stop, profile loaded, device counts, audio clock, plugin count,
network modules) plus warnings/errors of our crates and errors of third-party crates.
`-v`/`--verbose` shows everything on info (the former default), `--debug` our crates on debug;
`--help`, `--version`. `RUST_LOG` overrides all of it. A new message that every user should see
goes to `target: lm_engine::STATUS`; everything else logs under its module.

`ARGS` passes options to the app (`make app ARGS=--verbose`). `LOG` sets `RUST_LOG` for `app`,
`graph`, and `run` (empty by default: the app's own filter; `graph` then uses `info`), so
`make app LOG=debug` or `make graph LOG=lm_engine=debug` for tracing detail. `CARGO` is
overridable the same way.

## Testing

Three layers, in ascending order of what they need:

**`make test` — pure logic, no audio system.** Rust unit tests live in `#[cfg(test)]`
modules beside the code (`params`, `links`, `meter`, `persist`, `mixer::dsp`, `mixer::fx`,
`lm-dsp`, `lm-protocol`, `lm-host`, gui2). Between them they pin the things that are silently wrong rather
than loudly broken: `match_ports` channel pairing, the mixing matrix and its ramps, effect
responses measured against the curves the GUI draws, profile migration, meter dBFS
arithmetic, the camelCase serde format of `lm-protocol`, and the fader taper.

**`make test-audio` — real PipeWire, real samples.** (The `mixer_*plugin*` tests insert
LSP's parametric EQ as a user plugin and fail if `lsp-plugins-lv2` is missing.)
`scripts/with-test-daemon.sh` starts a *private* daemon: its own socket in a temp runtime
dir, one stereo null sink (`alsa_output.lm-test-sink`) plus a 5.1 one
(`test_output.surround51`, with monitor ports; not `alsa_*`, so the engine never picks it by
itself), no session manager, `XDG_CONFIG_HOME` redirected so profiles never
touch `~/.config/jammeeter`. `crates/lm-engine/tests/audio.rs` then runs the real
engine thread (`engine::spawn`), plays a tone into a strip, sends `EngineCommand`s as the
GUI does and asserts on the `MeterFrame`s. A 0.5-amplitude sine must arrive at −6.02 dBFS
peak / −9.03 RMS; `-12 dB` of gain must move the meter by 12 dB; mute must reach the noise
floor; gate, gate range, compressor, EQ and limiter must move the level as set. This is
what catches "the knob does nothing" bugs.

These tests are `#[ignore]`d and additionally refuse to run unless `LM_TEST_DAEMON=1` is
set by the harness script — a bare `cargo test -- --ignored` fails fast rather than
creating real devices in the developer's own audio session. Because they share one
daemon and one process environment, they run with `--test-threads=1`.

Without a session manager nothing configures ports, so the harness sets
`adapter.auto-port-config` for both the daemon's null sink and this process's streams.
Without that, every node appears with zero ports and no link can ever form.

**Manual.** Perceptual quality, real hardware enumeration, and WirePlumber policy
interactions are still eyes-and-ears work: `make graph` plus `pw-dump`,
`pw-link`, `pw-top`, `pw-record --target lm.bus.b1 out.wav`.

## Architecture

Three layers, each with a hard boundary:

- **`crates/lm-protocol`** — every type crossing a boundary (`AppState`, `StripState`,
  `EngineCommand`, `EngineEvent`, `MeterFrame`). No dependencies beyond serde.
- **`crates/lm-engine`** — all PipeWire code. GUI-free so it runs headless under
  `examples/`.
- **`crates/lm-i18n`** — translations (`tr!`, `locales/de.toml`), see "Conventions".
- **`crates/gui2`** — the iced GUI: `app.rs` (state, `update`, `view`), `components/`
  (strips, panels), `engine.rs` (the only bridge to the engine), `services/` (window
  prefs, autostart, audio settings).

### The engine thread

`lm_engine::engine::spawn()` starts one thread owning a PipeWire main loop. It is the
sole owner of all audio state. Communication is strictly:

- in: `pipewire::channel::Sender<EngineCommand>` (attached to the loop)
- out: `std::sync::mpsc::Receiver<EngineEvent>` → a thread in `crates/gui2/src/engine.rs`
  forwards every event into a tokio broadcast channel that the iced subscription reads
  (`Message::Engine`)

Never reach into engine internals from the GUI; add an `EngineCommand` variant.

### Graph construction

The graph is built once, after the registry's initial enumeration completes
(`core.add_listener_local().done(...)` → `build_graph`). It is one `pw_filter` node
`lm.engine` (`mixer/node.rs`, a small FFI shim — pipewire-rs 0.10 has no safe wrapper)
with mono ports `strip.<id>.<pos>` in and `bus.<a1|a2|b1|b2…>.<pos>` out — one per channel
of the strip's/bus's `layout` (`ChannelLayout`, default 2.0 = `FL/FR`; 5.1 adds `FC`, `LFE`,
`RL`, `RR`), plus one
`support.null-audio-sink` adapter per virtual strip (`Audio/Sink`, apps play into it, its
monitor feeds the engine) and per B bus (`Audio/Source/Virtual`). Hardware strips link the
capture device straight to their engine ports; A buses link to their hardware sink. Gain,
mute, solo, routing matrix, effects and meters all live inside the RT callback
(`mixer/dsp.rs`, `MixCore`).

**Cleanliness invariant: `pw-dump` must show zero `lm.*` nodes after the app exits.**
That is why every node lives in our own context and why the GUI sends `Shutdown` and waits
briefly before the process dies.

Node naming is the stable identity used everywhere (profiles, routes, links) — see
`node_base()` on `StripState`/`BusState` and `strip_port_prefix`/`bus_port_prefix`. Never
key anything on transient PipeWire global ids.

The engine node's ports are fixed at creation, so adding or removing a strip or a bus recreates
`lm.engine` (`mixer_install_node`); a bus's index (route bit, RT arrays sized `dsp::BUSES` =
`MAX_BUSES`) is its position in `app.buses`, which is always sorted (A before B, then number —
`persist::sanitize` enforces it); the virtual devices stay, the LinkManager relinks the
new ports, and every parameter is published again. Changing a strip's capture device or
an A bus's target is only a relink (`mixer_relink_strip` / `mixer_relink_bus`).
`SetStripLayout` / `SetBusLayout` also recreate the node (`set_layout`); `SetBusUpmix` is
live (`BusControls.upmix` ParamBank). In the core, mono/stereo strips feeding a surround bus
go into its stereo pre-sum (one `lm_dsp::Upmixer` per bus), every other strip→bus pair
through a `lm_dsp::downmix` matrix (recomputed when the bus's `downmix_lfe` changes).
Virtual devices are created in their strip's/bus's layout (`virtual_device(.., layout)`:
`audio.position` + fixed `audio.channels`); a layout change recreates the device under the
same name and queues the streams that played into a virtual strip for `app_move_step`
(back once it exists). `layout_auto` (hardware strips, A buses; `SetStripLayout`/`SetBusLayout`
with `layout: None`) follows the device's port channels (`ChannelLayout::from_channels`,
`apply_auto_layouts` in the 30 Hz tick, applied after 15 stable ticks because ports arrive
one by one); `DeviceInfo.layout` is the same detection. Devices are kept on a profile switch
only if label *and* layout match. User plugins run on FL/FR only; the other channels of a
surround strip are delayed by `StripControls.side_delay` (= `plugin_latency_ms`) in the send
path. gui2: format dropdown beside the device select (`strip_header::format_select`, "A 5.1" / "A Stereo" =
Auto, red = fixed format ≠ `DeviceInfo.layout`; hardware strips and A buses list only
`state::mixer::supported_layouts` of their device: Mono + layouts whose positions the device has, else
by channel count; programs/virtual/B: all), UPMIX button next to a bus's M (click toggles
Off ↔ the last method, kept per session in `App::upmix_last`; right click =
`components/upmixpanel.rs`, speaker picture from the bus's meter snapshot).

### Routing (`links.rs`)

`LinkManager` holds a set of desired `(output node name, input node name)` routes and
reconciles them against the live `GraphModel` on every relevant registry event. It
computes the full wanted set and diffs — it does not apply incremental deltas, because
port arrival is racy. Links are created with `object.linger=false`, so dropping the proxy
tears the link down.

`pair_ports` matches audio ports with audio and MIDI with MIDI (a JACK program such as Carla has
`events-in/out` beside `audio-in/out`, BUG-029), each through `match_ports`.
`match_ports` is channel-strict (FL→FL) with two deliberate fallbacks: pairing in channel
order when no channel matches (one side `UNK` before format negotiation, or a "Pro Audio"
device with AUX0/AUX1: `channel_order` = speaker position or AUX number, then the
node-local `port.id` (`PortInfo.index`), then the global id — never the global id alone,
BUG-019), named positions against `AUX<n>` with differing counts (k-th position in
`channel_order` → `AUX<k>`; a surround bus into a Pro Audio interface), and mono fan-out only
for a *single*-port output. `channel_order` follows PipeWire's layout order (… RL RR SL SR
LFE2), not SPA enum order. Do not loosen the fan-out rule — a stereo node briefly has one port
during arrival, and fanning out then cross-links FL→FR.

### Parameters

Strip and bus parameters never travel as PipeWire pods: they are atomics shared with the
RT callback. Solo is exclusive (BUG-038): `SetSolo` on clears every other strip's solo (engine,
and gui2 optimistically). Gain/mute/solo/routes go through `MixControls` (`mixer_sync`, ramped in the
callback); effect parameters through `mixer::fx::ParamBank`s (see "Built-in effects").
`params.rs` only builds and parses `channelVolumes` pods for the *application* streams'
volume (`SetStreamVolume`) and converts dB ↔ linear.

Every `lm.*` node sets `state.restore-props: false`; without it WirePlumber's
restore-stream would overwrite their properties as nodes appear.

### Metering

The RT callback accumulates peak + sum-of-squares per strip and bus into a `MeterAccum`
(`meter.rs`, atomics); the 30 Hz engine timer drains them all into one batched
`MeterFrame` (`app.strips`, then `app.buses` order): `[peak, peak, rms, rms]` of the first two
channels, plus `strip_extra`/`bus_extra` (`[peak, rms]` per further channel, empty for ≤ 2;
`MeterAccum::drain_layout`). No capture streams, no links, no
session-manager cooperation.

In gui2, frames do not travel as iced messages (every message redraws the whole window; frames
plus ticks were two full redraws per 33 ms and the meters lagged in tall windows): the bridge
thread in `engine.rs` queues them (`take_meter_frames`, ≤ 16, dropped when the strip/bus list
changes) and the tick ingests them into `state::meters::MeterManager` (`ingest_frame`); the 33 ms
`Message::Tick` advances the ballistics (peak fall, RMS smoothing, 1.5 s peak hold, clip
latch at −0.3 dBFS, buses only above 0 dBFS (`BUS_CLIP_DB`: their meter sits after the limiter); movement judged against `EPSILON_DB` 0.1 dB) and the strips draw
`MeterSnapshot`s (up to `MAX_CHANNELS` bars; stereo stays 10 px, more channels widen the meter to
at most `METER_MAX_WIDTH`, 17 px in input strips, 26 px in buses). `EngineCommand::SetMetersEnabled` gates the engine's 30 Hz drain; audio is
unaffected either way — the accumulators keep filling, which is why re-enabling drains and
discards first rather than opening on a stale latched peak.

### GUI state (gui2)

`App` keeps the engine's `AppState` (`strips`, `buses`, `devices`) and derives the view
structs from it (`rebuild_view_data`). Edits are optimistic: local state changes at once,
then `engine::send(EngineCommand::…)`. Gain commands intentionally emit no `State` event
from the engine, so fader drags never fight an echo. `lm-protocol` serializes camelCase at
the JSON boundary; its tests pin that format.

### EQ band layout

Fifteen EQ bands per strip, split by owner: **bands 0–3 and 8–14** (`EQ_USER_BANDS`, 11) are
the user-facing EQ panel, **bands 4–7** belong to the voice-color XY pad (voice-tuned corners
at 300 Hz / 400 Hz / 3 kHz / 3.5 kHz, `EqParams::color_defaults`). The two never touch each
other's indices. `persist::sanitize` migrates older 4- and 8-band profiles up to 15 (new
bands flat). `EqParams.preamp_db` is the gain before the bands. All 15 bands run in the built-in
EQ (`lm_dsp::eq`).

### Built-in effects (`crates/lm-dsp`)

The engine needs **no plugins**: gate, compressor, 15-band EQ and the bus limiter are
plain Rust in `crates/lm-dsp`. They are RT-safe (`set_params` never allocates, so the RT thread
applies new values itself), glide on every change and on switching, and carry the static curves the
GUI draws (`comp::transfer`, `gate::transfer`, `eq::response_db`). Tests measure the drawn curve
against the real filter. Parameters cross over through `mixer::fx::ParamBank`: f32 atomics plus a
generation counter. `apply_gate` and friends publish; the RT side (`StripFx::sync`, `BusFx::sync`)
reloads when the generation moved. Order: gate → compressor → EQ → fader by default, movable
among the user plugins (see "Effect order" below); buses: fader → limiter.
The limiter's 1.5 ms lookahead delays every bus, also when it is off; matrix unit tests therefore
build the core without limiters (`plain()`). The gate's depth is `GateParams.range_db` (default
−24 dB, the former LSP behaviour; −90 = silent).
Every effect also has `process_multi` for up to `lm_protocol::MAX_CHANNELS` (9) channels,
linked; `process(l, r)` is `process_multi([l, r])` and bit-identical to the old stereo code.
`lm_dsp::upmix` (stereo → bus layout: off/copy/simple/psd) and `lm_dsp::downmix` (BS.775
matrices) are used by the mixing core for surround layouts (`docs/PlanMehrkanal.md`).
Ducking (BUG-047): `StripState.duck` (`DuckParams`: enabled, threshold, depth, attack, release,
`targets: Vec<StripId>`; `SetDuckParams`, sends `State` only when the targets change). The source runs
`lm_dsp::Ducker::detect` on its post-effects, pre-fader signal (peak follower with 50 ms fall, gain
glides to the depth with attack, back with release; a muted strip — gain target 0 — counts as
silence) → `MixCore::duck_gain[s]`; each target multiplies its strip gain by the minimum over its
sources (`StripFxControls::duck_targets`, bitmask of strip indices < 64, published by
`Engine::apply_duck`), ramped over the chunk (`duck_applied`). Sources later in the strip loop act one
chunk late. `RemoveStrip` and `persist::sanitize` drop targets that do not exist. gui2: third section
"DUCKING" in the DYN panel (target toggles, THRESH/DEPTH/ATTACK/RELEASE), the panel body scrolls
(own 4 px scrollbar lane, `dynpanel::panel_w`).

The EQ panel's live analysis: `EngineCommand::SetAnalyzer` points the RT tap
(`dsp::Analyzer`, mono atomics before the EQ and after it) at one strip;
the 30 Hz tick turns it into an `EngineEvent::Spectrum` (`mixer/spectrum.rs`, own radix-2
FFT, 4096 points, 160 log-spaced dBFS values). The same tap feeds the DYN panel's two graphs
(gate, compressor): peak before the chain (`Analyzer::dyn_in`), after the gate (`dyn_mid`)
and at the EQ input (`dyn_out`), drained every tick into `EngineEvent::Dynamics`. gui2 sends
`SetAnalyzer` only while an EQ or DYN panel is open.

### User plugins (FX, `docs/PlanEigenePlugins.md`)

Per strip, an ordered list of installed LV2 effects (`StripState.plugins`,
`PluginSlot`, stable `slot_id`) runs before the fader, by default after the EQ. Pieces:

- `lm-host` (livi + lilv; livi is vendored in `vendor/livi` with a lazy `World::lazy()`): scans
  run through `lm_engine::plugin_scan` on a background thread at engine start (~3 s): gui2
  registers itself (`use_scan_process(current_exe)`), the scan runs in a helper process
  `gui2 --scan-plugins <lv2|clap> <out.json>` (`child_main`, handled first thing in gui2's `main`,
  signal mask cleared, language via `LM_SCAN_LANG`) and its memory dies with it; without a
  registered helper (tests, examples) it runs in-process. LV2: `Host::full_scan()` +
  `Host::catalog()` only for the catalog, the engine keeps `Host::lazy()` (lilv reads a plugin's
  description only when it is instantiated; the full world costs ~80 MB for LSP alone). CLAP: a
  crashed helper is restarted (≤ 8×), its marker file blocks the crashing plugin; never retried
  in-process. `lm_host::release_free_memory()` (`malloc_trim`) after scans and dropped hosts. The
  engine picks the result up in `plugin_tick` and emits `PluginCatalog`. Stereo 2→2 and mono 1→1 effects without CV/side-chain inputs are
  `compatible` (`PluginInfo.mono`). A mono plugin runs as dual mono: `lm_host::Plugin`
  holds two instances (left, right) sharing one `Params`; window messages reach both,
  graphs/meters/control outputs come from the left one.
- `mixer/inserts.rs`: `InsertChain` (one strip's plugins, 10 ms crossfade per slot on
  enable/disable/bypass, a non-finite output switches that slot off and raises
  `SlotFlags.fault`) and the generic `Mailbox<T>`. The engine builds a strip's chain
  (instantiate at the graph rate, apply saved values, 256-sample NaN probe), offers it
  to that strip's mailbox; the RT callback swaps it in and parks the old one, which the
  engine frees on its own thread. Other strips are never rebuilt. A busy mailbox queues
  the newest chain in `insert_queue`.
- Latency: `Params::latency_samples()` (the `lv2:reportsLatency` output, read after each run);
  `plugin_tick` sums enabled slots into `StripState.plugin_latency_ms` (0 when bypassed) and
  `PluginLoad.latency_ms`. `sync_delays_all` aligns arrivals across strips: (strip, bus) pairs
  on the same bus, and the A buses of one SYNC strip, form groups that arrive as late as their
  slowest member (plugin + device latency); only SYNC strips are delayed, others are references;
  B buses are delayed only for plugin latency.
- Plugin parameters are the plugin's own control ports (`lm_host::Params`, atomics);
  `SetPluginParam` sends no `State` (like gain). Saved per slot as `symbol → value`. A
  plugin that is not installed stays in the list as `missing` and passes audio.
- LV2 state (internal state beyond ports, e.g. LSP's loaded impulse-response file):
  `PluginSlot.state`, Turtle without port values. `Host::save_state(&StateTap)` reads the
  *running* instance on the engine thread (LV2 allows `save()` concurrently with `run()`;
  the tap's `Weak` sees a dropped plugin — plugins are only dropped on the engine thread);
  `capture_plugin_states` runs every ~2 s in `plugin_tick` (marks dirty on change) and in
  `save_now`. `build_inserts` calls `Host::restore_state` before the probe run (restore must
  not overlap `run`). Slots not running keep their state. `Host` also runs a `lv2-worker`
  thread (`run_workers` every 5 ms) for plugins using `work:schedule`.
- `mixer_install_node` (strip added/removed) and a graph rate change rebuild every chain.
- Safety (step 5): `persist::plugins_marker()` (`plugins-running` in the config dir) is
  written before the first plugin is instantiated and removed only by a clean `Shutdown`
  (after the chains are freed). Found at start → every plugin `enabled = false`,
  `AppState.plugins_safe_mode` (gui2 banner, `DismissPluginsSafeMode`), and slots that are
  off are not instantiated this session until `SetPluginEnabled` (lazy `build_inserts`).
  gui2 blocks SIGTERM/SIGINT/SIGHUP in `main` before any thread exists and shuts down
  from a `sigwait` thread — otherwise every logout would count as a crash.
  The RT side times each running slot (`SlotFlags::load_peak`/`overruns`, load = run time /
  audio time); `plugin_tick` feeds `LoadWatch` and switches off a slot after ~0.5 s of
  steady load > `OVERLOAD` (0.5), and sends `EngineEvent::PluginLoad` ~3×/s while meters
  are on (load shown per slot in the FX panel).
- gui2: FX button (click = `SetFxBypass`, right click = `components/fxpanel`).
- The plugin's own window (`lm-host/src/ui.rs`, X11 LV2 UIs only, `PluginInfo.ui`):
  `OpenPluginUi`/`ClosePluginUi`. Each window runs on its own thread with its own X
  connection: our top-level is the UI's `ui:parent`, idle at 30 Hz, `options`
  (`param:sampleRate`), no `instance-access` (the UI never touches the DSP instance) — except for
  UIs that *require* `instance-access`/`data-access` (`UiInfo.direct`, DPF with direct access, e.g.
  Cardinal; LSP only lists them as optional): they get `lm_host::Direct` (handle + `extension_data`
  of the first instance). `Plugin`'s drop revokes it and waits (≤ 3 s, else leaks the instances)
  until the window ran its cleanup; `build_inserts` closes and reopens such windows on the new
  instance instead of `relink` (closed if the slot no longer runs). Values cross as symbols and
  floats: UI writes → `ui_tick` (30 Hz) stores and applies them and emits
  `EngineEvent::PluginParam`; `SetPluginParam`/`ResetPlugin` are forwarded to the window.
  Never embedded into the iced window (impossible under Wayland; XWayland window
  instead). The UI library runs in-process and is never `dlclose`d.
- Graphs and meters in the window: every instance has a `lm_host::UiLink` (two
  lock-free `ring::ByteRing`s for atom messages, atomics for control outputs). Only
  while a window is attached does `Plugin::run` move atoms window → atom input and
  atom outputs/control outputs → window; the window thread reads them directly, not via
  the engine. The window uses the plugin's URID map (`livi::Features`). Atom port buffers
  get the plugin's `rsz:minimumSize` (LSP's EQ: 260 KiB). When `build_inserts` rebuilds a
  chain, open windows are relinked (`UiHandle::relink`) and replay everything they sent:
  LSP's window announces itself once (`<plugin>/ui_connect`, lsp:UINotification) and the
  plugin streams only after that.

### CLAP plugins (`crates/lm-host/src/clap/`, `docs/PlanClapPlugins.md`)

Same slots, chain, panel and profile format as LV2; to the user there is no difference.

- **Formats:** `PluginFormat` (`Lv2`, `Clap`; VST3 would be the next variant). The plugin key is
  the LV2 URI or `clap:<id>` (`PluginFormat::of_uri`); a CLAP parameter's symbol is its numeric id
  as text; CLAP state is base64 in `PluginSlot.state`. The switches are global (`config.toml`
  `plugin_formats`, default `[lv2]`, `AppState.plugin_formats`); a host is only scanned/loaded when
  its format is on (`start_scan` in `run()` and on `SetPluginFormat`). Off: its slots are `missing`
  (pass audio, gui2 shows "(CLAP off)"); `release_idle_hosts` (30 Hz) drops the host once none of
  its plugins exists (`Host::in_use`: one `Arc` clone per `Plugin`; `ClapHost::is_idle`), likewise
  idle `retired_hosts`. `RescanPlugins` rescans
  (CLAP: from scratch); a replaced LV2 `Host` goes to `retired_hosts`. `catalog` = merge of the
  formats that are on (`merge_catalog`), sorted by name.
- **lm-host `clap`** (clack-host 0.2): `scan` loads every `*.clap` below `CLAP_PATH`, `~/.clap`,
  `/usr/lib/clap`, `/usr/local/lib/clap` on the thread `lm-clap-scan`, instantiates each plugin once
  (audio ports, params, gui) and caches per file (path, size, mtime) in
  `<config>/plugin-cache/clap.json`. The marker `clap-scanning` holds the file being loaded; found at
  the next scan, that file goes to `clap-blocked.json` (`AppState.plugin_blocked`) until it changes
  or a rescan. Compatibility rules are LV2's (`catalog::incompatibility`); hidden, read-only and
  bypass params are not shown.
- **Runtime:** `ClapHost` lives on the engine thread (= CLAP main thread) and owns the instances;
  `ClapPlugin` (the activated processors, an `Insert`) goes into the chain. Mono = dual mono (two
  instances). The state is loaded *before* the values are read and before activation. Values cross
  as f64 atomics (`ClapParams`) → `ParamValue` events per run; the plugin's own changes come back
  as output events → `take_plugin_writes` → `EngineEvent::PluginParam` (`clap_tick`). A slot that
  is fully off gets `Insert::idle` (flush, stops processing); a replaced chain gets `Insert::stop`
  on the RT thread (`Mailbox::install_with`); `ClapHost::collect` (30 Hz) destroys instances whose
  chain is gone (`Arc<()>` liveness). `request_restart`, latency change and param/port rescans
  rebuild the strip's chain (`take_restarts`).
- **Main thread service:** a 10 ms engine timer calls `ClapHost::pump` while `wants_pump`
  (`on_main_thread`, timers, posix fds via `poll`, windows).
- **Window:** X11 only, on the engine thread, one shared X connection (`clap/gui.rs`): embedded
  into our top-level, else floating. Bound to its instance: `build_inserts` closes and reopens it
  on the new one (like direct-access LV2 UIs).
- **JAM Voice Changer** (`crates/jam-voice`, shipped): our own CLAP effect, mono, id
  `org.jammeeter.voice-changer`. `dsp.rs` (biquads, delay, pitch shifter with correlation-aligned
  grains, comb, reverb, echo, crusher, `PitchTracker` for the monotone Speech Computer (estimate held
  back by the shifter's latency), `ModDelay` for wow/chorus/flanger …), `voice.rs` (`VOICES`: 24 recipes with neutral names —
  no characters, brands or real people; new ones only appended, profiles store the index —, `VoiceChanger`, constant latency = the shifter's, 1326 samples at
  48 kHz, dry path delayed alike, 10 ms fade on a voice switch), `plugin.rs` (params 1 Voice enum,
  2 Amount %, 3 Pitch st, 4 Output dB; text state). Trims keep every voice within ±2 dB of the
  input (test). `examples/render.rs` renders a WAV through all voices. Packaged by `stage.sh` as
  `lib/clap/jam-voice.clap`; `scan::default_dirs` = `program_plugins_dir` (`plugins/` next to
  the binary, for an AppImage next to `$APPIMAGE`; portable), `CLAP_PATH`, `bundled_dir`
  (`<exe>/../lib/clap`), `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap`; files keep that order
  and a plugin id found twice counts once (first wins). Needs CLAP switched on like any CLAP plugin.
- **Tests:** `crates/lm-clap-testplug` (not shipped, cdylib + rlib: stereo and mono gain, enum,
  hidden/bypass params, "Nudge" = plugin-side change, 64-sample latency, state). lm-host's tests and
  the audio test `mixer_clap_plugin_works_like_an_lv2_one` copy the library cargo built
  (`build/lm-clap-testplug/*/out/`) into a temp folder as `test.clap` (`CLAP_PATH`).
- gui2: ⚙ page Plugins (`components/plugin_settings.rs`: switches, counts, RESCAN, skipped files);
  FX browser filter ALL/LV2/CLAP + format column when more than one format is on (`App::fx_filter`,
  kept for the session; `fxpanel::matching(.., filter)`, `format_off`).

### Send/return to other programs (`docs/PlanSendReturn.md`)

Plugins in a separate host (Carla …) instead of in-process.

- **Programs:** `refresh_devices` also lists other programs (`is_program`: JACK clients via
  `NodeInfo::jack` = `client.api` jack, or non-hardware `Audio/Sink|Source|Source/Virtual|Duplex`
  nodes, not `lm.*`) as `DeviceInfo { program: true }`, once per direction (`Audio/Sink` = its
  inputs, `Audio/Source` = its outputs; ports arrive late → `programs_dirty`, next tick). gui2
  labels them "Program: …" in the strip/bus device lists.
- **`lm.return` (`RETURN_NODE`, `mixer/node.rs::ReturnNode`):** every input from a program lands
  there, never in `lm.engine`: a program with separate input and output nodes (pw-loopback,
  filter-chain) hides the loop `lm.engine → program → lm.engine` from PipeWire and the whole graph
  stopped (measured; a one-node JACK client is fine, PipeWire delays the feedback link one cycle).
  `lm.return` is a dead end; each group of its ports writes a `mixer::inserts::ReturnRing` (SPSC,
  any channel count) that the engine reads one cycle later. Created with `lm.engine` only while
  needed.
- **Aux:** an A bus may target a program; a hardware strip whose `hw_key` is a program
  (`strip_returned`, `is_program_key` = not `alsa_`/`bluez_`/`vban:`) has its inputs
  `strip.<id>.<pos>` on `lm.return` (`strip_input`; `StripControls.returned`). Changing the device
  to/from a program recreates the node (`node_ports_sync`).
- **External insert:** a `PluginSlot` with `uri` `EXTERNAL_INSERT_URI` and `external:
  ExternalInsert` (`send_to`, `return_from` = node names or `None` = patched by hand, `latency_ms`,
  runtime `connected`). One per strip (`AddExternalInsert`; adding/removing recreates the node:
  `StripControls.external`, ports `lm.engine:insert.<id>.send.FL/FR` and
  `lm.return:insert.<id>.return.FL/FR`). In the chain it is `SlotKind::External`
  (`mixer/inserts.rs::External`, `ExtIo` per chunk via `MixCore::process_ext`): input → send;
  the return (ring) → output while `ExternalCtl.connected` (links into its return ports,
  `external_tick` 30 Hz) and the ring has the cycle, else the input passes. `SlotParams::External`
  reports `latency_ms` as the slot's latency (SYNC). `MeasureExternalLatency`: 0.25 s silence, a
  click, 1 s listening for the return's peak (dry meanwhile) → `EngineEvent::ExternalLatency` and
  `latency_ms`; measured round trip = one quantum (21.33 ms at 1024/48 kHz) for both host kinds.
  gui2: "+ External insert" in the FX panel, `fxpanel::external_view` (pick lists of programs,
  status, latency field + MEASURE).
- **Tests:** `mixer::node::TestHost` (one-node `Audio/Duplex` host, input × gain);
  `mixer_external_insert_sends_and_returns` and `mixer_program_as_bus_target_and_strip_source`
  also run through `pw-loopback`.

### Effect order (`docs/PlanSendReturn.md`, part 3)

`StripState.chain` (`Vec<ChainItem>`: `Gate`, `Comp`, `Eq`, `Slot(slot_id)`; empty in old
profiles and not saved while empty = gate → comp → EQ → plugins) places the built-in effects among
the plugins. `lm_protocol::normalize_chain` completes it (every built-in and slot once);
`plugins::sync_chain` keeps the built-ins' places but takes the plugins' order from `plugins` (that
list still decides how `InsertChain` is built; `MovePlugin` works as before); `publish_state` syncs
every strip. `MoveChainItem` (`plugins::move_in_chain`) reorders `plugins` too when a plugin moved
(→ `build_inserts`), else only `publish_order`. RT: `StripControls.order` (AtomicU64,
`dsp::encode_order`/`decode_order`): the three built-ins in order, each with the number of
*running* chain slots before it (`live_inserts`; missing/not instantiated slots do not count);
`MixCore` runs `InsertChain::process_range` between them. `publish_order` after every
`build_inserts` and `mixer_install_node`. The analyzer taps move with their effect (gate in/out,
`Analyzer::dyn_cin`/`dyn_out` around the comp → `DynamicsFrame.comp_in_db`, EQ spectrum around the
EQ). gui2: the FX panel's list shows the whole chain (`FxView.chain`, built-ins with ON/OFF, "built
in", no ×, click = EQ/DYN window, ↑↓ = `MoveChainItem`, applied optimistically). Drag and drop (BUG-042): the
handle ⠿ sends `FxPanelMsg::DragStart`, rows report `DragOver`/`DragLeave` (`fxpanel::drag_row`, 2 px
drop lines above/below each row replace the row spacing), `App::fx_drag` holds item + target; a
global mouse release (`Message::FxDragReleased`, subscription only while dragging) turns it into the
same `Move` as ↑↓; outside the list or Esc cancels.

### FX presets

A strip's plugin chain under a name, global (no profile): `<config>/fx-presets/<name>.toml`
(`lm_protocol::FxPreset`: `plugins` + `chain`; names follow `clean_profile_name`;
`persist::{list,load,save,rename,delete}_fx_preset`). `AppState.fx_presets` lists them;
`StripState.fx_preset` = the last one loaded into / saved from the strip (shown, not tracked for
changes). `SaveFxPreset` overwrites (`capture_plugin_states` first; `plugins::to_preset` clears
runtime flags), `LoadFxPreset` replaces the strip's plugins (`plugins::from_preset`: fresh slot ids
above the old ones, at most one external insert; closes the old slots' windows, then
`node_ports_sync` or `build_inserts`), `RenameFxPreset`/`DeleteFxPreset` follow on the strips;
failures → `EngineEvent::FxPresetError`. Gate/comp/EQ values are not part of a preset, only their
places. gui2: PRESETS button in the FX panel's head (`App::fx_presets_open`), right side
`components/fxpanel/presets.rs` (`PresetMenu`, pure `update` like the profile menu; loading into a
strip with plugins and overwriting ask first). Effect switcher: a second iced window
(`App::switcher_id`, opened by the tray menu item → `TrayEvent::Switcher`, `open_switcher`;
system decorations, closing only closes it), `components/fx_switcher.rs`: one column per input
strip (name, ACTIVE/BYPASS = `SetFxBypass`), every preset as a button = `LoadFxPreset` at once
(no question; `fx_preset` set optimistically). `view_window`/`title` pick by window id; the main
window's events and `Message::WindowId` ignore the switcher's id; `fit_switcher` resizes it when
the channel or preset count changes. Per preset a toggle in the FX window's preset list
(`PresetMsg::Switcher` → `SetFxPresetInSwitcher`, no confirm, a running name input stays) hides it
from the switcher: `FxPreset.switcher_hidden` in the file (written only when true, kept by an
overwrite; a rename moves the file), `AppState.fx_presets_hidden`.

### MIDI control (`crates/lm-engine/src/midi/`, `docs/PlanMidiLearn.md`)

Branch `feature/midi-learn`, phases 0–4 done except the test on real hardware. Manual:
`Manual/Midi.md` (German `Manual/de/Midi.md`).

- **Bindings:** they belong to the profile (`MidiConfig`: `bindings`, `soft_takeover`, default on).
  The main switch is global (`config.toml` `midi_enabled`, default off).
  - Types live in `lm_protocol::midi`: `MidiBinding` = device + `MidiSource` (cc/note, channel,
    number) → `MidiTarget` (`MidiControl` + strip and/or bus) + `MidiMode`
    (absolute/toggle/momentary).
  - The fader taper (`pos_to_db`/`db_to_pos`) and the knob ranges live there too. gui2
    re-exports the taper, so a MIDI fader moves exactly like the on-screen one.
- **Input node:** `lm.midi` (`midi/node.rs`, `pw_filter` *without* `RT_PROCESS`).
  - Its `process` runs on the engine thread, so ports can change at runtime. Events wait in a
    queue drained by `midi_tick` in the 30 Hz tick.
  - It has one input port `in.<n>.midi` per controller port: MIDI outputs of `Midi/Bridge` nodes
    (WirePlumber's ALSA bridge), except "Midi Through" and `lm.*`.
  - Device name = port name without " (capture)" (`midi/sources.rs`).
  - `midi_sync` (in every `send_state` and on MIDI port arrival/removal) creates/removes the
    node and sets the routes again, because a profile switch clears all routes.
- **Messages:** an "8 bit raw midi" port gets MIDI bytes (PipeWire ≥ 1.4 converts UMP sources;
  `midi/parse.rs` also decodes UMP types 2/4 for 1.0).
- **Mapping:** `midi::Mapper` (`map.rs`) handles soft takeover, toggles on press (note on / CC
  rising past 64), momentary and absolute.
- **Applying:** `apply_midi` runs the same `EngineCommand` a click sends and reports
  `EngineEvent::MidiControl`, once per control and tick. Gain and effect knobs send no
  `State`; gui2's `apply_midi_control` follows the event.
- **Learning:** `MidiLearn { target }` binds the next CC or note-on (`MidiLearned` + `State`).
- **Tests:** `make test-audio` uses `midi::node::MidiSourceNode`, a fake controller with media
  class `Midi/Bridge` (`mixer_midi_*`).
- **gui2:**
  - MIDI button in the title bar (only while MIDI is on, `TopBarState::midi_learn`) toggles learn
    mode (`App::midi_learning`); Esc first drops a waiting target, then leaves.
  - `components/midi_learn.rs::wrap` puts a `LearnFrame` around a control, but only in learn
    mode; otherwise the control is returned as it is.
    - In learn mode it swallows the mouse: left click = `LearnMsg::Select` (sends `MidiLearn`,
      the waiting frame blinks in `accent`), right click = `Clear` (`ClearMidiBindings`).
    - It draws frames and badges on its own layer (`with_layer`, so the canvases stay
      underneath).
    - `Zone`s split an element; knobs (GATE/COMP/LIM/DELAY) are one zone = value (`knob_zones`,
      BUG-035: their on/off is no longer learnable, existing bindings still apply).
      Routing and M/S columns use the components' `BUTTON_HEIGHT`/`SPACING`.
    - Small zones (≤ 24 px) are filled by the badge (`fit_badge` shortens it).
  - Strips get the `Learn` through `StripEdit.midi`.
  - ⚙ tab MIDI (`components/midi_settings.rs`):
    - main switch, devices, soft takeover;
    - links table: device and mode pick lists → `UpdateMidiBinding`, × → `RemoveMidiBinding`;
    - REMOVE ALL asks first.

### Persistence

TOML under `~/.config/jammeeter/` (until 2026-12-05 the project was LinuxMeeter: `main` renames an
existing `~/.config/linuxmeeter` once via `persist::migrate_old_config_dir` and replaces the old
autostart entry, `app::migrate_autostart`; the LV2 state URI `urn:linuxmeeter:plugin-state` stays
because saved profiles contain it): `config.toml` (last profile) and
`profiles/<name>.toml`, written atomically. Saves are debounced on a 5 s engine timer
plus on shutdown. `sanitize()` clears state that must not survive a restart (solo,
`online`). The profile's `app_strips` remembers, per application name, the virtual strip
the user dragged it to (`MoveStreams`; `remember: false` — one stream of an opened group in
gui2 — moves without a per-app memory; `stream_rules.rs` then follows that stream and its
successor after a reload: same title, or a new stream of the app within 10 s, because PipeWire
gives a browser tab no identity and global ids are recycled. Saved in the profile as
`stream_rules` (app, last title, strip; max 32); loaded rules match by title only). `StripApp.details` lists each stream (`media.name` from the
node info, own volume); `StripApp.volume` is the loudest stream's. The engine queues every new playback stream of such an
application, and on profile load every running one (`app_pending`). The 30 Hz tick then moves
them until they are linked there (`app_move_step`, at most 5 tries). Serial-based
`target.object` alone does not survive a restart, because `lm.strip.*` gets a new serial each
time.

Profiles switch at runtime (`SwitchProfile`, `NewProfile` from `factory_profile()` — the
first-start configuration —, `CopyProfile`, `RenameProfile`, `DeleteProfile`;
`AppState.profiles` lists them, failures come as `EngineEvent::ProfileError`). `switch_to`
saves nothing itself (callers save the old profile first), destroys `lm.engine`, keeps the
virtual devices whose node name *and* description ("JAM <label>", `engine::DEVICE_PREFIX`; "LM" until 0.13.1) are unchanged (apps keep
playing into them), clears all routes, then `adopt_profile` + `build_mixer(keep)` as at
start. gui2: `components/profile_menu.rs` under the profile button.

Network audio (VBAN, `docs/PlanNetzwerkAudio.md`): the main switch `AppState.network_enabled` is
global (`config.toml` `network_enabled`, default off), the senders/receivers
(`NetworkConfig`: `VbanSend` per bus, `VbanReceiver` per UDP port, default one on 6980) belong to
the profile (`network`). `net::apply` handles the commands (`SetNetworkEnabled`,
`Add/Update/RemoveVbanSend`, `Add/Update/RemoveVbanReceiver`; refused → `EngineEvent::NetworkError`);
`RemoveBus` drops that bus's senders. `Engine::net_sync` (in every `send_state`) loads PipeWire's
`libpipewire-module-vban-send` (per ready sender, node `lm.vban.send.<id>`, the bus's layout, 48 kHz)
and `-vban-recv` (per receiver, `source.ip` 0.0.0.0, one catch-all `stream.rules` entry: `Audio/Source`,
no autoconnect, deliberately no `node.name`/`audio.position`) into the engine's own context
(`net::LoadedModule`, `pw_context_load_module`), only while the switch is on; diffed by args, failed
loads → `NetworkError` once. It routes each running sender's bus ports into its node; `mixer_relink_bus`
keeps those routes. A received stream's node (`vban_session.<stream>.<ip>.<port>`, described
"<stream> from <ip>") gets `NodeInfo::vban_key` = `vban:<stream>@<ip>`; `GraphModel::node_by_name`
resolves that key, so hardware strips keep it as `hw_key` and survive a sender restart. It is listed
as a device ("VBAN: <stream> von <ip>"); its `UNK` ports (≥ 3 channels) count like AUX ports.
Another program's VBAN receiver (`vban_session.*` that is not an `Audio/Source`) sets
`NetworkStatus.foreign_receiver` plus one hint. `Shutdown` unloads the modules before the graph.
`VbanReceiver.format_guard` ("Catch format changes", default off; `net_guard.rs`): instead of one
`vban-recv` on the port, a relay thread owns the UDP port, reads each packet's header and forwards
it over loopback to one `vban-recv` per stream (name + IP, not sender port) with the direct module's
node name/description; a format change gives the stream a new local port, so `Modules::sync`
reloads its module (`Guards::take_changed` in the 30 Hz tick). Works around vban-recv keeping a
session's first format (noise after a sender format change).
gui2: the ⚙ dialog is `components/settings_dialog.rs` (tabs on the left, `SettingsTab`
Audio | Ui | Network | Midi | Plugins | Themes | About | Licenses ("Lizenzen": `components/about_settings.rs`, embeds
`assets/licenses/crates.tsv` + `THIRD-PARTY-LICENSES.txt` from `scripts/licenses.py` = `make licenses`;
rerun after every Cargo.lock change, tests check the list against Cargo.lock and GPL-3 compatibility), the page scrolls on the right; pages draw only their content); the network page is
`components/network_settings.rs` (text
fields are drafts until Enter, `Drafts`; notes stay in the widget tree so focus does not jump), a
NET button on buses with senders while the main switch is on, in its own row below UPMIX/M (other
buses keep the row free when any bus shows it, `net_row`, BUG-043; click toggles them, right click opens ⚙),
a "⇄ VBAN" badge in the title bar left of ↕ while the main switch is on (`App::vban_badge` →
`top_bar::VbanBadge`; styled like an active toggle (`control`) while something runs, tooltip lists senders/receivers/incoming streams,
click = `TopBarMessage::OpenNetwork`),
picking a `vban:` device sets the strip to Auto. Manual: `Manual/Network.md` (German `Manual/de/Netzwerk.md`).
PipeWire's vban-recv fixes a session's (stream name + address) format at its first packet and
never drops the session (`cleanup.sec` does not help): after a sender's format change it plays
loud noise until the receiver restarts. The audio test restarts the receiver per format.

gui2's own window settings live in `window.json` (`services/window_prefs.rs`): `auto_width`
(↔ in the title bar; off = `resize_window` never resizes, the dragged width is kept and used
at start; dragging the width while on switches it off: a `Resized` more than 2 px away from
`App::auto_width_expect`, outside the 700 ms after our own resize/open/rescale, and not maximized
(`window::is_maximized` → `Message::WindowWidthChanged`)) and that width, and `compact` + `ultra_compact` = `strip_rack::Density` (`WindowPrefs::density`;
title-bar ↓ cycles Normal → Compact → Ultra: compact = input and bus strips drop everything below
fader and dB readout, the rack is `COMPACT_HIDDEN_HEIGHT` 270 px lower; ultra = additionally no
device/format row in the header (`strip_header::view(.., device_row)`), no button column, dB
readout or route warning, `ULTRA_EXTRA_HIDDEN_HEIGHT` 58 px lower and no `extra_bus_height`;
`min_window_size` alike; switching resizes by `Density::height_change`). The start height is fixed
(`strip_rack::WINDOW_HEIGHT` 566 + 104 = 670 px, compact 400, ultra 342).
`position` (`services/window_position.rs`, X11/XWayland only — `supported()`): the last top-left
corner from `window::Event::Moved` (logical, plus scale and the RandR monitor it was on, filled in
`App::save_window_prefs`); `open_window` passes `place(..)` as `Position::Specific`: kept if fully on a
monitor, or grabbable (title bar ≥ 96×32 px visible) while the old monitor still exists; otherwise the
same relative spot on the monitor it overlaps most / the nearest, completely inside.
Native Wayland (`services/wayland_session.rs`): the compositor restores position and size through
`xdg-session-management-v1` (KWin ≥ 6.7, Mutter) or `xx-session-management-v1` (KWin 6.4–6.6),
implemented in `vendor/winit` (`wayland/types/session.rs`, bindings generated from
`vendor/winit/protocols/`; `platform::wayland::set_session_restore`/`session_id`): one session per
process (id from `window.json` `wayland_session`, saved in the tick when it changes), every window
`restore_toplevel` under its creation title before the first commit; its handle is destroyed in
`Window::drop` before the toplevel (KWin raises `name_in_use` while a handle with the name lives;
a name already live is not registered).
UI scale (BUG-048): `window.json` `ui_scale` (relative to the system's factor, 1.0 = as now;
`WindowPrefs::scale` clamps), `iced::daemon(..).scale_factor(App::ui_scale)`; iced converts
resize/min-size/`Resized` with system × app factor, but window *creation* only with the system's, so
`open_window` multiplies size and min by it; a change stores the current size in `App::rescale_to`
and sets it again in the next tick (after iced took the new factor); the system factor comes from
`window::scale_factor(id)` on open (`Message::SystemScale`) and `Rescaled`; ⚙ "Oberfläche" picks
75–200 % (`ui_settings::ScaleChoice`) and shows system and effective percent.
The ⚙ page "Oberfläche" also has the autostart checkbox (`UiMsg::Autostart` → `autostart::set`,
`App::autostart`; no title-bar button since BUG-032). The profile button is `top_bar::PROFILE_WIDTH`
190 px, long names clipped.
Tray (⚙ page "Oberfläche", `components/ui_settings.rs`; `window.json` `tray`, `skip_taskbar`,
`close_to_tray`, the latter two only with `tray`): `services/tray.rs` is a StatusNotifierItem
(`ksni`, blocking, own thread; KDE, Cinnamon, GNOME with the AppIndicator extension), click =
`TrayEvent::Toggle`, menu show/hide + "Beenden"; `tray_icon` (`tray::IconStyle`: `color` =
`Assets/Taskicon.svg` in its orange, `mono_light`/`mono_dark` = the same SVG with the fill replaced,
rendered with resvg once per style, 16–128 px, `tray::set_style` swaps it live); its state is polled (`tray::status()` in the 33 ms
tick) so no result is lost. gui2 runs as `iced::daemon`: hiding closes the window
(`App::hide_window`, Wayland cannot hide), showing opens a new one (`open_window`,
`window_settings`); `exit_on_close_request: false`, `request_close` decides quit vs. hide, `quit`
= `iced::exit()`. Never hidden unless the tray is `Ready` (no watcher → window opens, X quits).
`--minimized` (autostart) starts hidden with the tray, otherwise minimized. Skip taskbar is EWMH
`_NET_WM_STATE_SKIP_TASKBAR` (`services/x11_taskbar.rs`, x11rb; X11 only, so `main` drops
`WAYLAND_DISPLAY` when it is on → XWayland), re-sent 0.8 s after opening (lost before the WM
manages the window) and sent with `.check()` (without the round trip it was sometimes lost).

## Conventions and gotchas

- User docs are bilingual: English is primary (`README.md`, `Manual/*.md`: `README`, `TitleBar`,
  `Channels`, `Plugins`, `Network`, `Midi`, `Themes`, `Meters`), German is the second language (`README.de.md`,
  `Manual/de/*.md`, the former files). Every file starts with a language switch line. A change to
  one language goes into both. Each manual quotes the GUI labels of its own language verbatim.
  `Manual/themes/` is shared.

- The GUI is multilingual: English, German, French, Spanish, Italian, Danish (`crates/lm-i18n`, no third-party dependency): source strings are English,
  `tr!("Text")` returns the translation as `&'static str`, `tr!("… {name} …", name = x)` a `String`
  with named placeholders; `locales/<code>.toml` (`de`, `fr`, `es`, `it`, `da`) map English → that language
  (same keys and section order), a missing entry falls back to English. The language is a process-wide atomic (like the theme), so engine and lm-host messages
  that reach the user (`ProfileError`, `NetworkError`, `PluginError`, plugin incompatibility,
  `VBAN: … from …`) use `tr!` too and are translated when they are produced. gui2 sets it in
  `main` before the engine starts: `window.json` `language` = `system` (default: `LANGUAGE`,
  `LC_ALL`, `LC_MESSAGES`, `LANG`; `de*` → German, `fr*` → French … per `Lang::code`, else English) | a `Lang::code`, chosen on the ⚙
  "User interface" page (`ui_settings::LangChoice`; switching is live: tray texts refresh,
  `theme::invalidate_caches`). `lm_i18n::decimal` gives the decimal comma in every language but English. The test
  `every_text_in_the_code_is_translated` scans gui2, lm-engine and lm-host for `tr!` literals:
  each needs an entry in every locale file with the same placeholders, at least one language must
  differ from English (else drop `tr!`; "Themes"/"Hardware" are wrapped because other languages translate them), and
  unused entries fail too. Unit tests run
  in English (the default). Log messages, `diag.rs` and `--help` are not translated; labels that are
  the same in every language (EQ, DYN, RESET, GATE …) stay plain literals. A new language is a
  `Lang` variant (`ALL`, `code`, `native_name`, `current`, `table`, `decimal`) plus
  `locales/<code>.toml` and its line in the test's `locale_files`. The manuals exist in English and
  German only.

- Colors come only from the active theme: `crate::theme::t()` returns the `Tokens` (named roles,
  `theme/tokens.rs`; `alpha(c, a)` for translucent variants, `ink` for grid/tick lines). Two
  surface families: main window (`rack_bg`, `strip_bg`, `surface*`, `text_1..3`, accent
  `control` blue) and dialogs (`panel_*`, accent `accent` amber). Never put a color literal into
  a component; a new role needs a value in every theme (`docs/PlanThemes.md`). `DARK_AMBER` is the
  default and the former look; the other built-in themes are in `theme/presets.rs` (`BUILTIN`,
  ids `dark-amber`, `dark-blue`, `graphite-green`, `light`, `high-contrast`, `starship-console`,
  `studio` — with their own `Shapes`, `STARSHIP_SHAPES` and `STUDIO_SHAPES`; `LIGHT_SHAPES` only raises
  `meter_peak_opacity`), each held to WCAG
  contrast rules by its tests. The choice is the ⚙ dialog's Themes tab
  (`components/theme_settings.rs`, tiles drawn in each theme's own tokens), saved globally as
  `window.json` `theme`, set before the first frame (`theme::apply_startup`; unknown id → Dark
  Amber); `LM_THEME=<id>` overrides it without saving (tests, screenshots). User themes:
  `~/.config/jammeeter/themes/*.toml` (`theme/user.rs`: `name`, `base`, `[colors]` role =
  `#RRGGBB[AA]`, partial files fill from `base`; errors per line, only a TOML syntax error makes
  a file unusable), id `user:<file stem>`; the examples in `Manual/themes/` are embedded
  (`user::BUNDLED`) and copied there at start (`install_bundled`, record `themes/.bundled` = file + FNV-1a
  hash of the installed version; an unchanged file — recorded hash or `user::FORMER` — is replaced
  by a newer bundled one, an edited one never, a deleted one stays deleted; the Themes tab's
  EXAMPLES button = `restore_bundled` also brings deleted ones back), read at start, on opening the tab and by RELOAD;
  EXPORT writes the current theme complete (`Tokens::DOCS` as comments, plus `[shape]` from
  `SHAPE_FIELDS`). `[shape]` sets single `Shapes` fields over the base's (`set_shape`, errors
  list the allowed values). Manual: `Manual/Themes.md` (German `Manual/de/Themes.md`).
  `App::theme()` builds iced's palette from the tokens (`base_*`). Shapes likewise: radii and
  border widths come only from `crate::theme::s()` (`theme/shapes.rs`, `radius_small` 2 /
  `radius_mid` 3 / `radius_large` 4 / `radius_dialog` 6, `border` 1; `SHAPES_DEFAULT` = the
  classic look plus LED meters everywhere (`meter: MeterStyle::Led`), every classic theme uses
  it). Shapes change no geometry (paddings, heights) except the declared size fields:
  `strip_width`/`bus_width` (60–200 px, default 120; `strip_rack` sizes the window from them,
  `App` resizes on theme select/reload), the channel-area gaps (BUG-040: `hardware_spacing`,
  `hardware_channel_spacing`, `virtual_spacing`, `virtual_channel_spacing`, `bus_spacing` = right edge,
  `bus_a_spacing`, `bus_b_spacing`, `bus_ab_spacing`; buses are an A row and a B row,
  `strip_rack::bus_group_width`; `size_for_counts` takes `(a, b)` bus counts). Shapes come in three
  layers per view (`theme::set_layers`, `CURRENT_SHAPES: [&Shapes; 3]`, `s()` = the layer of
  `theme::set_density(Density::layer())`, `shapes_for(layer)` for sizing another view): normal =
  `[shape]`, compact = `[shape]` + `[shape.compact]`, ultra = `shapes::ultra_layer` (strip/bus only
  as wide as padding + meter + scale + fader: 84/94 by default) + `[shape.ultra]`
  (`user::LAYERS`, `UserTheme.layers`; EXPORT writes only the differences). Section order (BUG-044):
  `strip_sections: [u8; 6]` / `bus_sections: [u8; 4]` (permutations of `shapes::STRIP_SECTIONS` /
  `BUS_SECTIONS`, TOML lists of names, missing ones appended); `input_strip::view` and
  `bus_strip::view` push their parts in that order, compact views still drop sections 2+ (input:
  functions/knobs/color/apps; bus: knobs/buttons), the input separator follows the fader section. Switching the view with ↔
  on resizes the width too, `meter_width` (stereo meter, default 10), `knob_size` (20–48, default 28: `knob.rs` scales
  radii and pointer by `knob_size / 28`, widget width ≥ 46, `knob::learn_split()`), `fader_well_width` and
  `fader_scale = false` (scale width goes to the fader inside the strip). Meters: background
  `meter_bg`; the area between RMS and peak is the zone color at `Shapes::meter_peak_opacity`
  (`MeterPeak::Opacity`) or the roles `meter_peak_low/mid/high/clip` (`MeterPeak::Colors`,
  `meter.rs::palette`); unlit LEDs `meter_unlit_opacity`. `meter_mode` (BUG-041, `MeterMode`): `Rms`
  (default, as before) or `Peak` (the peak is the bright part, RMS a 2 px line in `meter_rms_line`);
  the held peak line is `meter_hold` (opaque: `ink` at 85 % on `meter_bg`, derived in user themes). A user theme that sets `panel_deep` or a
  zone color but not these roles derives them (`user::derive_roles`, likewise `control_text`/`accent_text`/`mute_text`/`solo_text` from `control`/`accent`/`text_on_color`). `fader_well` (Studio) draws a
  sunken frame (`fader::draw_well`) and the fader inside it, `WELL_INSET` shorter; `fader::travel`
  is the value ↔ y mapping shared by fader, click handling and `scale.rs`. With the well, `grip` or a
  cap image, bus faders draw at `fader::INPUT_WIDTH` (centered), so all faders look the same size.
  `fader_well_width` (0 = that width) sets the well's width and widens the fader widget if needed
  (`fader::widget_width`; buttons beside it shrink); `fader_cap_width` (0 = style default) sets the
  `classic`/`pill`/`grip`/image cap width (`fader::cap_width`, clamped to the room); with the well it
  may exceed `fader_well_width`: the drawing area is the wider of both (`fader::well_region`), the well
  centered in it, the cap sticking out. `fader_travel_inset` (< 0 = "auto": the cap is clamped into
  the track, its middle stops short of the end marks) set to px: `travel` moves the end marks in by
  half the cap height (`cap_half`), the cap middle always sits on the value (`fader::Map`, no clamp)
  and sticks out over track/well, which end that many px beyond the marks (`track_span`, BUG-028).
  Text: never `iced::widget::text` — use `crate::theme::text` (theme font; pure symbols such as
  × + ⚙ stay in the system font) and `crate::theme::label` for fixed captions (upper case when
  `Shapes::uppercase`; names, paths, messages stay as they are). `pick_list`/`text_input`/
  `checkbox` and canvas texts take `.font(crate::theme::font_or_default())`; numbers stay
  `Font::MONOSPACE`. The condensed font (Antonio, SIL OFL, `crates/gui2/assets/fonts/`) is
  embedded (`theme::FONT_BYTES`); `packaging/stage.sh` installs its license.
  Control variants (`theme/style.rs`): control buttons wrap their style in
  `theme::style::filled(..)` (`filled_block` for tall tiles) — unchanged for `ButtonStyle::Outline`,
  for `Filled` the outline's border color becomes the fill; `pill` rounds them.
  `[images]` (`theme/images.rs`, user themes only): SVGs relative to the theme file, `knob` (rotated
  by `Svg::rotation`, pointer up = middle), `knob_back` (static), `knob_back_lit` (static, shown only in the pie slice from the range start —
  bipolar knobs: from the top — to the value, dimmed while bypassed: `Image::sector` wraps the SVG in a
  `clipPath`, one handle per degree pair and theme generation), `fader_cap` (fader width, height
  from the aspect ratio); loaded and checked with usvg in `user::scan`, active ones via
  `theme::images()`; they override `[shape]`. Bundled SVGs: `user::BUNDLED_FILES`
  (`Manual/themes/vintage-console/`, `Manual/themes/led/`, installed like `BUNDLED`; bytes via
  `include_bytes!`, so fonts work too: the LED theme ships only `UbuntuSans-Bold.ttf`, the weight
  its SVGs use, plus `UFL-1.0.txt`, which `stage.sh` also installs into `share/doc/jammeeter/fonts/`).
  `Manual/themes/vintage-console-full.toml` lists every option (all roles, `[shape]`, `[images]`,
  `[buttons_…]`; unused ones commented with the value that applies); a test fails when a new option
  is missing there or its colors/shapes/images stop matching `vintage-console.toml`.
  Button groups (`theme/buttons.rs`, user themes only, BUG-030): `[buttons_target]` (A1 … B2),
  `[buttons_control]` (M, S, SYNC; bus UPMIX, NET, M), `[buttons_function]` (EQ, DYN, FX), each
  `align`, `font_size`, `text_active/inactive/hover`, `image_active/inactive/hover` (SVG stretched
  to the button; hover → inactive fallback). Buttons build their content with
  `buttons::face(group, active, caption)` (alignment; with images a `Canvas` underneath picks the
  variant from the cursor) and wrap the style as `buttons::style(group, active, style::filled(..))`
  (text colors; with images no background/border/shadow); size via `buttons::font_size(group, default)`.
  BUG-037: `height` ("auto" = picture aspect at the button width, or px; `buttons::length` for the
  button, `height_at` for the input strip's button column sums), `text_area` (viewBox coordinates;
  `Face` is a custom widget that draws the state SVG and lays the caption into that rect),
  `[buttons_….replace]` (caption → text, "" hides; key pattern `"A{n}"` matches any number, `{n}`/
  `{text}` in the value, exact keys win: `Look::caption`; `face(g, active, original, make)`),
  `width` (px, at most; narrower when the room is) + `position` (left/center/right in its room):
  `buttons::place(g, element)` wraps the button (input strip column: outside the MIDI learn frame;
  rows: each button in its share), `height_at` uses the smaller width, `spacing` (gap between
  neighbours of the group, `buttons::spacing(g, default)`: routes 4, M–S and bus row 4, EQ/DYN/FX 8;
  `button_items` uses it for the column sums), and an SVG
  element `id="label"` receives the caption (`with_label`, handles cached per theme generation;
  then no overlay caption). iced's SVG renderer only knows system fonts, so `text_to_paths` turns the
  labeled SVG's text into paths with usvg and our own fontdb (`theme_fonts`: system fonts +
  embedded Antonio + `Buttons.fonts` = `.ttf/.otf/.ttc` in the folders of the button pictures);
  `set_generic_families` points that fontdb's sans-serif/serif/monospace at installed families
  (fontdb maps "sans-serif" to fontconfig's last preference even when it is not installed, and
  the text came out empty; usvg appends `serif` to every list, so unknown names land there too).
  Never edit the SVG text for fonts: a string rewrite broke CSS with `&apos;` (0.15.2). Captions are single-line,
  clipped to the button. `buttons::NONE` is a `static` (Look holds a Vec).
  Active set via `theme::buttons()`; EXPORT appends the sections.
  `ButtonStyle::Glow` (`style::glow`): raised gradient + drop shadow; a button whose outline
  border is colorful (chroma ≥ `LIT_CHROMA`) counts as on, is filled in that color and glows
  (colored `Shadow`). Raised canvas styles `KnobStyle::Dome`, `CapStyle::Grip` shade theme colors
  with white/black (`components/plastic.rs`: `shade`, `linear`). Dialog titles use
  `theme::style::title(..)` (`HeaderStyle`); `Shapes::knob` (`Arc`/`Bar`/`Ring`, `knob.rs::draw_bar`/`draw_ring`),
  `fader_cap` (`Classic`/`Pill`/`Round`: wide track, round knob with the dB value/`Track`: wide track filled in `control` up to the value, the fill's top rounding is the knob, `fader.rs::draw_track`), `meter` (`MeterStyle`: `Bar`/`Led`/`LedFramed`/`LedRound`/`Gradient`/`Line`/`Blocks` (`Leds::BLOCKS`, rounded end caps, no trough, no tick lines); TOML `meter_style`,
  the old `meter_segmented` is still read) switch the canvas drawings; `route_arrow` puts ▶ before A1 … B2; `tabs` (`TabStyle::List`/`Blocks`: settings tabs as flush color blocks in `tab_block`/`tab_block_active`, text `text_on_color`; `settings_dialog::tab_block`); `fader_readout = false` blanks the dB line under the fader (height kept); `fader_scale = false`
  drops the scale and gives its width to the fader (`scale::freed_width`; strip width kept). A text inside a
  `filled` button sets its color with `.color_maybe(style::label_color(c))`, so `Filled` can
  pick the readable one.
  `FrameStyle::Elbow` (`components/elbow.rs`): strips get colored bars top/left/bottom inside
  their padding (`elbow::strip`, frame under the content, strip name in the top bar in
  `text_on_color`; colors `frame_input`/`frame_bus`), dialogs a thin frame over the content
  (`elbow::dialog`, `frame_dialog`). The strip frame is `StripFrame`, a wrapper widget drawing two
  quads in the content's own layer (a `Stack` layer per strip made rendering miss the meter tick);
  the dialog frame is a `stack!` canvas layer. Neither changes a size.
  Group frames (BUG-045, `Shapes::group_frame` = `GroupFrame::Elbow`, Starship Console):
  `elbow::group(header, strips, color, left)` reuses `StripFrame` with `GROUP_TOP/LEFT/BOTTOM` bands
  (no left band = straight left edge, so a B frame can continue the A frame), the group header in the
  top bar in `text_on_color` (`strip_rack::plus_color`); roles `frame_hardware`, `frame_virtual`,
  `frame_bus_a`, `frame_bus_b` (user themes derive them from `frame_input`/`frame_bus`);
  `bus_frame_split` gives A and B their own frames ("Buses +A" / "+B"), `*_frame_left` drop the left
  bar. They add `group_extra_width(left)` per group and `GROUP_EXTRA_HEIGHT` (22 px) to the window.
  Each channel's own elbow frame takes `strip_frame_hardware`/`_virtual`/`_bus_a`/`_bus_b` (default
  `frame_input`/`frame_bus`; `frame_input` itself is no longer drawn directly).
  Canvases that rarely change (scale, dialog frame, fader, knob) draw through
  `components::cached::Cached` (redraw only when their key, `theme::generation()` or the size
  changes); meters redraw every tick.
- Branding: `Assets/` holds the vector originals, all one fill (`#fb6125`, `brand::SVG_ORANGE`):
  `TitlebarLogoText.svg` (the whole title-bar wordmark "jam|meeter" with a blue glow, 24 px =
  button height; `brand::recolor` swaps only the orange for `logo`, `brand::aspect` reads the
  viewBox; `TitlebarLogo.svg` is no longer used), `Logo.svg` (About page, READMEs, manuals), `Icon.svg` (program icon;
  `make icons` renders `packaging/icons/*.png` from it), `Taskicon.svg` (tray). gui2 embeds them
  (`crate::brand`) and tints them with the theme role `logo` (brand orange in every built-in theme).
- Input strips' button column (routes, M, S, SYNC; `input_strip::button_area`, `responsive`) shows
  a window with ▲/▼ arrows when it does not fit. Smooth scrolling: `ButtonScroll { pos, target }` in
  px per strip in `App::button_scroll` (session only, clamped in the view), arrows target the next
  button top (`step_target`), the wheel moves the target by px (a notch ≈ one button), the 33 ms
  tick `glide`s `pos` toward it; `components/clip_scroll.rs` shifts the full column by `pos`, clips
  it and hides the cursor from parts outside (a scrolled-away button must not take the arrow's
  click); `scroll_range`; the SYNC delay text
  sits in the dB readout row (`readout_row`), not in the column.
- The window self-sizes its width to the strip/bus population
  (`strip_rack::window_size`, `App::resize_window`) unless ↔ is off; it is resizable with
  a minimum size (BUG-008).
- `lm-engine`, `lm-dsp`, `pipewire`, and `libspa` are built at `opt-level = 3` even in dev
  profiles; the RT callback runs per-sample and debug builds starve audio otherwise. All other
  third-party crates get `opt-level = 2` in dev (`[profile.dev.package."*"]`): unoptimized iced/
  wgpu/lyon took 10–15 ms per frame instead of ~3 ms and window resizing lagged.
- `LM_FRAME_TIMING=1` (patch in `vendor/iced_winit`) prints per frame to stderr: relayout and
  `configure_surface` after a resize, update, draw, present in ms, plus `MESSAGES` (app update +
  rebuild of the UI per message batch). gui2 takes `Resized`/`Moved` out of the message stream
  (`defer_window_event`, a static) and handles the latest of each in the 33 ms tick: every message
  rebuilds the whole UI, a resize step alone only needs iced's relayout.
- Default-output takeover writes the `default.configured.audio.sink` metadata key. The
  metadata listener deliberately ignores values starting with `lm.` so the remembered
  hardware default (used for restore) survives while we are the default. The user's app
  assignments (`app_strips`, `stream_rules`) apply only while it is on (`queue_app_move`; switching
  on queues every running stream). Switching it off sets `target.object`/`target.node` = -1 on
  every stream linked into a virtual strip (`release_default_streams`, BUG-027): a stream with a
  target follows no default change, and WirePlumber's `state-stream` stores every written target
  per app (-1 clears it). While off, new streams of assigned apps are watched for 3 s
  (`app_release`) and released if WirePlumber restores an old target onto a virtual strip.
  `Shutdown` with it on does the same (`hand_back_default_output`: release streams, restore the
  hardware default; the setting stays) and quits only after a `core.sync` round trip
  (`Engine::shutdown_sync`, matched in the core `done` listener → `teardown`): metadata writes
  still queued when the loop quits never reach the server.
- Reference platform is **Ubuntu 26.04 LTS** (PipeWire 1.6, WirePlumber 0.5); the
  `Containerfile` builds that environment (`ARG UBUNTU=26.04`) for development and tests.
  Release packages are built on **Ubuntu 24.04** (glibc 2.39, PipeWire 1.0.5) in the same
  image with `--build-arg UBUNTU=24.04`, so they run on 24.04 and newer (the noble .deb's
  library names exist on 26.04 too). GitHub does it in `.github/workflows/release.yml`
  (tag `v<version>` = gui2's Cargo version → `make test`, `make release`, glibc ≤ 2.39 check,
  GitHub release; manual run = artifact only). `rust.yml` stays the 26.04 CI. The Flatpak
  (`packaging/flatpak/io.github.Blacki73.JamMeeter.yml`, `packaging/build-flatpak.sh`) is a parallel
  job on the Freedesktop SDK 26.08 (lilv stack as modules with Debian `mirror-urls`, sources
  fetched first with `--download-only` up to 3×; cargo with network), a `publish` job
  releases all three. The engine's core connection carries `media.category = Manager`:
  PipeWire marks a Flatpak client `pipewire.access = flatpak`, and WirePlumber
  (`access-default.lua`) grants such clients only `rx` (no links, no metadata) unless they are a
  manager. In the sandbox (`services::flatpak::app_id()` = `FLATPAK_ID`): the tray
  spawns without its own bus name (`disable_dbus_name`), autostart writes
  `<host config>/autostart/<id>.desktop` with `flatpak run` (`HOST_XDG_CONFIG_HOME`), plugins come
  from `/app/extensions/Plugins` (Flathub's `org.freedesktop.LinuxAudio.Plugins.*`) plus `~/.lv2`/
  `~/.clap`, the config is `~/.var/app/<id>/config/jammeeter`.
- Without a session manager (`make test-audio`, `own_device_ports()`), PipeWire ≥ 1.4
  applies `adapter.auto-port-config` only to a fully fixed follower format: a null sink
  without `audio.format`/`audio.rate`/`audio.channels` silently stays in convert mode
  with one mono `playback_1` port and no monitor, and no audio reaches the engine.
- Runtime deps that must exist on the machine: PipeWire ≥ 1.0 + WirePlumber + liblilv
  (the app links lilv for the user plugins). LV2 plugins are optional (`lsp-plugins-lv2`
  suggested). (`LM_ENGINE` is gone; there is one engine.)
- Build dep: **lilv** development files (`pkg-config lilv-0` must succeed:
  `liblilv-dev` on Debian/Ubuntu, `lilv` on Arch, `lilv-devel` on Fedora/openSUSE) for
  `crates/lm-host` (LV2 host via `livi`). lm-host's tests and the plugin audio tests load
  `lsp-plugins-lv2`; the Ubuntu 26.04 LSP has the para EQ only as x16/x32 (no x8).
