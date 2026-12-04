# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A VoiceMeeter-style virtual audio mixer for Linux: Tauri 2 shell + Svelte 5 frontend +
a Rust PipeWire engine. Input strips (hardware capture or virtual sinks apps play into)
run gate → comp → EQ, feed a routing matrix, and land on four buses (A1/A2 → hardware
sinks, B1/B2 → virtual microphones). Everything runs in one PipeWire `pw_filter` node
(`lm.engine`); the effects are built-in Rust (`crates/lm-dsp`), no plugins needed.
Optionally each strip carries user LV2 plugins (FX, after the EQ, before the fader).
The GUI is native Rust/iced (`crates/gui2`); the Tauri/Svelte parts described below are
legacy.

## Commands

Use the Makefile; it is the canonical entry point. `make` with no target lists everything.

```sh
make app          # native GUI (crates/gui2, debug) against the live PipeWire graph
make test         # cargo test --workspace (no audio system; lm-host's tests need lsp-plugins-lv2)
make test-audio   # integration tests against a private throwaway PipeWire daemon
make check        # cargo check --workspace --all-targets
make build        # release binary -> target/release/gui2
make install-app  # build + install as `linuxmeeter` with desktop entry/icons (PREFIX=~/.local)
make release      # build + all packages into dist/: .deb and AppImage (packaging/README.md)
make graph        # headless engine REPL — `state`, `route 1 a1 0`, `gain 1 -6`, `meters 1`, `q`
```

Also available: `test-all`, `clippy`, `fmt`, `fmt-check`, `run` (already-built release
binary), `uninstall-app`, `clean`. Environment variables pass through from the command line:
`make app LM_DIAG=1`. The Makefile has no pnpm/Tauri targets any more: the
Svelte/Tauri frontend (`src/`, `src-tauri/`) is legacy, outside the Cargo workspace and has no
`package.json`; `src-tauri/icons` is still what `install-app` installs.

`LM_DIAG=1` (gui2) additionally writes `linuxmeeter-diag-<UTC>.log` into the current
directory: engine logs at debug (target `lm_diag`: `default.*` metadata, new streams,
`lm.engine` driver/quantum and skipped/slow cycles) plus system snapshots (pactl,
pw-dump excerpt with port latencies, pw-top, wpctl, WirePlumber journal) at 5 s, 20 s,
then every minute. See `crates/gui2/src/diag.rs`.

`LOG` sets `RUST_LOG` for `app`, `graph`, and `run`; it defaults to `info`, so
`make app LOG=debug` or `make graph LOG=lm_engine=debug` for tracing detail. `CARGO` is
overridable the same way.

## Testing

Three layers, in ascending order of what they need:

**`make test` — pure logic, no audio system.** Rust unit tests live in `#[cfg(test)]`
modules beside the code (`params`, `links`, `meter`, `persist`, `mixer::dsp`, `mixer::fx`,
`lm-dsp`, `lm-protocol`, `lm-host`, gui2). The legacy `src/**/*.test.ts` vitest suite is no
longer run by the Makefile. Between them they pin the things that are silently wrong rather
than loudly broken: `match_ports` channel pairing, the mixing matrix and its ramps, effect
responses measured against the curves the GUI draws, profile migration, meter dBFS
arithmetic, the camelCase IPC contract with `types.ts`, and the fader taper.

**`make test-audio` — real PipeWire, real samples.** (The `mixer_*plugin*` tests insert
LSP's parametric EQ as a user plugin and fail if `lsp-plugins-lv2` is missing.)
`scripts/with-test-daemon.sh` starts a *private* daemon: its own socket in a temp runtime
dir, one null sink, no session manager, `XDG_CONFIG_HOME` redirected so profiles never
touch `~/.config/linuxmeeter`. `crates/lm-engine/tests/audio.rs` then runs the real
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
- **`crates/lm-engine`** — all PipeWire code. Deliberately Tauri-free so it runs headless
  under `examples/`.
- **`src-tauri`** — thin shell: `#[tauri::command]` wrappers that forward to the engine,
  an event-pump thread, tray icon, autostart, close-to-tray.
- **`src/`** — Svelte 5 (runes) frontend, vanilla CSS.

### The engine thread

`lm_engine::engine::spawn()` starts one thread owning a PipeWire main loop. It is the
sole owner of all audio state. Communication is strictly:

- in: `pipewire::channel::Sender<EngineCommand>` (attached to the loop)
- out: `std::sync::mpsc::Receiver<EngineEvent>` → pumped into webview events
  (`state_changed`, `meters`) by a thread in `src-tauri/src/main.rs`

Never reach into engine internals from the Tauri side; add an `EngineCommand` variant.

### Graph construction

The graph is built once, after the registry's initial enumeration completes
(`core.add_listener_local().done(...)` → `build_graph`). It is one `pw_filter` node
`lm.engine` (`mixer/node.rs`, a small FFI shim — pipewire-rs 0.10 has no safe wrapper)
with mono ports `strip.<id>.FL/FR` in and `bus.<a1|a2|b1|b2>.FL/FR` out, plus one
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

The engine node's ports are fixed at creation, so adding or removing a strip recreates
`lm.engine` (`mixer_install_node`); the virtual devices stay, the LinkManager relinks the
new ports, and every parameter is published again. Changing a strip's capture device or
an A bus's target is only a relink (`mixer_relink_strip` / `mixer_relink_bus`).

### Routing (`links.rs`)

`LinkManager` holds a set of desired `(output node name, input node name)` routes and
reconciles them against the live `GraphModel` on every relevant registry event. It
computes the full wanted set and diffs — it does not apply incremental deltas, because
port arrival is racy. Links are created with `object.linger=false`, so dropping the proxy
tears the link down.

`match_ports` is channel-strict (FL→FL) with two deliberate fallbacks: pairing in channel
order when no channel matches (one side `UNK` before format negotiation, or a "Pro Audio"
device with AUX0/AUX1: `channel_order` = speaker position or AUX number, then the
node-local `port.id` (`PortInfo.index`), then the global id — never the global id alone,
BUG-019), and mono fan-out only for a *single*-port output. Do not loosen the fan-out rule — a stereo node briefly has one port
during arrival, and fanning out then cross-links FL→FR.

### Parameters

Strip and bus parameters never travel as PipeWire pods: they are atomics shared with the
RT callback. Gain/mute/solo/routes go through `MixControls` (`mixer_sync`, ramped in the
callback); effect parameters through `mixer::fx::ParamBank`s (see "Built-in effects").
`params.rs` only builds and parses `channelVolumes` pods for the *application* streams'
volume (`SetStreamVolume`) and converts dB ↔ linear.

Every `lm.*` node sets `state.restore-props: false`; without it WirePlumber's
restore-stream would overwrite their properties as nodes appear.

### Metering

The RT callback accumulates peak + sum-of-squares per strip and bus into a `MeterAccum`
(`meter.rs`, atomics); the 30 Hz engine timer drains them all into one batched
`MeterFrame` (`app.strips`, then `app.buses` order). No capture streams, no links, no
session-manager cooperation.

On the frontend, **meter data never touches Svelte reactive state**. Frames land in a
plain `Map` in `src/lib/state/meters.ts`; a single shared `requestAnimationFrame` loop
advances ballistics (attack/decay, 1.5 s peak hold, clip latch) and calls each registered
canvas renderer. Keep it that way — routing 30 fps × N strips through runes destroys
frame time.

**The render loop is idle-driven, and that is load-bearing.** Each meter is its own
canvas, so every repaint is a Skia GPU pass; drawing all of them unconditionally at
display refresh cost ~45% of a core by itself. Four rules keep it cheap, and all four
are needed:

- capped at `MAX_FPS` (30, matching the engine's drain rate — anything faster only
  interpolates between frames that already arrived);
- only meters whose displayed values actually moved are redrawn (`MeterState.dirty`);
- when a tick draws nothing the loop *stops*, and `ingestFrame` / `markDirty` restart it;
- it does not run while `document.hidden`.

Movement is judged against `EPSILON_DB` (0.1 dB — sub-pixel at the rendered scale), which
is what stops noise-floor jitter from waking the loop on a silent mixer. The peak and
peak-hold attacks compare with `>=`, not `>`: with `>` a steady tone decays one frame and
re-attacks the next, flickering forever and never letting the loop settle.

Anything that clears a canvas outside the loop (backing-store resize, coming back from
off-screen) owes a `markDirty(key)` — the loop will not repaint it otherwise.

Symmetrically on the backend: `EngineCommand::SetMetersEnabled` gates the 30 Hz drain,
and `src-tauri/src/main.rs` turns it off whenever the window is hidden. Every emitted
frame costs a `webkit_web_view_run_javascript` (Tauri emits events by compiling a fresh
script string), so a mixer parked in the tray should not be producing them. Audio is
unaffected either way — the accumulators keep filling, which is why re-enabling drains and
discards first rather than opening on a stale latched peak.

### Frontend state

`src/lib/ipc.ts` is the **only** file that talks to the backend; everything else imports
`ipc`. Outside Tauri (or with `VITE_MOCK=1`) it swaps in `src/lib/mock.ts`, a simulated
backend whose meters respond to real gain/mute/solo/routing — that's what makes
`make dev` a usable design environment. Any new IPC call must be added to the `Ipc`
interface, the Tauri impl, **and** the mock.

`mixer.svelte.ts` is optimistic: local state updates immediately, then forwards. Fader
drags throttle to one IPC call per animation frame; while a drag is active, incoming
backend state echoes are ignored for that target so the fader doesn't fight itself.
Gain commands intentionally emit no `State` event from the engine for the same reason.

`src/lib/types.ts` mirrors `lm-protocol` (serde renames to camelCase at the boundary).
**Change both together** — nothing checks this for you.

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
reloads when the generation moved. Order: gate → compressor → EQ → fader; buses: fader → limiter.
The limiter's 1.5 ms lookahead delays every bus, also when it is off; matrix unit tests therefore
build the core without limiters (`plain()`). The gate's depth is `GateParams.range_db` (default
−24 dB, the former LSP behaviour; −90 = silent).

The EQ panel's live analysis: `EngineCommand::SetAnalyzer` points the RT tap
(`dsp::Analyzer`, mono atomics before the EQ and after it) at one strip;
the 30 Hz tick turns it into an `EngineEvent::Spectrum` (`mixer/spectrum.rs`, own radix-2
FFT, 4096 points, 160 log-spaced dBFS values). The same tap feeds the DYN panel's two graphs
(gate, compressor): peak before the chain (`Analyzer::dyn_in`), after the gate (`dyn_mid`)
and at the EQ input (`dyn_out`), drained every tick into `EngineEvent::Dynamics`. gui2 sends
`SetAnalyzer` only while an EQ or DYN panel is open.

### User plugins (FX, `docs/PlanEigenePlugins.md`)

Per strip, an ordered list of installed LV2 effects (`StripState.plugins`,
`PluginSlot`, stable `slot_id`) runs after the EQ (and the analyzer tap) and before the
fader. Pieces:

- `lm-host` (livi + lilv): `Host::full_scan()` and `Host::catalog()` run on a background
  thread at engine start (~3 s); the engine picks the result up in `plugin_tick` and
  emits `PluginCatalog`. Stereo 2→2 and mono 1→1 effects without CV/side-chain inputs are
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
  connection: our top-level is the UI's `ui:parent`, idle at 30 Hz, no
  `instance-access` (the UI never touches the DSP instance). Values cross as symbols and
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

### Persistence

TOML under `~/.config/linuxmeeter/`: `config.toml` (last profile) and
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
virtual devices whose node name *and* description ("LM <label>") are unchanged (apps keep
playing into them), clears all routes, then `adopt_profile` + `build_mixer(keep)` as at
start. gui2: `components/profile_menu.rs` under the profile button.

gui2's own window settings live in `window.json` (`services/window_prefs.rs`): `auto_width`
(↔ in the title bar; off = `resize_window` never resizes, the dragged width is kept and used
at start) and that width, and `compact` (↕: input and bus strips drop everything below fader
and dB readout; the rack is `strip_rack::COMPACT_HIDDEN_HEIGHT` 270 px lower, `min_window_size`
too; toggling resizes the window by that amount). The start height is fixed
(`strip_rack::WINDOW_HEIGHT` 566 + 104 = 670 px, compact 400).

## Conventions and gotchas

- **`mockup/index.html` is the living design spec**; `src/styles/tokens.css` is the
  ported single source of truth for color/layout. Accent is amber `#FFB020`. Use the
  tokens, don't hardcode colors.
- The window is **non-resizable** and self-sizes: `StripRack.svelte` measures its groups
  and calls `setContentSize` whenever the strip/bus population changes.
- Tauri 2 window APIs silently no-op without `src-tauri/capabilities/default.json`
  granting `core:window:allow-*`. Don't remove or trim that file.
- WebKitGTK caches Vite modules across dev-server restarts and renders the UI unstyled;
  `beforeDevCommand` in `tauri.conf.json` wipes `~/.local/share/com.stacksloth.linuxmeeter/WebKitCache`
  for that reason (legacy Tauri frontend only).
- The Tauri dev watcher does not reliably restart after an external `cargo build` —
  restart `make app` after Rust changes when behavior looks stale.
- `lm-engine`, `lm-dsp`, `pipewire`, and `libspa` are built at `opt-level = 3` even in dev
  profiles; the RT callback runs per-sample and debug builds starve audio otherwise.
- Default-output takeover writes the `default.configured.audio.sink` metadata key. The
  metadata listener deliberately ignores values starting with `lm.` so the remembered
  hardware default (used for restore) survives while we are the default.
- Reference platform is **Ubuntu 26.04 LTS** (PipeWire 1.6, WirePlumber 0.5); the
  `Containerfile` builds that environment (`FROM ubuntu:26.04`) for development, tests
  and `make release`.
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
