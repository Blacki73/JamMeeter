# Plan: Engine mit einem Mixer-Node und eigenem Plugin-Host (LV2 + CLAP)

Stand: 2026-12-02 · Entscheidung: Variante **B** (eigener Plugin-Host im Mixer-Node), Formate
**LV2 und CLAP**. VST3 ist nicht Teil dieses Plans.

Kennzeichnung: **[ungeprüft]** = Annahme, die vor bzw. in Phase 0 bestätigt werden muss.

---

## 1. Ziel

- In qpwgraph/`pw-dump` sollen statt ca. 3 Nodes pro Strip/Bus nur noch erscheinen:
  - **ein** Mixer-Node `lm.engine` (alle Strip-Eingänge als Input-Ports, alle Bus-Ausgänge als
    Output-Ports),
  - je virtuellem Strip ein Ausgabegerät (Audio/Sink), in das Apps spielen,
  - je B-Bus ein virtuelles Mikrofon (Audio/Source).
- Beispiel 3 virtuelle + 1 Hardware-Strip, 4 Busse: heute ca. 24 `lm.*`-Nodes → danach 6.
- Pro Strip und pro Bus frei zuweisbare Plugin-Ketten (LV2, CLAP), unabhängig je Kanal.
- Die eingebaute Kette (Gate → Comp → EQ, Bus-Limiter) bleibt klanglich identisch, weil sie
  weiterhin aus den LSP-LV2-Plugins besteht – nur gehostet von uns statt von filter-chain.
- `lm-protocol` und gui2 ändern sich nur um die neuen Plugin-Funktionen; Meter, Fader, Routing
  bleiben aus GUI-Sicht gleich.

## 2. Vorbild und Abgrenzung

Vorbild ist Weir (https://github.com/Mourty/Weir): ein `pw_filter`-Node mit eigenem FFI-Wrapper
(`crates/engine/src/pw/filter.rs`), DSP/Matrix/Mixing im RT-Callback, virtuelle Geräte als
`support.null-audio-sink`-Adapter, Hardware von der App selbst direkt verlinkt.
Unterschied: Weir hat eigene Rust-DSP und hostet keine Plugins; wir hosten LV2/CLAP.
Nicht gelesen wurde Weirs Code für Adapter-/Link-Erzeugung (`crates/engine/src/pw/runner`).

## 3. Zielarchitektur

```
 Apps ──► lm.strip.1 (Audio/Sink, null-sink-Adapter) ─monitor─┐
 Apps ──► lm.strip.2 (Audio/Sink)                    ─monitor─┤
 HW-Mic ────────────────────────────────────────── direkt ────┤
                                                              ▼
                     ┌──────────── lm.engine (pw_filter) ───────────────┐
                     │ je Strip: [Gate][Comp][EQ][User-Plugins…] Fader  │
                     │           → Routing-Matrix (mit 10-ms-Rampen)    │
                     │ je Bus:   [User-Plugins…][Limiter] Fader         │
                     │ Meter: Peak/RMS je Strip/Bus in Atomics          │
                     └──────────────────────────────────────────────────┘
                        │ A1/A2 ─ direkt ─► HW-Sinks
                        │ B1/B2 ─────────► lm.bus.b1 / lm.bus.b2 (Audio/Source, Adapter)
```

### 3.1 Crates

| Crate | Inhalt |
|---|---|
| `lm-protocol` | + Plugin-Typen und -Befehle (Abschnitt 3.6) |
| `lm-engine` | Engine-Thread, Registry, LinkManager, Persistenz; **neu** `mixer/` (pw_filter-FFI, Port-Layout, RT-Prozessor, Matrix, Meter) |
| **`lm-host` (neu)** | Plugin-Abstraktion + LV2-Backend + CLAP-Backend, Plugin-Scan. Ohne PipeWire-Abhängigkeit → einzeln testbar |
| `gui2` | Plugin-Slots im Strip/Bus, Plugin-Browser, generische Parameteransicht |

### 3.2 PipeWire-Seite

- `pw_filter` per eigenem FFI-Shim (pipewire-rs 0.10 hat keinen sicheren Wrapper – wie
  `LoadedModule` in `filterchain.rs`). Flags: `PW_FILTER_FLAG_RT_PROCESS`; Node-Props:
  `node.name = lm.engine`, `media.category = Filter`, `node.autoconnect = false`,
  `node.always-process = true`, `state.restore-props = false`.
- Ports: Mono-F32 je Kanal, `port.name` stabil, z. B. `strip.3.FL`, `bus.a1.FR`, mit
  `audio.channel`. Ports werden beim Hinzufügen/Entfernen eines Strips/Busses dynamisch
  ergänzt/entfernt (`pw_filter_add_port`/`pw_filter_remove_port`) – kein Neuaufbau des Nodes.
  Port-Änderungen während der Node läuft: in Phase 0 geprüft, Hinzufügen ohne Unterbrechung (Abschnitt 8).
- Virtuelle Geräte: per `core.create_object("adapter", { factory.name =
  support.null-audio-sink, media.class = Audio/Sink | Audio/Source/Virtual, … })` im eigenen
  Kontext, damit sie beim Beenden verschwinden (Invariante: null `lm.*`-Nodes nach Exit).
  Node-Namen bleiben `lm.strip.N` und `lm.bus.b1`/`b2` → Profile, App-Zuordnungen und
  WirePlumber-Ziele der Nutzer bleiben gültig.
  Port-Richtung/-Anzahl eines null-sink-Adapters mit `Audio/Source/Virtual`: in Phase 0 geklärt,
  `input_*` rein, `capture_*` raus, nur mit `adapter.auto-port-config … monitor = true` (Abschnitt 8).
- Wechsel Hardware-Gerät eines Strips/A-Busses = nur Links umhängen, **kein Modul-Reload**
  mehr (heute `reload_strip`/`reload_bus` mit kurzem Aussetzer).

### 3.3 LinkManager

- Routen werden **portgenau**: `(Ausgangsnode, Port) → (Eingangsnode, Port)` statt nur
  Node-Paare. Das Diff-/Reconcile-Prinzip (gesamte Soll-Menge gegen `GraphModel`) bleibt.
- Strip→Bus-Links entfallen (Matrix im Callback). `match_ports` wird nur noch für
  Hardware ↔ Engine und Engine ↔ virtuelle Geräte gebraucht; die bestehenden Regeln
  (kanalstreng, kein Fan-out bei Stereo-Nodes in der Aufbauphase) bleiben gültig.

### 3.4 RT-Callback

- Pro Zyklus: Eingangspuffer je Strip holen → Strip-Kette → Fader/Mute/Solo → in alle
  gerouteten Busse summieren (Matrix-Koeffizienten, 10-ms-Rampen gegen Klicks) → Bus-Kette →
  Ausgangspuffer. Meter (Peak, Summe der Quadrate) in Atomics wie heute in `meter.rs`;
  der 30-Hz-Timer und `MeterFrame` bleiben → GUI unverändert. `SetMetersEnabled` bleibt.
- **Keine Allokation, kein Lock, kein Syscall im Callback.** Parameter kommen als
  unveränderlicher Snapshot (z. B. `arc-swap`) oder über eine lock-freie Queue.
- Plugin-Instanzen werden **außerhalb** des RT-Threads erzeugt/aktiviert und per Handoff in
  die Kette eingehängt; ausgehängte Instanzen werden außerhalb des RT-Threads freigegeben.
- `catch_unwind` um die Verarbeitung (wie Weir) fängt nur Rust-Panics, **nicht** Segfaults in
  C-Plugins – siehe Risiken.
- Abtastrate/Quantum: Plugins werden mit der Graph-Rate und einer maximalen Blockgröße
  (Quantum-Maximum, z. B. 8192) instanziiert; bei Ratenwechsel neu instanziieren.

### 3.5 Plugin-Host (`lm-host`)

Gemeinsames Trait, z. B.:

```rust
trait PluginInstance: Send {
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], frames: usize);
    fn set_param(&mut self, id: ParamId, value: f32);   // RT-sicher
    fn latency(&self) -> u32;
    fn save_state(&self) -> Option<Vec<u8>>;            // nur außerhalb RT
}
```

| | LV2 | CLAP |
|---|---|---|
| Crate (crates.io, Version 2026-12-02) | `livi` 0.9.0 (setzt auf lilv auf) bzw. `lilv` 0.3.1 / `lilv-sys` 0.3.0 | `clack-host` 0.2.0 + `clack-extensions` 0.2.0 (alternativ `clap-sys` 0.6.0) |
| Systemabhängigkeit | `liblilv-0` (im Container 0.24.14 installiert) | keine (dlopen der `.clap`-Datei) |
| Scan-Pfade | `LV2_PATH`, Standard `~/.lv2`, `/usr/lib/lv2`, `/usr/lib/x86_64-linux-gnu/lv2` | `CLAP_PATH`, `~/.clap`, `/usr/lib/clap` |
| Parameter | Control-Ports (Float) | `params`-Extension (IDs, Wertebereich) |
| Zustand | LV2 State-Extension | `state`-Extension |
| Latenz | `latency`-Control-Output-Port | `latency`-Extension |

Reife/RT-Tauglichkeit von `livi` und `clack-host`: in Phase 0 bestätigt (Abschnitt 8)
0.2 (API-Stabilität) – Gegenstand von Phase 0.

Die eingebaute Kette nutzt dieselben LSP-Plugins wie heute (Gate, Compressor,
`para_equalizer_x8_stereo`, Limiter), jetzt über das LV2-Backend. Die Port-Namen aus
`params.rs` bleiben gültig; LSP-Schwellen/Gains bleiben **linear** (`db_to_linear`).
EQ-Bandaufteilung 0–3 Nutzer-EQ / 4–7 Color-Pad bleibt.

### 3.6 Protokoll-Erweiterung (`lm-protocol` + gui2)

- `PluginFormat { Lv2, Clap }`, `PluginInfo { format, id (LV2-URI / CLAP-ID), name, vendor,
  params: Vec<ParamInfo> }`, `PluginSlot { slot_id, format, id, enabled,
  params: Vec<(ParamId, f32)>, state: Option<String /* base64 */> }`.
- `StripState.plugins: Vec<PluginSlot>`, `BusState.plugins: Vec<PluginSlot>`.
  Position der User-Plugins: Strip **nach** Gate/Comp/EQ, vor dem Fader; Bus **vor** dem
  Limiter (Limiter bleibt letzte Stufe als Schutz).
- Befehle: `ScanPlugins`, `AddPlugin { target, format, id, index }`,
  `RemovePlugin { target, slot_id }`, `MovePlugin { target, slot_id, index }`,
  `SetPluginEnabled`, `SetPluginParam { target, slot_id, param, value }`.
- Events: `PluginList(Vec<PluginInfo>)`, `PluginError { target, slot_id, message }`.
- Persistenz: Slots inkl. Zustand im Profil-TOML; `persist::sanitize` entfernt Slots, deren
  Plugin nicht mehr installiert ist, nicht stillschweigend, sondern markiert sie als fehlend.

### 3.7 Plugin-Oberflächen

Zuerst eine **generische Parameteransicht** in gui2 (Regler je Parameter). Native
Plugin-GUIs (LV2-UI über suil/X11, CLAP `gui`-Extension, eigenes Fenster) erst in Phase 6 –
unter Wayland mit X11-Plugin-Fenstern **[ungeprüft]**.

## 4. Phasen

Die alte filter-chain-Engine blieb bis Phase 3 lauffähig (Umschalten per `LM_ENGINE`). Seit
Phase 3 (2026-12-03, Abschnitt 14) gibt es nur noch die Einzelnode-Engine; `LM_ENGINE` wird
ignoriert.

| Phase | Inhalt | Abnahme |
|---|---|---|
| **0 Spikes** | (a) pw_filter-FFI mit Durchleitung, Ports sichtbar in qpwgraph/`pw-dump`; (b) null-sink-Adapter als Sink und als Source im eigenen Kontext; (c) `livi` lädt LSP-Gate und verarbeitet im RT-Callback; (d) `clack-host` lädt ein CLAP und verarbeitet | Kurzbericht im Protokoll; Go/No-Go je Crate |
| **1 Kern** | `lm.engine` mit Ports, virtuelle Geräte, portgenauer LinkManager, Matrix, Gain/Mute/Solo, Meter im Callback – noch ohne Effekte | `tests/audio.rs`: 0,5-Sinus → −6,02 dBFS Peak / −9,03 RMS; −12 dB Gain = −12 dB am Meter; Mute → Rauschboden; null `lm.*`-Nodes nach Exit |
| **2 Eingebaute Kette** | LV2-Backend in `lm-host`; Gate/Comp/EQ/Limiter (LSP) im Callback; alle bestehenden `Set*Params`-Befehle | Gate-Test aus `audio.rs` grün; EQ-/Comp-Wirkung messbar; Hörvergleich mit alter Engine |
| **3 Umstellung** | `mixer` wird Standard; `filterchain.rs`, `MeterTap`, `reload_strip`/`reload_bus` entfernt; CLAUDE.md aktualisiert | alle Tests grün; Nutzer-Abnahme am echten System |
| **4 LV2-Nutzer-Plugins** | Protokoll 3.6, Scan, Slots, Persistenz, Plugin-Browser + generische Parameteransicht in gui2 – Detailplan: `docs/PlanEigenePlugins.md` | Plugin hinzufügen/verschieben/entfernen ohne Aussetzer auf anderen Kanälen; Profil-Roundtrip |
| **5 CLAP** | CLAP-Backend in `lm-host`, Scan, Zustand | wie Phase 4 mit CLAP-Plugin |
| **6 Plugin-GUIs** | native LV2-UI- und CLAP-GUI-Fenster | Bedienung eines Plugins über seine eigene Oberfläche |
| **7 Robustheit** | Latenzausgleich zwischen parallelen Wegen (Verzögerung je Strip auf Maximum), Laufzeitüberwachung je Plugin (Plugin abschalten bei wiederholter Überschreitung), Fehleranzeige in gui2 | Test mit latenzbehaftetem Plugin (z. B. Limiter mit Lookahead): Strips phasengleich im Bus |

## 5. Tests

- Unit (`make test`): Matrix/Rampen, Port-Layout und -Namen, portgenaue Routen im
  LinkManager, Protokoll-Roundtrip der Plugin-Typen, Persistenz/Migration alter Profile
  (ohne `plugins`-Feld).
- `lm-host`: LV2-Tests gegen installierte LSP-Plugins (`lsp-plugins-lv2`); CLAP-Test gegen ein
  kleines Test-Plugin, das im Repo mit gebaut wird (Bau über `clack-plugin` in Phase 0 bestätigt),
  damit Tests nicht von installierten CLAP-Plugins abhängen.
- Audio (`make test-audio`): bestehende Messungen auf die neue Engine übertragen, plus
  „Plugin in Strip 1 ändert Strip 2 nicht“.
- Hinweis Container: Dort läuft PipeWire 0.3.65 (CLAUDE.md fordert ≥ 1.0). `pw_filter` gibt es
  auch in 0.3, Laufzeittests im Container sind trotzdem nur eingeschränkt aussagekräftig.

## 6. Risiken

| Risiko | Gegenmaßnahme |
|---|---|
| Absturz (Segfault) eines C/C++-Plugins reißt den ganzen Mixer mit; `catch_unwind` hilft nicht | Kurzfristig: bekannt machen, Plugin-Kette beim nächsten Start optional deaktiviert laden („abgesicherter Start“ nach Absturz). Langfristig optional: Nutzer-Plugins in separatem Host-Prozess (Send/Return wie Weirs externe Effekte) |
| Langsames Plugin → Aussetzer auf **allen** Kanälen | Laufzeitmessung je Plugin (Phase 7), Anzeige der Last in gui2 |
| Plugins allokieren/locken im RT-Thread | nicht verhinderbar; dokumentieren, betroffene Plugins in Anzeige markieren |
| `livi`/`clack-host` unreif | Phase 0 entscheidet; Rückfall `lilv-sys` bzw. `clap-sys` direkt |
| Port-Änderungen am laufenden pw_filter | Phase 0 prüfen; notfalls feste Port-Reserve je Strip/Bus |
| Abweichung von CLAUDE.md-Invarianten (null `lm.*`-Nodes nach Exit, `state.restore-props`) | in Phase 1 als Test festschreiben |
| Lizenz | LV2/lilv: ISC; CLAP: MIT; LSP-Plugins: LGPL-3 (nur dynamisch geladen) – vor Release prüfen **[ungeprüft]** |

## 7. Verhältnis zu offenen Bugs

BUG-001–007 betreffen gui2 bzw. die Parameterübergabe und gelten unabhängig von der Engine.
Empfehlung: offene Verifikationen (BUG-001/002/003/004/006/007) und BUG-005 vor Phase 1
abschließen, damit Fehler der neuen Engine nicht mit alten GUI-Fehlern verwechselt werden.
BUG-003 (EQ-Bypass beim Color-Pad) ist in der neuen Engine durch dieselbe Logik abgedeckt
und muss dort erneut getestet werden.

## 8. Ergebnis Phase 0 (2026-12-02)

Alle vier Spikes: **Go**. Code war in `spikes/` (eigener Cargo-Workspace, damit `make check`/`make test`
keine zusätzlichen Systempakete brauchen; am 2026-12-05 entfernt, steht in der Git-Historie). Container: PipeWire 0.3.65, LSP 1.2.5, lilv 0.24.14.

| Spike | Ergebnis | Messung |
|---|---|---|
| (a) `pw_filter` per FFI (`spikes/lm-spike/src/bin/filter.rs`) | Go. Node `lm.spike.engine`, Mono-F32-Ports mit stabilen Namen (`strip.1.FL`, `bus.b1.FR`), `PW_FILTER_FLAG_RT_PROCESS`, Zustände unconnected → paused → streaming. **Ports zur Laufzeit hinzufügen geht ohne Unterbrechung** der laufenden Ports (Aufnahme lückenlos). Nach Exit 0 `lm.*`-Nodes. | Durchleitung −6 dB: 0,5-Sinus → −12,04 dBFS, nach Zuschalten von strip.2 Summe −6,02 dBFS (exakt) |
| (b) null-sink-Adapter im eigenen Kontext | Go. Sink `Audio/Sink` und Mikro `Audio/Source/Virtual` per `core.create_object("adapter", …)`. Voller Weg App → Sink → Monitor → Engine → Mikro → Aufnahme funktioniert. | siehe (a) |
| (c) `livi` + LSP (`bin/lv2.rs`) | Go. Laden per URI, Steuerports per Symbol, Atom-Ports bedient. `run()` allokiert nicht (Code gelesen: nur `connect_port`, Plugin-`run`, Worker-Ringpuffer). | Gate aus/offen −6,02 dBFS, Gate zu −66,02 (= −60 dB Reduktion); Comp/Limiter wirksam; 6–15 µs je 256er-Block (Budget 5333 µs). Weltaufbau (`World::new`) ca. 2 s → nur beim Start, nicht im RT-Pfad |
| (d) `clack-host` (`bin/clap.rs`) gegen eigenes Test-Plugin (`spikes/lm-spike-clap`, `clack-plugin`) | Go. Laden, Aktivieren, Verarbeitung auf eigenem Thread, Parameter per `ParamValueEvent`, Deaktivieren/Entladen. Bau eines Test-Plugins über `clack-plugin` bestätigt. | Gain 0,25 per Event → −18,06 dBFS (exakt −12,04 dB) |

Befunde, die in Phase 1/2 einfließen:

- **Adapter brauchen `adapter.auto-port-config` mit `monitor = true`** – beim Sink, weil die Engine
  vom Monitor liest, und beim virtuellen Mikro, weil dessen Ausgänge (`capture_FL/FR`) sonst
  fehlen. Mit expliziter Angabe sind die Ports unabhängig vom Session-Manager (wie beim Meter-Tap).
  Mit WirePlumber auf dem echten System noch nicht getestet **[ungeprüft]**.
- Portnamen der Adapter: Sink `playback_*` (rein) / `monitor_*` (raus); Source/Virtual `input_*`
  (rein) / `capture_*` (raus).
- `livi` prüft `min/max_block_length` bei jedem `run`: beim Bau der Features das größte
  PipeWire-Quantum (bis 8192) als Maximum angeben oder Zyklen in Teilblöcke zerlegen.
- LSP-Limiter hat ab Werk `alr` (automatische Pegelregelung) = an, `boost` (Gain boost) = an und
  5 ms Lookahead. Mit Decke −12 dB lag der Ausgang bei −7,85 dBFS (boost an) bzw. −19,85 dBFS
  (boost aus). Die alte Engine setzt nur `th`/`rt`/`enabled`, verhält sich also gleich.
  **Entschieden (Nutzer, 2026-12-02): `alr` und `boost` fest aus** – in der alten Engine sofort
  umgesetzt (`filterchain.rs`, `control` im Limiter-Knoten), in Phase 2 ebenso im eigenen Host.
  Messung mit beiden aus: Decke −12 dB → −12,00 dBFS; Decke −1 dB → −6-dB-Signal unverändert.
  Lookahead (5 ms) bleibt; relevant für Phase 7 (Latenzausgleich).
- Spikes laufen im Container gegen PipeWire 0.3.65; auf dem Zielsystem (≥ 1.0) in Phase 1 erneut
  über `tests/audio.rs` prüfen.

## 9. Stand Phase 1 (2026-12-02)

Umgesetzt, zuschaltbar mit `LM_ENGINE=mixer` (Standard bleibt filter-chain bis Phase 3):

- `crates/lm-engine/src/mixer/dsp.rs` – `MixCore`: Strip-Gain (Fader · Mute/Solo) → Strip-Meter →
  Matrix in alle gerouteten Busse → Bus-Gain (Fader · Mute) → Bus-Meter → Ausgang. Jede Änderung
  mit 10-ms-Linearrampe. Ziele kommen als Atomics (`MixControls`), Puffer sind vorab angelegt
  (8192), längere Zyklen werden zerlegt. Keine Allokation/kein Lock im Callback.
- `crates/lm-engine/src/mixer/node.rs` – `MixerNode` (`pw_filter` `lm.engine`, Ports
  `strip.<id>.FL/FR`, `bus.<a1|a2|b1|b2>.FL/FR`), `virtual_device` (null-sink-Adapter
  `lm.strip.N` = Audio/Sink, `lm.bus.bN` = Audio/Source/Virtual, `monitor = true`).
- `links.rs` – Routen portgenau über `Endpoint { node, port_prefix }`; `match_ports` unverändert.
- `engine.rs` – `build_mixer`, `mixer_sync` (alle Gains/Mutes/Solo/Routen in die Atomics),
  Gerätewechsel = Links umhängen (`mixer_relink_strip`/`_bus`), Meter aus `MixControls`,
  Abbau bei `Shutdown` vor dem Beenden des Loops.
- Nicht in Phase 1: Gate/Comp/EQ/Limiter (Befehle werden gespeichert, wirken erst ab Phase 2);
  Strips hinzufügen/entfernen gibt es im Protokoll nicht, Ports entstehen beim Aufbau.

Abnahme: `make test-audio` – neue Tests `mixer_*` (5) im Container grün, 3× wiederholt:
0,5-Sinus → Strip und A1 −6,02 dBFS Peak / −9,03 RMS (±0,5); −12 dB Gain = −12 dB am Meter;
Mute/Route aus → < −60 dBFS; Solo; Graph = `lm.engine` + 3 Strip-Sinks + 2 virtuelle Mikros;
null `lm.*`-Nodes nach Exit. gui2 unter Xvfb mit `LM_ENGINE=mixer`: Pegel, Fader, Mute wirken.
Auf dem Nutzersystem (PipeWire ≥ 1.0 + WirePlumber) noch nicht getestet **[ungeprüft]** –
insbesondere, ob WirePlumber die Adapter-Ports oder Links zusätzlich anfasst.

## 10. Stand Phase 2 (2026-12-02)

Umgesetzt (weiter nur mit `LM_ENGINE=mixer`):

- **`crates/lm-host`** (neu, ohne PipeWire): `Host::lsp()` lädt das LSP-Bundle (≈1,8 s – fast alle
  installierten Plugins stammen aus diesem Bundle, deshalb kaum schneller als ein Vollscan),
  `instantiate(uri, rate)` → `Plugin` (RT-sicheres `run`) + `Params` (Atomics, vom Engine-Thread
  per Symbol gesetzt, vom RT-Thread vor jedem `run` übernommen). `Chain` = Plugins in Reihe,
  in place, vorab angelegte Puffer. EQ: x16 (seit 2026-12-03: 11 Panel-Bänder +
  4 Color-Bänder = 15), Rückfall x8 (dann nur Bänder 0–7). 9 Tests messen echte Wirkung an den installierten LSP-Plugins.
- **`mixer/dsp.rs`**: `Dsp` (alle Ketten für eine Rate) + `DspMailbox` (lock-freie Übergabe:
  Engine bietet an, RT hängt am Zyklusbeginn ein und parkt die alte Kette, Engine gibt sie frei;
  RT gibt nie etwas frei). Strip: Eingang → Gate → Comp → EQ → **Fader** (Effekte vor dem
  Fader, Schwellen wandern nicht mit dem Fader). Bus: Summe → Fader → **Limiter** (schützt, was
  den Bus verlässt). Ohne Kette: Durchleitung.
- **`engine.rs`**: Host lädt im Hintergrund-Thread; `mixer_dsp_tick` (30-Hz-Timer) baut die Ketten,
  sobald die Graph-Rate bekannt ist, neu bei Ratenwechsel, und gibt ausgehängte frei. Alle
  `Set*Params` schreiben in die Plugin-Params. Fehlt ein Plugin, läuft der Rest ohne es (Log).
- **`params.rs`**: eine gemeinsame Zuordnung Protokoll → LSP-Symbole (`gate_controls`, …,
  `LIMITER_FIXED` = alr/boost aus) für beide Engines.

Abnahme: `make test-audio` – 9 Mixer-Tests im Container grün (2× wiederholt), neu: Gate
schließt/öffnet, Kompressor senkt, EQ +6 dB bei 1 kHz, Limiter hält −12 dB am Bus ohne den
Strip zu verändern. gui2 mit `LM_ENGINE=mixer`: COMP über die Beschriftung senkt den Pegel
sichtbar und gibt ihn beim Ausschalten zurück.

Beobachtungen / Einschränkungen:

- **Einhäng-Lücke:** beim Einhängen einer neuen Kette (einmal ≈2 s nach Start, sonst nur bei
  Ratenwechsel) 6 ms Stille – frische Limiter-Instanz mit 5 ms Lookahead. Abhilfe (Überblenden
  alter/neuer Kette) gehört zu Phase 7.
- **Gate senkt nur um 24 dB** (LSP-Port `gr`, Werkseinstellung), schaltet nicht stumm. Gilt
  genauso für die alte Engine (setzt `gr` nicht). Ob gewollt: Nutzerentscheidung offen.
- **Gate-Haltezeit:** LSP 1.2.5 (Container) hat keinen Port `hold`; auf dem Nutzersystem ist er vorhanden (keine Warnung im Log, 2026-12-02). Beide Engines senden
  `hold` → dort wirkungslos. Ob neuere LSP-Versionen `hold` haben und die Haltezeit beim Nutzer
  wirkt, ist **[ungeprüft]**. Die neue Engine meldet einen fehlenden Port einmal im Log.
- Fader-Position relativ zu den Effekten in der alten Engine (Lautstärke am Capture-Node, also
  vermutlich vor den Effekten) ist **[ungeprüft]**; die neue Engine setzt den Fader bewusst
  nach die Effekte (siehe oben).
- Build braucht jetzt lilv-Entwicklungsdateien (CLAUDE.md ergänzt, Containerfile hatte sie schon).

## 11. Offene Designfrage: virtuelle Strip-Geräte und Latenz (2026-12-02)

Befund (BUG-018): Die virtuellen Strips sind `support.null-audio-sink`-Adapter; Apps spielen in
`playback_*`, die Engine liest `monitor_*`. PipeWire gibt Latenz grundsätzlich nicht über
Monitor-Ports weiter (audioconvert.c, recalc_latencies), und null-audio-sink kennt kein
ProcessLatency. Apps (Firefox) sehen daher 0 Latenz statt ≥1 Quantum + Gerätepuffer →
Ton läuft dem Video hinterher. Die alte filter-chain-Engine hat das Problem nicht.

Optionen:
- **A – eigener Sink-Knoten je virtuellem Strip** (pw_filter, media.class Audio/Sink,
  Eingänge playback_FL/FR, Ausgänge zur Engine, Kopie im Callback). pw_filter reicht Latenz
  mit dem Standardalgorithmus durch (keine Monitor-Ausnahme). Offen [ungeprüft]: ob
  WirePlumber 0.5 einen Nicht-Adapter-Knoten als Standardgerät/Linkziel aktiviert.
- **B – pw_stream als Sink je Strip** (wie filter-chain: Adapter, WirePlumber kennt das
  sicher). Übergabe an lm.engine im selben Zyklus muss gelöst werden (filter-chain-Muster
  nachlesen); sonst +1 Quantum und Taktfragen.
- **C – Latenz selbst melden**: Engine ermittelt die Latenz bis zur Hardware und setzt sie …
  scheitert an null-audio-sink (kein ProcessLatency, siehe oben) – verworfen.
Stand 2026-12-03: zurückgestellt – Nutzer kann den Versatz derzeit nicht nachvollziehen
(BUG-018 „zu beobachten“). Vor Phase 3 erneut bewerten.
Empfehlung: zuerst A im Container mit WirePlumber 0.4 und beim Nutzer mit 0.5 als Spike
prüfen; scheitert die WirePlumber-Aktivierung, B.

## 12. Kanäle hinzufügen/entfernen (2026-12-03) und spätere dynamische Busse

Umgesetzt (nur LM_ENGINE=mixer): `EngineCommand::AddStrip { kind }` / `RemoveStrip { strip }`,
`AppState::can_edit_strips`. Ein geänderter Strip-Satz baut nur `lm.engine` neu
(`mixer_install_node`: Ports sind beim Anlegen fest), die virtuellen Geräte der übrigen Strips
bleiben (Map nach Node-Name), Routen des LinkManagers verbinden die neuen Ports, die DSP-Kette
wird wie beim Start über `mixer_dsp_tick` neu gebaut. Folge: kurze Unterbrechung aller Kanäle.
Mögliche Verbesserung später: Ports dynamisch hinzufügen (pw_filter_add_port nach connect)
statt Neuaufbau.

**Offen – dynamische Busse** (Nutzerentscheidung 2026-12-03: „Erst nur Eingänge“): Busse sind
überall fest (`BusId`-Enum A1/A2/B1/B2, `BusId::ALL`, Profile `routes` nach BusId,
`dsp::BUSES = 4`, Routing-Bitmaske, UI-Routing-Knöpfe). Für „+“ bei Buses braucht es eine
eigene Phase: BusId → dynamische ID + Art (A/B), Profil-Migration, Matrix variabler Breite.

## 13. Ausgänge synchronisieren (SYNC, 2026-12-03)

Nutzerentscheidungen: pro Kanal (nicht global pro Bus); Latenz automatisch von PipeWire plus
Korrektur in ms pro Bus.

- **Quelle der Latenz:** Die Engine bindet die `bus.*`-Ports von `lm.engine` (Registry) und
  abonniert `SPA_PARAM_Latency`. Auf dem Nutzersystem (Diagnose-Log 2026-12-02) steht die Latenz
  des nachgeschalteten Geräts dort in Richtung INPUT (A1 → ALSA: `Input:q1.0`), B-Busse 0.
  Bewusst nicht über `pw_filter`-`param_changed`: ob 1.6.2 das dort meldet, war im Container
  (PipeWire 0.3.65, alle Latenzen 0) nicht prüfbar; die Port-Parameter sind das, was pw-dump zeigt.
  Gesamt = maxQuantum × Quantum + maxRate Samples + maxNs; pro Bus Maximum über FL/FR.
- **Rechnung:** `sync_delays_ms` – für jeden SYNC-Kanal: aktive A-Busse mit Gerät, Latenz_b =
  gemeldet + Korrektur; Verzögerung_b = max(Latenz) − Latenz_b. 1-s-Timer übernimmt Änderungen.
- **DSP:** pro Kanal ein Ringpuffer (post-fader, `MAX_DELAY_SAMPLES` = 96 000 = 2 s bei 48 kHz),
  jede Send liest mit eigener Verzögerung; Änderungen werden über einen Block überblendet.
  Speicher ≈ 0,8 MB pro Kanal.
- **Nutzersystem 2026-12-03:** Anzeige A1 (ALSA) 21 ms, A2 (Bluetooth-Box) 264 ms → der Weg über
  die Port-Parameter funktioniert mit PipeWire 1.6.2, bluez5 meldet seine Latenz. Ob 264 ms der
  hörbaren Verzögerung entspricht (Schätzung des Nutzers ~300 ms), ist offen → Korrekturfeld.
- **Später möglich:** automatische akustische Messung (Testton über Gerät, Aufnahme per Mikrofon).
- **Änderung 2026-12-03 (Nutzerentscheidung):** Das ms-Feld am Bus ist keine Latenz-Korrektur
  mehr, sondern eine **Zusatz-Verzögerung** dieses Ausgangs (`extra_delay_ms`, ersetzt
  `latency_offset_ms`): Verzögerung_b = max(gemeldet) − gemeldet_b + Zusatz_b, ≥ 0. Anlass:
  Nutzer trug 244 bei A1 ein, um A1 zu verzögern; als Korrektur hieß das „A1 ist auch 265 ms
  langsam“ → keine Verzögerung. Alte Profilwerte (`latencyOffsetMs`) werden bewusst verworfen.
- **Abnahme Nutzersystem 2026-12-03:** Mit SYNC und +34 ms Zusatz-Verzögerung auf A1 klingt die
  Ausgabe synchron. Damit liegt die hörbare Latenz der Bluetooth-Box bei ≈ 298 ms, gemeldet waren
  264 ms → bluez5 meldet hier ~34 ms zu wenig (ein Gerät, ein Codec; nicht verallgemeinert).

## 14. Stand Phase 3 (2026-12-03)

Umgesetzt zusammen mit den eingebauten Effekten (`docs/PlanEigenePlugins.md`, Plan „eingebaute
Effekte“ Phasen A–C):
- Gate, Compressor, 15-Band-EQ und Limiter laufen als eigener Rust-Code (`crates/lm-dsp`) im
  RT-Callback, statt als LSP über `lm-host`. Damit ist der Phase-2-Weg (LSP über eigenen
  LV2-Host) ersetzt: kein Plugin-Laden beim Start, keine 2-s-Verzögerung, keine Lücke beim
  Einhängen.
- Die Einzelnode-Engine ist die einzige. Entfernt: `filterchain.rs`, `MeterTap` (übrig bleibt
  `MeterAccum`), `reload_strip`/`reload_bus`, `set_props`/Props-Pods für Kanäle, die
  LSP-Abbildungen in `params.rs`, `EqBandKind::lsp_filter_type`, die Knotennamen-Helfer
  `control_node`/`out_node`/`in_node`/`tap_node`, `examples/spike.rs` und die acht
  filter-chain-Audiotests.
- `examples/graph.rs` ist jetzt ein REPL über `engine::spawn()`.
- Pakete: `.deb`, PKGBUILD und AppImage brauchen weder lilv noch `lsp-plugins-lv2`.

