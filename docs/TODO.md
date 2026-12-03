# TODO – Rust-Umwandlung linuxmeeter → gui2

Stand: 2026-12-02. Basis: AGENT.md (Umwandlungsplan), BUGS.md, docs/projektumwandlung-protokoll.txt
und docs/projektumwandlung-status.txt. Reihenfolge der Abschnitte = empfohlene Priorität.

## 1. Kritische Bugs in gui2 (siehe BUGS.md) – blockieren Funktionsgleichheit mit der alten Svelte-UI

- [x] **BUG-003** (vom Nutzer verifiziert 2026-12-02): Trackpad (Color-Pad) hatte keine Wirkung auf den Audio-Ausgang. Ursache: der
      `ColorChanged`-Handler in `crates/gui2/src/app.rs` setzte `strip.eq.enabled` nie auf
      `true` (anders als das Original `ColorPad.svelte`), daher blieb das EQ-Plugin per Bypass
      aus. Fix angewendet (2026-12-02) – **Verifikation auf echter Maschine mit PipeWire-Dev-
      Libs steht noch aus**, siehe BUGS.md BUG-003 und Protokoll-Eintrag 2026-12-02.
- [x] **BUG-006**: Audio-Settings-Dialog umgesetzt, unter Xvfb verifiziert (Nutzer-Bestätigung ausstehend).
- [x] **BUG-001**: EQ-Popup öffnet, unter Xvfb verifiziert (Nutzer-Bestätigung ausstehend).
- [x] **BUG-002**: DYN-Popup öffnet, unter Xvfb verifiziert (Nutzer-Bestätigung ausstehend).
- [x] **BUG-005**: Pegelanzeige – Bereich RMS→Peak wird jetzt gedimmt gefüllt (Sichtprüfung mit Signal ausstehend).
- [x] **BUG-004**: A1/A2/B1/B2/M/S rechts neben dem Fader, unter Xvfb geprüft (Nutzer-Bestätigung ausstehend).
- [ ] Nach jeder Behebung: BUGS.md aktualisieren (Ursache, Lösung, betroffene Komponenten,
      durchgeführte Tests dokumentieren; Eintrag erst entfernen, wenn verifiziert – siehe AGENT.md
      Abschnitt "Umgang mit bekannten Fehlern").

## 2. Build tatsächlich verifizieren

- [ ] `cargo check -p gui2` / `cargo build` auf einer Maschine mit den in CLAUDE.md gelisteten
      Laufzeit-Abhängigkeiten (PipeWire ≥ 1.0 + WirePlumber, `pkg-config`,
      `libpipewire-0.3-dev`) ausführen. In der Analyse-Sandbox nicht möglich – nur die reine
      Rust/UI-Kette (iced/wgpu) wurde dort bestätigt, nicht die PipeWire-FFI (`libspa-sys`).
- [ ] `cargo build --release` einmal durchlaufen lassen (Profilsettings in Cargo.toml bereits
      vorhanden: lto=thin, codegen-units=1, panic=abort).
- [ ] Manuelle Funktionsprüfung am echten Audio-Graph (`pw-dump`, `pw-link`) nach Bugfixes.

## 3. Alte Svelte/Tauri-Reste entfernen (Plan-Schritt 1, technisch noch offen)

- [ ] `src/` (Svelte-Frontend), `src-tauri/`, `package.json`, `pnpm-lock.yaml`, `node_modules/`,
      `vitest.config.ts` entfernen – **erst nachdem gui2 funktional gleichwertig ist**
      (Abschnitt 1 oben abgeschlossen), sonst verliert man die Referenzimplementierung für die
      offenen Bugs.
- [ ] Prüfen, ob `mockup/index.html` / `src/styles/tokens.css` (Design-Referenz laut CLAUDE.md)
      vorher nach `crates/gui2` übernommen werden muss, bevor `src/` gelöscht wird.

## 4. Build-/Projektkonfiguration auf reines Cargo umstellen (Plan-Schritt 4)

- [ ] Makefile ist noch komplett auf den alten Stack ausgelegt (`PNPM`, `pnpm tauri dev`,
      `pnpm tauri build`, `vitest`, `svelte-check`, Icon-Installation aus `src-tauri/icons/`).
      Muss auf `cargo run -p gui2`, `cargo build --release -p gui2`, `cargo test` umgestellt
      werden.
- [ ] CI-Konfiguration (falls vorhanden, z. B. unter `.github/`) entsprechend anpassen.
- [ ] Packaging/PKGBUILD (siehe `packaging/`) auf das neue Binary umstellen.

## 5. Tests

- [ ] `crates/gui2` hat aktuell **keine** Tests (anders als der verworfene `crates/gui`, der
      `tests/ui.rs` hatte). Mindestens Smoke-/Unit-Tests für Kernlogik (State-Updates, Routing,
      Param-Mapping) nachziehen.
- [ ] Bestehende `lm-engine`/`lm-protocol`-Tests (unverändert von der alten Architektur) weiter
      grün halten.

## 6. Dokumentation

- [ ] `CLAUDE.md` und `README.md` beschreiben noch die Tauri+Svelte-Architektur – nach Abschluss
      der Umwandlung auf `gui2`/iced aktualisieren.
- [ ] `docs/projektumwandlung-protokoll.txt` und `docs/projektumwandlung-status.txt` laufend nach
      jeder Änderung fortschreiben statt nachträglich zu rekonstruieren (siehe Eintrag
      2026-12-02 im Protokoll).

## 7. Nachgelagert – nicht Teil der Kernumwandlung

- [ ] `docs/ZukunftsplanNetzwerkAudio.md` (Netzwerk-Audio, separates Konfigurationsfenster) erst
      angehen, wenn Abschnitte 1–6 abgeschlossen sind – der Plan setzt eine funktionsfähige
      Mixer-GUI voraus, die er ausdrücklich nicht neu entwickeln will.

## Neue Engine: ein Mixer-Node + Plugin-Host (LV2, CLAP)

Plan: docs/PlanEngineEinzelnode.md (Entscheidung 2026-12-02: Variante B).

- [x] Phase 0: Spikes – pw_filter-FFI, null-sink-Adapter (Sink/Source), livi + LSP im RT-Callback, clack-host (2026-12-02, alle Go, siehe Plan Abschnitt 8)
- [ ] Phase 1: Kern – lm.engine, virtuelle Geräte, portgenauer LinkManager, Matrix, Meter im Callback (umgesetzt 2026-12-02, Container-Tests grün; Abnahme auf Nutzersystem offen)
- [x] Phase 2: Eingebaute LSP-Kette über eigenen LV2-Host (Gleichstand mit filter-chain) (2026-12-02; make test-audio auf dem Nutzersystem grün)
- [x] Phase 3: Umstellung, filter-chain/MeterTap entfernen, CLAUDE.md aktualisieren (2026-12-03, zusammen mit den eingebauten Effekten aus lm-dsp; Plan docs/PlanEigenePlugins.md Phase C)
- [ ] Phase 4: Nutzer-Plugins LV2 (Protokoll, Scan, Slots, Persistenz, gui2)
- [ ] Phase 5: CLAP
- [ ] Phase 6: Native Plugin-GUIs
- [ ] Phase 7: Latenzausgleich, Laufzeitüberwachung, Fehleranzeige
- [x] UI: „+“ bei Hardware/Virtual, „×“ zum Entfernen (2026-12-03; Abnahme auf Nutzersystem offen)
- [ ] Dynamische Busse („+“ bei Buses) – eigene Phase, siehe Plan §12
- [x] UI: virtuelle Kanäle per Doppelklick umbenennen (2026-12-03; Abnahme auf Nutzersystem offen)
- [x] SYNC: Ausgänge pro virtuellem Kanal synchronisieren, Latenzanzeige + Korrektur an A1/A2 (2026-12-03; vom Nutzer mit Bluetooth-Box abgenommen: SYNC + 34 ms auf A1)
- [x] DELAY-Drehregler (bipolar) neben LIM für die Zusatz-Verzögerung (2026-12-03; vom Nutzer abgenommen)
