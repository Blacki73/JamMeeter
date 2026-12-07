# Plan: CLAP-Plugins im Mixer

Stand 2026-12-07. **Umgesetzt** (alle Schritte unten). Offen: Test mit echten CLAP-Plugins
(z. B. LSP-CLAP, Airwindows, Surge-Effekte) und ihren Fenstern auf echter Hardware/Desktop.

## Ziel

CLAP-Effekte laufen in der FX-Kette eines Kanals wie LV2-Plugins. Für den Anwender gibt es keinen
Unterschied: dieselbe Auswahl, dieselben Parameter im FX-Fenster, eigenes Plugin-Fenster, Zustand
und Werte im Profil, Latenz und SYNC, Lastwächter, Safe-Mode. Im Plugin-Browser lässt sich filtern:
alle / nur LV2 / nur CLAP.

Der CLAP-Host ist Teil der Anwendung, wird aber **nur geladen, wenn er in den Einstellungen
eingeschaltet ist** (⚙ → Plugins, global in `config.toml`, Standard aus). Dasselbe Muster gilt
später für VST3: jedes Format ist ein eigener Host mit eigenem Schalter.

## Protokoll (`lm-protocol`)

- `PluginFormat { Lv2, Clap }` (serde `lv2`/`clap`; später `Vst3`).
- Kennung eines CLAP-Plugins: `clap:<plugin-id>` (z. B. `clap:org.example.gain`). LV2-URIs bleiben,
  wie sie sind; `PluginFormat::of_uri` leitet das Format ab. Alte Profile laden unverändert.
- `PluginInfo.format` (`#[serde(default)]` = `Lv2`).
- `AppState.plugin_formats: Vec<PluginFormat>` = eingeschaltete Formate,
  `AppState.plugin_scanning: Vec<PluginFormat>` = Scans, die noch laufen,
  `AppState.plugin_blocked: Vec<String>` = Plugin-Dateien auf der Sperrliste (s. u.).
- `EngineCommand::SetPluginFormat { format, on }`, `EngineCommand::RescanPlugins { format }`
  (CLAP: Cache und Sperrliste leeren, neu scannen).
- `ParamInfo.symbol` eines CLAP-Parameters = seine numerische Parameter-ID als Text. Gespeicherte
  Werte (`PluginSlot.params`) und `SetPluginParam` bleiben damit unverändert.
- `PluginSlot.state` eines CLAP-Plugins = Base64 des State-Streams (`clap.state`).

## Persistenz

`config.toml` `plugin_formats = ["lv2"]` (Standard; CLAP aus). Ist ein Format aus, bleiben seine
Slots im Profil, laufen nicht (Audio geht durch, `missing`) und zeigen im FX-Fenster
„CLAP ist in den Einstellungen ausgeschaltet“.

## Host (`crates/lm-host`)

`lm-host` wird der Plugin-Host für alle Formate: der bisherige LV2-Code bleibt, wo er ist; CLAP
kommt nach `src/clap/` (Crates `clack-host` + `clack-extensions` 0.2, MIT/Apache).

- **Scan** (`clap/scan.rs`, eigener Thread): `CLAP_PATH`, sonst `~/.clap`, `/usr/lib/clap`,
  `/usr/local/lib/clap` (rekursiv, `*.clap`). Je Plugin: Instanz anlegen, `audio-ports` und
  `params` lesen, `gui` (X11) prüfen, wieder zerstören. Passt wie bei LV2: Effekt (kein
  Instrument), Haupt-Ein- und -Ausgang mit 2/2 oder 1/1 Kanälen (1/1 → Dual-Mono wie LV2), keine
  weiteren Eingänge (Side-Chain). Parameter: versteckte, nur-lesbare und der Bypass-Parameter
  fallen weg; Stufen-Parameter → `Int`, 0…1 gestuft → `Toggle`, `IS_ENUM` mit Texten → `Enum`.
- **Cache + Sperrliste** (`<config>/plugin-cache/`): Ergebnis je Datei (Pfad, Größe, mtime) in
  `clap.json`, nur Neues wird gescannt. Vor jeder Datei schreibt der Scan `clap-scanning` mit
  ihrem Pfad; findet der nächste Start die Markierung noch, kommt die Datei auf
  `clap-blocked.json` (wird erneut versucht, wenn sie sich ändert, oder per „Neu scannen“).
- **Laufzeit** (`clap/plugin.rs`): `PluginInstance` bleibt auf dem Engine-Thread (CLAP-Main-Thread),
  der aktivierte Audio-Prozessor geht als `Insert` in die `InsertChain`. Parameter wie bei LV2 über
  Atomics: der RT-Thread schickt geänderte Werte als `CLAP_EVENT_PARAM_VALUE` in `process`, und
  Parameter-Events, die das Plugin selbst ausgibt (sein Fenster), landen in einem Ring zum
  Engine-Thread → `EngineEvent::PluginParam` und `PluginSlot.params`. Latenz aus `latency.get()`
  nach dem Aktivieren; `request_restart` (z. B. geänderte Latenz) baut die Kette des Kanals neu.
  Zustand: `state.save`/`load` auf dem Engine-Thread. `start_processing` beim ersten Lauf,
  `stop_processing` auf dem RT-Thread, wenn die Kette ausgetauscht wird (`Mailbox::install` mit
  Hook), danach `deactivate` + Zerstören auf dem Engine-Thread.
- **Plugin-Fenster** (`clap/gui.rs`): `clap.gui` mit API `x11`, eingebettet in ein eigenes
  Toplevel (wie LV2), sonst schwebend. CLAP verlangt alle GUI-Aufrufe auf dem Main-Thread: der
  Host bietet `timer-support` und `posix-fd-support`; ein 100-Hz-Timer der Engine pumpt sie
  (`ClapHost::pump`), solange ein CLAP-Fenster offen ist oder ein Plugin Timer/FDs angemeldet hat,
  dazu `request_callback` → `on_main_thread`.

## Engine (`crates/lm-engine`)

- `Hosts { lv2: Option<lm_host::Host>, clap: Option<ClapHost> }`; Scan je Format getrennt, beim
  Start nur für eingeschaltete Formate; der Katalog ist die Vereinigung.
- `LiveSlot.params`/`state` werden Enums (`SlotParams::{Lv2, Clap}`, `StateTap::{Lv2, Clap}`);
  `build_inserts`, `capture_plugin_states`, `open_plugin_ui`, `ui_tick` verzweigen nach Format.
- Format aus- oder einschalten: Host fallen lassen bzw. Scan starten, betroffene Ketten neu bauen.

## GUI (gui2)

- ⚙-Dialog: neuer Reiter „Plugins“ (`components/plugin_settings.rs`): Schalter je Format mit
  kurzer Erklärung, Zahl der gefundenen Plugins, „Neu scannen“, gesperrte Dateien.
- FX-Fenster: Filter `ALLE | LV2 | CLAP` über der Liste (nur eingeschaltete Formate, ausgeblendet
  bei nur einem), Format als Kürzel in jeder Zeile. Filterwahl gilt für die Sitzung.
- Neue Texte mit `tr!` in `locales/de.toml` und `locales/fr.toml`.

## Tests

- Unit: Protokoll-Format (Standardwerte, `clap:`-Kennung), Filter `matching`, Cache/Sperrliste,
  Parameter-Abbildung, Config-Standard.
- Test-Plugin `crates/lm-clap-testplug` (cdylib mit `clack-plugin`): Stereo-Gain mit gestuftem
  Parameter, Latenz und Zustand, dazu eine Mono-Variante. lm-host-Tests laden es direkt,
  `make test-audio` (`mixer_clap_plugin`) legt es über `CLAP_PATH` ab und misst −6 dB am Meter.
- Manuell: echte CLAP-Plugins mit Fenster (z. B. `lsp-plugins-clap`, Surge XT Effects, Airwindows
  Consolidated).

## Doku

`Manual/Channels.md` + `Manual/de/Channels.md` (FX-Abschnitt, Einstellungen), README-Funktionsliste
beider Sprachen, CLAUDE.md (User plugins), `make licenses`.
