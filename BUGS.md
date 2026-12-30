# Bekannte Fehler und Probleme

## BUG-001 - "EQ" Buttons auf kanälen funktionieren nicht.

- Status: Fix angewendet, unter X11 (Xvfb) am laufenden Programm verifiziert (2026-12-02);
  Bestätigung durch den Nutzer unter Wayland/KDE ausstehend.
- Priorität: Hoch
- Beschreibung:
  die ursprüngliche funktionalität des "EQ" Buttons ist in der Potierung von svelte auf gui2 nicht vorhanden. Ein klick auf den Button öffnet kein Popup mit dem Equilizer.
- Erwartetes Verhalten:
  Das klicken auf den EQ button sollte ein popup öffnen mit den zugehörigen einstellungsmöglichkeiten.
- Reproduktion:
  1. Mixer Starten
  2. Klick auf EQ Button eines Kanals (z.B. Virtual System)
- Ursache (gemeinsam mit BUG-002, durch Codelesen gegen den iced-0.14.2-Quelltext belegt):
  Nicht die Panel-Logik – `InputStripMessage::OpenEq/OpenDynamics` → `App.panel` → Scrim-Overlay
  in `App::view()` war bereits vollständig verdrahtet. Der Klick erreichte den Button nie:
  `KnobCanvas::update()` (crates/gui2/src/components/knob.rs) hat **jedes** linke
  `ButtonReleased` im ganzen Fenster per `canvas::Action::capture()` eingefangen – ohne
  Bounds-Prüfung und ohne laufenden Drag. In iced 0.14 löst `button` `on_press` erst beim
  Loslassen aus und bricht vorher ab, wenn `shell.is_event_captured()` gilt
  (iced_widget-0.14.2/src/button.rs, `update()`); `Row`/`Column` reichen das Event mit derselben
  Shell nacheinander an alle Kinder weiter. Die GATE/COMP-Knobs stehen im Widget-Baum vor den
  EQ/DYN-Buttons → deren Release war immer schon „captured“.
- Lösung:
  knob.rs: Release-Zweig nur noch `if state.dragging` (eigener Drag) behandeln/einfangen.
  Gleiches Muster zusätzlich in den Canvas-Widgets der Popups selbst behoben
  (eqpanel/mod.rs: `if state.dragging.is_some()`, dynpanel/mod.rs: `if state.drag.is_some()`),
  sonst würden dort die Buttons hinter dem Canvas (z. B. EQ-Band-Chips) ebenfalls nicht reagieren.
- Betroffene Komponenten:
  crates/gui2/src/components/knob.rs, eqpanel/mod.rs, dynpanel/mod.rs.
  Vermutung (nicht beobachtet, nur aus dem Code abgeleitet): Dieselbe Ursache dürfte auch alle
  anderen iced-Buttons blockiert haben, die im Widget-Baum nach dem ersten Knob liegen
  (A1/A2/B1/B2-Routing, M/S, Knob-Beschriftungs-Toggles GATE/COMP, Buttons in den Bus-Strips).
  Das Zahnrad (BUG-006) liegt in der Top-Bar *vor* dem Rack und ist davon nicht betroffen.
- Tests:
  Keine automatisierten Tests vorhanden/ausgeführt. In der Analyse-Sandbox war weder Cargo noch
  pkg-config/libpipewire-0.3-dev verfügbar → kein Compiler-Lauf. Verifiziert nur durch Lesen
  von gui2-Code und iced_widget-0.14.2-Quelltext (button.rs, row.rs, canvas.rs).
  Verifikation ausstehend: `make check` und am laufenden Mixer EQ- bzw. DYN-Button klicken.
  Nachtrag 2026-12-02: `cargo build -p gui2` ok (35 Warnungen wie vorher), `cargo test -p gui2`
  grün. Laufzeittest unter Xvfb (X11, ohne Fenstermanager) mit privatem PipeWire-Daemon
  (scripts/with-test-daemon.sh), per Screenshot geprüft: EQ-Button „System“ öffnet das EQ-Popup,
  Klick auf Band-Chip „PEAK 2.5k“ wählt das Band, X schließt; DYN-Button öffnet das
  Dynamics-Popup, COMP OFF→ON schaltet (Kurve und Knob-Beschriftung aktiv), Esc schließt (nur
  wenn das Fenster Tastaturfokus hat – ohne Fenstermanager per `xdotool windowfocus` gesetzt).
  Die Vermutung zu Routing/M/S-Buttons ist durch die BUG-004-Tests (Klicks auf A2/M/S treffen)
  mit abgedeckt.

## BUG-002 - "DYN" Buttons auf Kanälen funktionieren nicht.

- Status: Fix angewendet, unter X11 (Xvfb) verifiziert (siehe BUG-001, Nachtrag 2026-12-02);
  Bestätigung durch den Nutzer ausstehend.
- Priorität: Hoch
- Beschreibung:
  die ursprüngliche funktionalität des "DYN" Buttons ist in der Protierung von svelte auf gui2 nicht vorhanden. Ein klick auf den button öffnet kein Popup mit dem Dynamic Einstellungwen.
- Erwartetes Verhalten:
  Das klicken auf den DYN button sollte ein popup öffnen mit den zugehörigen Einstellungsmöglichkeiten.
- Reproduktion:
  1. Mixer Starten
  2. Klick auf DYN Button eines Kanals (z.B. Virtual System)
- Ursache / Lösung / Betroffene Komponenten / Tests:
  Identisch mit BUG-001 (siehe dort) – gleiche Ursache, gemeinsamer Fix.

## BUG-003 - Trackpad des Kanals hat keine funktion wie im original.

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02): das Pad ändert
  hörbar den Klang.
- Priorität: Hoch
- Beschreibung:
  dass Bewegen des Pointers auf dem Trackpad eines Kanals ändert nichts an der audio ausgabe. in der original umsetzung in svelte ändert sich der klang beim bewegen des pointers.
- Erwartetes Verhalten:
  Das Bewegen des Pointers auf dem Trackpad sollte den klang des Kanals verändern.
- Reproduktion:
  1. Mixer Starten
  2. Bewegen des pointers auf dem Track Pad.
- Ursache:
  Im Original (src/components/ColorPad.svelte, setPad()) wird bei jeder Pad-Bewegung
  `enabled: true` fest mitgeschickt: `mixer.setEqParams(strip.id, { ...strip.eq, bands, enabled: true })`.
  Im gui2-Port (crates/gui2/src/app.rs, InputStripMessage::ColorChanged) wurden nur die vier
  Bänder 4..7 aktualisiert, `strip.eq.enabled` aber unverändert gelassen. Da
  `EqParams::default()` `enabled: false` setzt (lm-protocol/src/lib.rs), bleibt das komplette
  para_equalizer_x8_stereo-Plugin per Bypass-Flag "eq:enabled" aus, solange der Nutzer nicht
  zuvor manuell den EQ-Button gedrückt hat – das Pad ändert die Bandgains dann zwar intern und
  schickt sie an die Engine, aber hörbar passiert nichts.
- Lösung:
  crates/gui2/src/app.rs, ColorChanged-Handler: zusätzlich `strip.eq.enabled = true;` setzen,
  bevor `EngineCommand::SetEqParams` gesendet wird (analog zum Original). Betrifft nur diese
  eine Stelle; `apply_eq()` in crates/lm-engine/src/engine.rs war bereits korrekt.
- Tests:
  Keine automatisierten Tests vorhanden/ausgeführt. `cargo check -p gui2` scheitert in dieser
  Sandbox weiterhin vor Erreichen von app.rs an `libspa-sys` (fehlendes pkg-config/libpipewire-dev,
  kein root) – die Änderung selbst (ein Bool-Feld setzen, gleiches Muster wie die Nachbarzeile
  `strip.eq.clone()`) wurde nur durch Lesen verifiziert, nicht durch einen Compiler-Lauf.
  Verifikation ausstehend: `make app` / `cargo check -p gui2` auf einer Maschine mit PipeWire-Dev-
  Libs, danach manuell Pad bewegen und auf Klangänderung prüfen.
  Nachtrag 2026-12-02: kompiliert (`cargo build -p gui2` ok). GUI-Seite unter Xvfb geprüft:
  Pad von „Music“ bewegt, danach EQ-Popup geöffnet → Status „ON“, Kurve zeigt die Farbbänder.
  Hörbare Wirkung im Container nicht prüfbar: Strip-Module laden dort nicht (PipeWire 0.3.65,
  `pw_context_load_module: Invalid argument`). Verifikation ausstehend: Klangänderung am echten
  System anhören.

## BUG-004 - Position der Anklickbaren Ausgänge bei Hardwareeingängen und Virtuellen Kanälen ist falsch.

- Status: Fix angewendet, unter X11 (Xvfb) im Container geprüft; Verifikation durch den Nutzer ausstehend
- Priorität: Hoch
- Beschreibung:
  Die aktivierebaren button A1, A2, B1, B2, M (Mute) und S (Solo) sollten rechts neben dem Lautstärkeregler positioniert sein.
  Die Buttons sollten untereinander stehen.
  Der Griff für den Lautstärkeregler darf dabei horizontal gerne etwas kleiner sein.
- Erwartetes Verhalten:
  Das verhalten bleibt wie es ist, es soll nur die position verändert werden.
- Ursache:
  Kein Fehler im engeren Sinn: Der gui2-Port übernahm das Layout des Svelte-Originals
  (RoutingToggleGroup als 2×2-Raster und MuteSoloButtons als Zeile unterhalb des Color-Pads).
  Gewünscht ist eine Abweichung vom Original.
- Lösung:
  - input_strip.rs: Spalte rechts neben dem Fader: A1, A2, B1, B2 untereinander, 10 px Abstand,
    darunter M und S (oben bündig mit dem Fader-Bereich). Routing und M/S unten im Strip samt
    Trennlinie entfernt; der Fader-Bereich wird dadurch höher. Fader im Input-Strip 24 px statt
    34 px breit (`FADER_WIDTH`), damit die Spalte (≈ 32 px) in die 120-px-Strip-Breite passt.
  - fader.rs: neue `view_with_width(value, width)`; Griff und Griffmarkierung richten sich nach
    der tatsächlichen Breite statt nach der Konstante. Bus-Strips nutzen weiter `view` (34 px).
  - routing_toggle_group.rs: `view_column` (ein Knopf pro Zeile); das nicht mehr genutzte
    2×2-`view` entfernt.
  - mute_solo_buttons.rs: `view_column` (M über S); `view` (Zeile, für Bus-Strips) unverändert,
    beide über gemeinsame Funktion `build`, Stile unverändert.
  Verhalten (Nachrichten, Toggle-Logik) unverändert.
- Betroffene Komponenten:
  crates/gui2/src/components/input_strip.rs, fader.rs, routing_toggle_group.rs,
  mute_solo_buttons.rs. Bus-Strips nicht betroffen.
- Tests:
  `cargo build -p gui2`: ok, keine neuen Warnungen (35; eine zwischenzeitliche Warnung für das
  ungenutzte 2×2-`view` durch dessen Entfernen behoben). `cargo test -p gui2 -p lm-protocol
  -p lm-engine`: grün.
  Laufzeittest unter Xvfb (X11) mit privatem PipeWire-Daemon, per Screenshot geprüft: Spalte
  sitzt rechts neben dem Fader bei 1008 × 904 und 600 × 600; Klicks auf Music-A2, Chat-M und
  Chat-S schalten den jeweiligen Knopf; Ziehen des schmaleren System-Faders ändert den Gain
  (-23.9 dB).
  Verifikation ausstehend: Sichtprüfung und Bedienung am laufenden Mixer durch den Nutzer.

## BUG-005 - Pegelanzeige nicht korrekt.

- Status: Behoben, vom Nutzer am laufenden Programm akzeptiert (2026-12-02): Darstellung
  (Teil 1: RMS hell, Peak gedimmt; Teil 2: Maßstab der Fader-Skala) wird so beibehalten.
  Erklärung der Anzeige für Nutzer: Manual/de/Pegelanzeige.md.
- Priorität: Hoch
- Beschreibung:
  Die Pegelanzeige der Audiokanälr zeigt einen grünen bereich, darüber einenschwarzen bereich, darüber einen peak und darüber einen slow peak max, der pegel ausschlag sollte aber vermutlich bis zum peak gehen. Entweder fehlt hier ein stück oder die größen sind nicht korrekt gesetz.
- Erwartetes Verhalten:
  Korrekte Pegelanzeige bei allen Kanälen.
- Ursache:
  Kein Datenfehler. Geprüft (Codelesen): Engine `MeterAccum::drain` liefert
  `[peak_l, peak_r, rms_l, rms_r]` in dBFS (Unit-Tests: Sinus 0,5 → −6,02 Peak / −9,03 RMS);
  gui2 `MeterValues::from_frame` liest dieselbe Reihenfolge; Zuordnung Frame-Index → Strip/Bus
  folgt der AppState-Reihenfolge; Ballistik (`state/meters.rs`) und Zeichnen
  (`components/meter.rs`) entsprechen 1:1 dem Svelte-Original (`src/lib/state/meters.ts`,
  `src/components/Meter.svelte`).
  Die Anzeige ist so entworfen: gefüllter Balken = **RMS**, 2-px-Markierung = **Peak**,
  weiße 1-px-Linie = **Peak-Hold** (1,5 s, dann 12 dB/s). Die schwarze Fläche zwischen Balken und
  Peak-Markierung ist der Crest-Faktor des Signals (Sinus ≈ 3 dB, Musik/Sprache oft 10–20 dB)
  und war im Original genauso vorhanden.
  Nebenbefund (nicht Ursache, unbestätigt ob je aufgetreten): engine.rs `build_graph` überspringt
  einen Strip/Bus, dessen MeterTap nicht erzeugt werden kann; danach wären die Meter aller
  folgenden Strips/Busse um eins verschoben, weil gui2 nach Index zuordnet.
- Lösung (gewünschte Abweichung vom Original):
  components/meter.rs: Der Bereich zwischen RMS und Peak wird in den Zonenfarben mit 35 %
  Deckkraft gefüllt (`PEAK_FILL_ALPHA`), darüber wie bisher der RMS-Balken (90 %). Der
  Ausschlag reicht damit bis zur Peak-Markierung, der RMS-Anteil bleibt als hellerer Kern
  erkennbar. Im segmentierten Modus werden Segmente zwischen RMS und Peak ebenso gedimmt
  gefüllt. Zonen-Zeichnen in `fill_zones()`/`ZONES` zusammengefasst.
  Nachtrag 2026-12-02 – eigentliche Ursache (Screenshot des Nutzers,
  docs/Bildschirmfoto_20261202_170047.png): Die Skala neben dem Meter gehört zum **Fader**
  (stückweise lineare Kennlinie `utils/db.rs`, +12 … −60 dB), das Meter zeichnete aber **linear
  −60 … 0 dBFS** über die volle Höhe und hat keine eigene Beschriftung. Abgelesen an der Skala
  wirkte ein Peak von ca. −7 dBFS wie +3 dB und ein RMS von ca. −32 dBFS wie −18 dB. Gleiche
  Anordnung (und gleicher Ablesefehler) im Svelte-Original.
  Lösung Teil 2: meter.rs `y_for(db, height) = (1 − db_to_pos(db)) · height` – exakt die
  Abbildung von `scale.rs`. 0 dBFS liegt auf der 0-Marke, der Bereich darüber (Fader-Reserve
  +12 dB) bleibt leer, der Clip-Streifen liegt darin. Segmentierter Modus: Segmentpegel per
  `pos_to_db`, Segmente nur bis 0 dBFS. Leise Pegel erscheinen höher als vorher (die
  Kennlinie staucht −72 … −30 dB).
- Betroffene Komponenten:
  crates/gui2/src/components/meter.rs (Input- und Bus-Strips).
- Tests:
  `cargo build -p gui2`: ok, 35 Warnungen wie vorher; `cargo test -p gui2`: grün.
  Teil 2: drei neue Unit-Tests in meter.rs (Meter-Marken = Skalen-Marken für 0…−60 dB; Meter
  endet bei 0 dBFS unterhalb des Clip-Streifens; Segmentpegel invertiert die Abbildung) – grün,
  9/9. Screenshot unter Xvfb (ohne Signal): Meter-Striche −6/−18/−40 liegen auf bzw. zwischen
  den passenden Skalenmarken.
  Sichtprüfung mit Signal nicht möglich: Im Container laden die Strip-Module nicht, und die
  Bus-Nodes haben ohne Session-Manager keine Ports (Versuch mit `pw-play` in `lm.bus.a1.in`
  ergab keinen Link). Ohne Signal sieht die Anzeige unverändert aus (leer).
  Verifikation ausstehend: Mixer am echten System mit Musik/Sprache → Balken reicht bis zur
  Peak-Markierung, hellerer RMS-Kern sichtbar.

## BUG-006 - Audio Settings funktionieren nicht

- Status: Fix angewendet, unter X11 (Xvfb) mit privatem PipeWire-Daemon am laufenden Programm
  verifiziert (2026-12-02); Bestätigung durch den Nutzer ausstehend.
- Priorität: Hoch
- Beschreibung:
  Ein Klick auf das Zahnrad in der titelleiste öffent nicht den settings dialog.
- Erwartetes Verhalten:
  Klick auf Zahnrad öffnet den Settings Dialog.
- Analyse (nur durch Codelesen, nicht am laufenden Programm geprüft):
  - Im Svelte-Original hat das Zahnrad keine Funktion: `src/components/TopBar.svelte:56`
    (`<button class="iconbtn" title="Settings">`) hat keinen Klick-Handler. Der gui2-Port
    übernimmt das bewusst (crates/gui2/src/app.rs:495, `TopBarMessage::OpenSettings` mit
    Kommentar „Gear-Button hat keine Funktion“). Es handelt sich damit eher um eine fehlende
    Funktion als um einen Portierungsfehler.
  - Im letzten Commit (HEAD) existierte bereits eine angefangene Komponente
    `crates/gui2/src/components/audio_settings.rs` (Modell `AudioEnv` mit Sample-Rate, Quantum,
    erlaubten Raten, Force-Rate/-Quantum, „apply on startup“, `OutputSetting` pro Ausgang),
    eingebunden in `components/mod.rs` (`pub mod audio_settings;`). Die Datei ist im aktuellen
    Arbeitsstand gelöscht (nicht gestaged), die Einbindung in mod.rs ebenfalls entfernt.
  - Vermutung (unbestätigt): Die gelöschte `audio_settings.rs` war als Grundlage für den
    Settings-Dialog gedacht und kann per `git show HEAD:crates/gui2/src/components/audio_settings.rs`
    wiederhergestellt und als Ausgangspunkt genutzt werden. Ob sie absichtlich gelöscht wurde,
    ist nicht geklärt.
- Ursache:
  Kein Portierungsfehler im engeren Sinn: Das Original hat keine Settings-Seite, der Handler
  in app.rs war absichtlich leer; die angefangene Komponente audio_settings.rs war gelöscht.
- Lösung:
  - `components/audio_settings.rs` aus HEAD wiederhergestellt und überarbeitet: Overlay-Dialog
    im Stil von EQ/DYN-Panel (Breite 420, gleiche Farben). Zeigt wirksame Sample-Rate,
    Puffergröße, Pufferdauer, Anzahl Geräte und den Status von PipeWire/WirePlumber.
    Overrides für Sample-Rate/Puffergröße per Auswahlliste („Follow PipeWire“ = 0),
    Buttons APPLY, FOLLOW PIPEWIRE, REFRESH, X; Esc schließt.
  - Entfernt gegenüber HEAD (kein Backend vorhanden): Per-Output-Formate/-Raten
    (`OutputSetting`, `SetOutputRate/Format`, `ApplyOutput`) und „Restart audio services“
    (ein Neustart von PipeWire würde der laufenden Engine die Verbindung nehmen).
  - Neu `services/audio_settings.rs`: liest `pw-metadata -n settings` (clock.rate,
    clock.quantum, clock.allowed-rates, clock.force-rate, clock.force-quantum), setzt
    Overrides per `pw-metadata -n settings 0 clock.force-rate|clock.force-quantum <wert>`,
    Dienststatus per `systemctl --user is-active`. „Apply at startup“ wird in
    `~/.config/linuxmeeter/audio-settings.json` gespeichert und in main.rs vor dem
    Engine-Start angewendet.
  - app.rs: `Panel::Settings`, `TopBarMessage::OpenSettings` öffnet den Dialog und lädt die
    Werte; Prozessaufrufe laufen als `Task::perform`.
- Betroffene Komponenten:
  crates/gui2/src/components/audio_settings.rs, components/mod.rs, services/mod.rs (neu),
  services/audio_settings.rs, app.rs, main.rs.
- Tests:
  `cargo check -p gui2`: ok, keine neuen Warnungen (35 wie vorher).
  `cargo test -p gui2`: 6 neue Unit-Tests grün (Parser für pw-metadata-Ausgabe inkl.
  Overrides/leerer Ausgabe, JSON-Roundtrip, Anzeige der Auswahlwerte, Entwurf wird beim
  Neuladen nicht überschrieben). `cargo test -p lm-protocol -p lm-engine`: grün.
  Nicht geprüft: Laufzeit. Im Container gibt es weder PipeWire-Daemon noch `pw-metadata`
  noch Display. Das Ausgabeformat von `pw-metadata` ist aus dem Gedächtnis nachgebildet
  (unbestätigt). Verifikation ausstehend: Mixer starten, Zahnrad klicken → Dialog öffnet;
  Werte mit `pw-metadata -n settings` vergleichen; Override setzen und mit
  `pw-metadata -n settings` prüfen; „Follow PipeWire“ setzt beide auf 0.
  Nachtrag 2026-12-02, Laufzeittest unter Xvfb mit privatem Daemon (PipeWire 0.3.65):
  Zahnrad öffnet den Dialog; angezeigt 48 kHz / 1024 Frames / 21,33 ms (= Konfiguration des
  Test-Daemons, d. h. das `pw-metadata`-Ausgabeformat wird korrekt gelesen). Puffergröße
  „256 frames“ + APPLY → `pw-metadata -n settings` zeigt `clock.force-quantum = 256`, Dialog
  „Overrides applied.“. FOLLOW PIPEWIRE → `clock.force-quantum = 0`, `clock.force-rate = 0`,
  Auswahl wieder „Follow PipeWire“. Dienststatus zeigt „unbekannt (systemctl nicht verfügbar)“
  – im Container gibt es kein systemd; am echten System ungeprüft.
  Beobachtung (kein Fehler): Nach APPLY erscheint unten die Statuszeile, der Dialog wird höher
  und die Buttons rücken nach oben (Dialog ist vertikal zentriert).

## BUG-007 - Rechtsklick irgendwo im Fenster setzt alle Fader auf 0 dB

- Status: Fix angewendet, unter X11 (Xvfb) am laufenden Programm verifiziert (2026-12-02).
  Der ursprüngliche Fehler wurde nur durch Codelesen gefunden, nie beobachtet.
- Priorität: Mittel
- Beschreibung:
  `FaderCanvas::update()` (crates/gui2/src/components/fader.rs) behandelte
  `ButtonPressed(Right)` ohne Bounds-Prüfung und publizierte `FaderMessage::Changed(0.0)`.
  Da jeder Canvas im Baum das Event erhält (iced canvas.rs ruft `program.update` unabhängig
  von `is_event_captured` auf), setzt ein Rechtsklick an beliebiger Stelle die Gains aller
  Input-Strips **und** Bus-Strips (fader::view wird in input_strip.rs und bus_strip.rs genutzt)
  auf 0 dB und fängt das Event zudem ein.
- Erwartetes Verhalten:
  Rechtsklick setzt nur den Fader unter dem Mauszeiger auf 0 dB zurück.
  Hinweis: Das Svelte-Original (src/lib/utils/vdrag.ts) kennt gar keinen Rechtsklick-Reset
  (nur Doppelklick, `e.button !== 0` wird ignoriert); der Rechtsklick-Reset ist eine Ergänzung
  des gui2-Ports und wurde beibehalten.
- Reproduktion (zu prüfen):
  1. Mixer starten, mehrere Fader verstellen.
  2. Rechtsklick auf eine freie Fläche (nicht auf einen Fader).
- Ursache:
  Fehlender Guard `cursor.is_over(bounds)` im Rechtsklick-Zweig (der Linksklick-Zweig prüft
  bereits per `cursor.position_in(bounds)`).
- Lösung:
  fader.rs: Match-Guard `if cursor.is_over(bounds)` am `ButtonPressed(Right)`-Zweig ergänzt.
- Betroffene Komponenten:
  crates/gui2/src/components/fader.rs (wirkt auf Input- und Bus-Strips).
- Tests:
  Keine automatisierten Tests; kein Compiler-Lauf möglich (Cargo/pkg-config/libpipewire-0.3-dev
  fehlen in der Analyse-Sandbox). Nur durch Lesen geprüft (`cursor` und `bounds` sind in
  `update()` bereits Parameter).
  Verifikation ausstehend: `make check`; Fader verstellen, Rechtsklick neben einen Fader → nichts
  ändert sich; Rechtsklick auf einen Fader → nur dieser springt auf 0 dB.
  Nachtrag 2026-12-02 (Xvfb): Fader System −12,7, Music −19,1, Speakers −12,4 gezogen;
  Rechtsklick auf freie Fläche → alle Werte unverändert; Rechtsklick auf System-Fader → nur
  System 0,0; Rechtsklick auf Speakers-Fader → nur Speakers 0,0.

## BUG-008 - Fenster lässt sich nicht skalieren.

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02):
  Fenster lässt sich skalieren, Mauszeiger trifft auch nach dem Skalieren.
- Priorität: Offen (nicht angegeben)
- Beschreibung:
  Die Fenstergröße lässt sich vom Nutzer nicht verändern.
- Erwartetes Verhalten:
  Das Fenster lässt sich skalieren (in der Größe ändern).
- Reproduktion:
  1. Mixer starten
  2. Versuchen, das Fenster am Rand/an einer Ecke größer oder kleiner zu ziehen.
- Hinweise (nur durch Codelesen, nicht am laufenden Programm geprüft):
  - crates/gui2/src/main.rs setzt `resizable: false`, `decorations: false` und
    `min_size` = `max_size` = Inhaltsgröße. Das entspricht dem Svelte/Tauri-Original
    (src-tauri/tauri.conf.json: `"resizable": false`). Es handelt sich damit um eine
    gewünschte Abweichung vom Original, nicht um einen Portierungsfehler.
  - `App::resize_window()` (crates/gui2/src/app.rs) setzt bei jedem Engine-State min und max
    erneut auf die Inhaltsgröße und würde eine freie Größenänderung ebenfalls verhindern.
  - Ohne Fensterdekoration gibt es keinen Rahmen zum Ziehen; ggf. muss ein eigener
    Resize-Griff (iced `window::drag_resize`) ergänzt werden. Vermutung, ungeprüft.
  - Zusammenhang mit BUG-009 möglich (gleicher Code-Pfad resize_window()).
  - Nach Umsetzung von BUG-008 den Klickversatz-Teil von BUG-009 prüfen (Fenster ziehen, danach
    rechts im Fenster klicken; `LM_POINTER_PROBE=1`).
- Lösung:
  - main.rs: `resizable: true`, `max_size: None`, `min_size: strip_rack::MIN_WINDOW_SIZE`
    (400 × 600), Startgröße = Inhaltsgröße (`strip_rack::window_size`, ersetzt das doppelt
    codierte `+ 104.0`).
  - Neu components/resize_frame.rs: unsichtbare Zonen (5 px Kanten, 14 px Ecken) über dem
    Fensterinhalt; Druck startet `iced::window::drag_resize` in die passende Richtung, mit
    passendem Resize-Mauszeiger. Nötig, weil das Fenster ohne Systemdekoration läuft.
  - app.rs: `Message::ResizeWindow(Direction)`; Rack in horizontalem `scrollable`, wenn das
    Fenster schmaler als der Inhalt ist; Fläche neben dem Rack in Rack-Farbe; unten 6 px Abstand,
    damit die Scrollleiste nicht unter der unteren Resize-Zone liegt. `window_size` merkt sich
    die Größe aus `Resized`; `resize_window()` setzt bei geänderter Strip-/Bus-Anzahl nur die
    Breite auf die Inhaltsbreite, die vom Nutzer gewählte Höhe bleibt, und keine Maximalgröße mehr.
  - strip_rack.rs: Leere Gruppe (z. B. „Hardware“ ohne Strips) hat feste Breite
    `EMPTY_GROUP_WIDTH` (64 px) im Layout **und** in `desired_size`. Vorher rechnete
    `desired_size` sie mit 0 px, das Layout brauchte aber ~56 px für die Beschriftung → die
    berechnete Fensterbreite war zu klein und der letzte Bus („Aux“) wurde rechts abgeschnitten
    (im Screenshot vor dem Fix sichtbar; mit dem alten festen Fenster ebenfalls vorhanden).
- Betroffene Komponenten:
  crates/gui2/src/main.rs, app.rs, components/resize_frame.rs (neu), components/mod.rs,
  components/strip_rack.rs.
- Tests:
  `cargo check`/`cargo build -p gui2`: ok, keine neuen Warnungen (35). `cargo test -p gui2
  -p lm-protocol -p lm-engine`: grün.
  Laufzeittest im Container: gui2 unter Xvfb (X11, ohne Fenstermanager) mit privatem PipeWire-
  Daemon (scripts/with-test-daemon.sh), Fenstergröße per `xdotool windowsize` geändert,
  Screenshots geprüft:
  - Startgröße 1008 × 904: alle Strips/Busse vollständig, keine Scrollleiste.
  - 600 × 600 / 600 × 700: Fader/Meter schrumpfen, alle festen Elemente sichtbar,
    Scrollleiste erscheint und lässt sich ziehen; Klick auf „M“ von Aux im gescrollten Zustand
    trifft.
  - 1300 × 1000 / 1400 × 950: Fader/Meter wachsen, Hintergrund einheitlich; Klicks auf Chat-A2
    und Aux-M nach der Größenänderung treffen genau.
  Nicht geprüft: das Ziehen an Kanten/Ecken selbst (`drag_resize` braucht einen Fenstermanager
  bzw. Wayland-Compositor, im Xvfb nicht vorhanden) und das Verhalten unter Wayland/KDE.
  Beobachtung: Das Mausrad über einem Fader verstellt den Fader statt horizontal zu scrollen
  (gewolltes Fader-Verhalten); Scrollen über die Leiste.
  Verifikation ausstehend: Unter Wayland/KDE an Rändern und Ecken ziehen; danach den
  Klickversatz-Teil von BUG-009 prüfen (siehe dort).

## BUG-009 - Nach Auswahl einer Audioquelle ändert sich die Fenstergröße und Mausklicks sind versetzt.

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02).
  - Größenänderung nach Auswahl einer Audioquelle: tritt nicht mehr auf.
  - Klickversatz: nach dem Skalieren des Fensters (BUG-008) liegt der Klick korrekt unter dem
    Mauszeiger.
- Priorität: Offen (nicht angegeben)
- Beschreibung:
  Bei Auswahl einer Audioquelle über das Dropdown ändert sich die Fenstergröße. Danach liegen
  Mausklicks nicht mehr genau unter dem Mauszeiger; der Versatz wird größer, je weiter rechts
  im Fenster geklickt wird.
- Erwartetes Verhalten:
  Die Fenstergröße bleibt bei Auswahl einer Audioquelle unverändert (bzw. passt sich korrekt an)
  und Klicks treffen immer die Stelle unter dem Mauszeiger.
- Reproduktion:
  1. Mixer starten
  2. Bei einem Kanal über das Dropdown eine Audioquelle auswählen.
  3. Fenstergröße beobachten; danach Bedienelemente im rechten Fensterbereich anklicken.
- Hinweise (nur durch Codelesen, nicht am laufenden Programm geprüft):
  - Die Auswahl sendet `EngineCommand::SetStripDevice` (app.rs, `InputStripMessage::DeviceChanged`);
    die Engine lädt das Modul neu und sendet einen neuen State. Jeder `EngineEvent::State` ruft
    `App::resize_window()` auf, das per set_max_size/resize/set_min_size/resize die Fenstergröße
    neu setzt. Vermutung: Fenster- und Layoutgröße laufen dabei auseinander (z. B. Wayland
    ignoriert/klammert den Resize, iced layoutet mit anderer Größe als die Surface), was einen
    nach rechts wachsenden, also proportionalen Klickversatz erklären würde. Unbestätigt.
  - Für genau diese Art Fehler existiert bereits Debug-Werkzeug: `LM_POINTER_PROBE=1` zeigt mit
    components/pointer_probe.rs, wo iced den Mauszeiger verortet, und vendor/winit ist laut
    Cargo.toml eine instrumentierte Version („pointer probe ground truth“). Die Logs
    „window scale factor“ / „window resized to“ / „resize target“ (RUST_LOG=info) sollten den
    Ablauf zeigen.
  - Zusammenhang mit BUG-008 möglich.
- Ursache (durch Codelesen von winit 0.30.13 und iced_winit 0.14.1 belegt, nicht am
  laufenden Programm beobachtet):
  1. Klickversatz: `App::resize_window()` schickt `iced::window::resize`. iced_winit ruft
     `winit::Window::request_inner_size()` auf und **verwirft den Rückgabewert**
     (`let _ = …`, vendor/iced_winit/src/lib.rs, `window::Action::Resize`). Unter Wayland
     übernimmt winit bei einem schwebenden Fenster die Größe sofort
     (wayland/window/state.rs `request_inner_size` → `resize()`, setzt Surface-Viewport und
     Geometrie) und gibt sie zurück; laut winit-Doku wird dann evtl. **kein**
     `WindowEvent::Resized` erzeugt. iceds Viewport (`window::State::viewport`), Layout und
     wgpu-Surface bleiben bei der alten Größe. Der Compositor skaliert das alte Bild auf die
     neue Fläche → Inhalt horizontal gestreckt/gestaucht, Klickposition weicht proportional zur
     x-Koordinate ab (wächst nach rechts).
  2. Größenänderung: `resize_window()` lief bei **jedem** `EngineEvent::State`, auch wenn sich
     die Strip-/Bus-Anzahl nicht ändert. `SetStripDevice` (Auswahl einer Audioquelle) ändert
     nur `hw_key`/`online` und sendet einen State → erneute Resize-Anfrage. Dabei wird die Größe
     mehrfach logisch↔physisch umgerechnet (iced: `to_physical::<f32>`, winit:
     `to_logical::<u32>`, abgeschnitten); bei nicht ganzzahliger Skalierung kann das die Größe
     verschieben. Dieser letzte Punkt ist eine Vermutung (Rundung nicht nachgemessen).
  Hinweis: Der bereits vorhandene Patch in vendor/winit („resize-forced“ in configure) löst ein
  `Resized` nur aus, wenn der Compositor ein configure schickt – das ist nach
  `request_inner_size` bei einem schwebenden Fenster nicht garantiert.
- Lösung:
  - vendor/iced_winit/src/lib.rs, `window::Action::Resize`: Gibt `request_inner_size` eine
    sofort angewendete Größe zurück, die von iceds Zustand abweicht, wird wie bei einem echten
    `Resized` `window.state.update(…Resized…)` aufgerufen (Viewport + surface_version →
    Relayout und `configure_surface` beim nächsten Redraw), das iced-Event weitergereicht und
    ein Redraw angefordert.
  - crates/gui2/src/app.rs: neues Feld `window_target`; `resize_window()` schickt nur noch
    Resize-Anfragen, wenn sich die Zielgröße ändert. Kommt die Fenster-ID erst nach dem ersten
    State, holt `Message::WindowId` die Anpassung nach.
- Betroffene Komponenten:
  vendor/iced_winit/src/lib.rs (lokaler Patch, wie vendor/winit über [patch.crates-io]),
  crates/gui2/src/app.rs (`resize_window`, `Message::WindowId`, `App.window_target`).
- Tests:
  `cargo check -p gui2` und `cargo build -p gui2`: ok, keine neuen Warnungen (gui2 35,
  iced_winit 2 wie vorher). `cargo test -p gui2 -p lm-protocol -p lm-engine`: grün.
  Keine automatisierten Tests für das Fensterverhalten (bräuchte Wayland-Compositor). Am
  laufenden Programm nicht geprüft (kein Display/PipeWire im Container).
  Verifikation ausstehend: Mixer unter Wayland starten, Audioquelle per Dropdown wählen →
  Fenstergröße bleibt gleich; Bedienelemente ganz rechts (Bus-Strips) anklicken → Treffer
  unter dem Zeiger. Zusätzlich mit `LM_POINTER_PROBE=1` prüfen, dass das rote Fadenkreuz
  unter dem Mauszeiger liegt. Die `WINIT …`-Ausgaben auf stderr zeigen den Ablauf.

## BUG-010 - „Default Out“ stellt den Standard um, laufende Wiedergabe bleibt aber auf dem alten Ausgang

- Status: Zurückgestellt (Entscheidung Nutzer, 2026-12-02). Ursache weitgehend geklärt – kein
  LinuxMeeter-Fehler (Stream fest auf Weir-Sink gepinnt, Herkunft des Pins offen). Ohne laufendes
  Weir funktioniert die Umstellung laut Nutzer auch über die KDE-Audioeinstellungen besser.
  Offener Test bei Wiederaufnahme: Pin entfernen (`pw-metadata -n default <id> target.object ""`)
  und beobachten, ob er neu geschrieben wird; `stream-properties` von WirePlumber prüfen. Offen: ob
  LinuxMeeter festgelegte Streams aktiv umhängen bzw. darauf hinweisen soll (Entscheidung Nutzer).
- Priorität: Offen (nicht angegeben)
- Beschreibung (vom Nutzer gemeldet, 2026-12-02):
  Nach Aktivieren von „DEFAULT OUT“ ist der Standard-Ausgang „LM-System“ (lm.strip.1), der
  Browser spielt aber weiter auf den Weir-Mixer. Im LinuxMeeter-Mixer ist kein Pegel zu sehen.
- Erwartetes Verhalten:
  Laufende Wiedergaben, die dem Standard-Ausgang folgen, wechseln auf LM-System und erscheinen
  im System-Strip (Pegel sichtbar).
- Reproduktion:
  1. Browser spielt Audio, Ausgabe läuft auf einem anderen Gerät (hier Weir).
  2. LinuxMeeter starten, „DEFAULT OUT“ aktivieren.
  3. Standard-Ausgang ist LM-System, der Browser-Stream bleibt am alten Ziel.
- Analyse (nur Codelesen, am System des Nutzers nicht geprüft):
  - `Engine::apply_default_output` (crates/lm-engine/src/engine.rs) setzt ausschließlich das
    Metadatum `default.configured.audio.sink` auf `lm.strip.1`. Bereits laufende Streams werden
    nicht aktiv verschoben; ob sie wechseln, entscheidet allein WirePlumber. Gleiches Verhalten
    wie im Svelte/Tauri-Original (die Engine ist unverändert übernommen).
  - Vermutung (unbestätigt): WirePlumber verschiebt nur Streams ohne eigenes Ziel. Hat der
    Browser-Stream ein gemerktes/explizites Ziel (restore-stream, `target.object` im
    `default`-Metadatum, z. B. weil er früher auf Weir umgestellt wurde), bleibt er dort.
  - Vermutung (unbestätigt): Weir verwaltet eigene Links/Ziele und könnte den Stream halten.
  - Nebenbefund (Codelesen): `build_graph` setzt beim ersten Start ohne Profil das A1-Ziel auf
    `default_sink` **ohne** Filter auf `alsa_`/`bluez_` (nur A2 filtert auf `alsa_output`). War
    dabei ein Weir-Sink Standard, zeigt A1 „Speakers“ auf Weir statt auf die Hardware. Ob das beim
    Nutzer zutrifft, ist ungeprüft (A1-Dropdown ansehen).
    Nutzer-Rückmeldung 2026-12-02: A1 = Arctis Nova 7, A2 = Starship/Matisse (Hardware) – beim
    Nutzer **nicht** zutreffend, für BUG-010 nicht ursächlich. Weir läuft parallel.
  - WirePlumber-Version beim Nutzer: 0.5.x (wpctl kennt `settings`; genaue Version unbekannt).
- Diagnose vom System des Nutzers (2026-12-02, `pw-metadata -n default` bei aktivem Default Out):
  - `default.configured.audio.sink` = `lm.strip.2` (von LinuxMeeter gesetzt, ok).
  - `default.audio.sink` (der **tatsächlich wirksame** Standard, von WirePlumber berechnet) =
    `alsa_output.usb-SteelSeries_Arctis_Nova_7-00.pro-output-0`. WirePlumber übernimmt
    lm.strip.2 also **nicht** als Standard – auch neue Streams landen damit nicht in LinuxMeeter.
    Grund noch unbekannt.
  - Vier Streams (ids 87, 153, 164, 274) haben ein festes `target.object` = 12986 bzw. 12988
    (object.serial, Zuordnung zu Weir-Nodes vermutet, nicht bestätigt). Streams mit festem Ziel
    folgen keinem Standardwechsel – das erklärt, warum der Browser auf Weir bleibt.
  Damit zwei getrennte Ursachen: (1) Standard wird nicht wirksam, (2) Streams sind festgepinnt.
- Zweite Diagnose (2026-12-02, `wpctl status` / `pw-dump`):
  - Weir läuft parallel. Die Firefox-Streams 153/164/274 hängen an „Default (Weir)“
    (`weir.input.3`, serial 12986), speech-dispatcher an „Soundboard (Weir)“ (`weir.input.4`,
    serial 12988) – damit bestätigt: die Pin-Ziele im `default`-Metadatum zeigen auf Weir-Sinks.
    Wer sie gesetzt hat (Weir oder früheres manuelles Umstellen), ist nicht belegt.
  - Zum Zeitpunkt der Abfrage existierte **kein einziger `lm.*`-Node** (keine LM-Sinks, keine
    Filter, `lm.strip.2` nicht im pw-dump). Ein nicht vorhandener Node kann nicht Standard
    werden → WirePlumber fällt auf Arctis Nova 7 zurück. Das erklärt Ursache (1), **falls**
    LinuxMeeter zu dem Zeitpunkt lief (beim Nutzer erfragt). Der Nutzer sah vorher „LM System“
    als Standard – der Node existierte also zumindest zeitweise.
  - Container-Befund (nicht beim Nutzer): Strip-Module scheitern im Container mit
    `can't load plugin http://lsp-plug.in/plugins/lv2/para_equalizer_x8_stereo` →
    `can't load graph: Invalid argument`. Container hat lsp-plugins-lv2 1.2.5, das nur
    para_equalizer_x16/x32 enthält. Frühere Protokolleinträge schrieben den Fehler PipeWire 0.3.65
    zu – das war falsch. Ob die LSP-Version des Nutzers x8 enthält, ist ungeprüft.
  - Nutzer-Rückmeldung: Bei der Abfrage lief LinuxMeeter **nicht** – das Fehlen der `lm.*`-Nodes
    ist damit erklärt und kein Fehler; die Pegel-/LSP-Frage beim Nutzer ist damit hinfällig.
  - Gegentest des Nutzers: Weir beendet → LinuxMeeter „Default Out“ → **Pegel sichtbar**.
    Ursache liegt damit im Zusammenspiel mit dem parallel laufenden Weir (Streams auf
    Weir-Sinks festgelegt). Offen: ob Weir zusätzlich den Standard oder umgehängte Streams aktiv
    zurücksetzt (Test mit beiden Programmen angefragt).
- Dritte Diagnose (2026-12-02, Weir und LinuxMeeter laufen, Default Out an):
  - `default.audio.sink` = `lm.strip.2` → der Standard wird auch bei laufendem Weir **wirksam**.
  - Firefox 153 und 274 sind mit „LM System“ verbunden. Ihr Pin `target.object = 12986` zeigt auf
    die Seriennummer des Weir-Sinks *vor* dem Weir-Neustart; diesen Node gibt es nicht mehr, daher
    folgen sie dem Standard.
  - Firefox 176 (der aktiv spielende Stream) hat `target.object = 19054` und hängt an
    „Default (Weir)“; speech-dispatcher 87 hat `target.object = 19056` → „Soundboard (Weir)“.
    19054/19056 sind die *neuen* Seriennummern der Weir-Sinks nach dem Neustart. Die Pins wurden
    also nach dem Weir-Start neu geschrieben. Wer sie geschrieben hat, ist **nicht belegt**.
    Korrektur: Die zunächst gezogene Folgerung „Weir legt Streams aktiv fest“ ist widerrufen –
    laut Nutzer bekommt Weir die Streams nur über die System-Standardausgabe (Standard = virtueller
    Weir-Kanal „Default“). Kandidaten für die Pins: WirePlumber restore-stream
    (`stream-properties`, nach früherem manuellem Umstellen), KDE/pavucontrol (setzen beim
    Verschieben `target.object` als Spa:Id), Weir.
  - Nutzer-Beobachtung: Auch Umstellen der Standardausgabe in KDE verschiebt den Firefox-Stream
    nicht. Erklärbar durch den Pin (Streams mit `target.object` folgen keinem Standardwechsel).
  - Neuladen des Tabs ändert nichts (Firefox behält Stream 176).
- Ursache:
  Kein Fehler in LinuxMeeter. „Default Out“ funktioniert (Standard wird wirksam, Streams ohne
  gültigen Pin wechseln). Der aktive Firefox-Stream hat ein festes `target.object` auf den
  Weir-Sink und folgt deshalb keinem Standardwechsel (weder LinuxMeeter noch KDE) – korrektes
  WirePlumber-Verhalten. Herkunft des Pins unbestätigt (siehe oben). Ohne Weir verschwindet das
  Pin-Ziel, der Stream folgt dem Standard (vom Nutzer geprüft).
- Lösung:
  Noch offen (Entscheidung Nutzer). Möglicher Ansatz: Beim Aktivieren die Streams, die gerade auf
  dem bisherigen Standard-Ausgang laufen, per `target.object` im `default`-Metadatum auf
  lm.strip.1 umhängen (wie pavucontrol/pipewire-pulse) und beim Deaktivieren zurück.
- Betroffene Komponenten:
  crates/lm-engine/src/engine.rs (`apply_default_output`, Metadaten-Listener).
- Tests:
  Keine (Erfassung).

## BUG-011 - Pfeiltasten verstellen alle Drehregler gleichzeitig

- Status: Fix angewendet, unter X11 (Xvfb) am laufenden Programm verifiziert (2026-12-02);
  Bestätigung durch den Nutzer ausstehend. Gefunden beim Codelesen für das Handbuch, danach
  am laufenden Programm reproduziert.
- Priorität: Mittel
- Beschreibung:
  `KnobCanvas::update()` (crates/gui2/src/components/knob.rs) reagierte auf ArrowUp/ArrowDown
  ohne jede Bedingung. iced reicht Tastaturereignisse an jeden Canvas weiter, daher verstellte
  ein Tastendruck jeden Drehregler im Fenster (GATE/COMP aller Strips, LIM der Busse, Regler in
  offenen Panels).
- Erwartetes Verhalten:
  Nur der gemeinte Regler ändert sich. Im Original (src/components/Knob.svelte) hat der Regler
  `tabindex="0"` und reagiert nur mit Tastaturfokus.
- Reproduktion:
  1. Mixer starten, Fenster fokussieren, Maus in die Titelleiste.
  2. Fünfmal Pfeil hoch.
  3. DYN-Fenster von System und Chat öffnen: GATE −35,8 statt −40 dB, COMP −14,4 statt −18 dB
     in beiden Strips (beobachtet unter Xvfb).
- Ursache:
  Fehlender Guard in den Keyboard-Zweigen; ein iced-Canvas hat keinen Tastaturfokus.
- Lösung:
  knob.rs: Keyboard-Zweige nur `if cursor_position.is_some()` – Pfeiltasten wirken auf den
  Regler unter dem Mauszeiger (Ersatz für den Fokus des Originals).
- Betroffene Komponenten:
  crates/gui2/src/components/knob.rs (alle Drehregler: Strips, Busse, DYN-/EQ-Panel).
- Tests:
  `cargo build -p gui2` ok (35 Warnungen wie vorher), `cargo test -p gui2` 9/9 grün.
  Xvfb: Maus in Titelleiste + 3× Pfeil hoch → keine Änderung; Maus über System-GATE + 5× Pfeil
  hoch → nur System-GATE −35,8 dB, Chat-GATE bleibt −40 dB, COMP beider Strips bleibt −18 dB.

## BUG-012 - DYN-Fenster: Kompressor-Regler RELEASE fehlt (abgeschnitten)

- Status: Fix angewendet, unter X11 (Xvfb) verifiziert (2026-12-02); Bestätigung durch den
  Nutzer ausstehend. Beim Erstellen des Handbuchs auf Screenshots bemerkt.
- Priorität: Mittel
- Beschreibung:
  Im Dynamics-Fenster waren beim Kompressor nur vier Regler sichtbar (THRESH, RATIO, MAKEUP,
  ATTACK). RELEASE war vorhanden, aber rechts abgeschnitten und damit nicht bedienbar.
- Erwartetes Verhalten:
  Alle fünf Kompressor-Regler sichtbar, wie im Original.
- Ursache:
  dynpanel/mod.rs legte die fünf Regler in eine Zeile; die Zeile ist breiter als das Panel
  (feste Breite 340 px neben dem 150-px-Kennlinien-Canvas). Das Original (DynPanel.svelte)
  nutzt ein Grid mit drei Spalten (3 + 2).
- Lösung:
  dynpanel/mod.rs: Kompressor-Regler in zwei Reihen (THRESH, RATIO, MAKEUP / ATTACK, RELEASE).
- Betroffene Komponenten:
  crates/gui2/src/components/dynpanel/mod.rs.
- Tests:
  `cargo build -p gui2` ok, `cargo test -p gui2` 9/9 grün. Xvfb-Screenshot: beide Reihen
  sichtbar, RELEASE zeigt 100 ms.
  Beobachtung (nicht als Bug erfasst; vom Nutzer 2026-12-02 zur Umsetzung freigegeben und
  umgesetzt, siehe Protokoll „Regler-Beschriftung wie im Original“): Abweichung der Regler-Beschriftung
  vom Original. Original (Knob.svelte): Beschriftung, beim Überfahren mit der Maus der Wert.
  gui2 (knob.rs `view`): Regler ohne Bypass (DYN-/EQ-Panel) zeigen immer nur den Wert, nie den
  Namen (THRESH, ATTACK …); Regler mit Bypass (GATE, COMP, LIM) zeigen immer nur den Namen, nie
  den Wert.

## BUG-013 - Änderungen in EQ-/DYN-Fenster werden im Kanal nicht angezeigt

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02).
- Priorität: Hoch
- Beschreibung (vom Nutzer gemeldet):
  DYN per Linksklick einschalten → GATE/COMP-Regler im Kanal blau. Im DYN-Fenster (Rechtsklick)
  COMP oder GATE auf OFF schalten → der zugehörige Regler im Kanal bleibt blau.
- Erwartetes Verhalten:
  Jede Änderung im Fenster ist sofort im Kanal sichtbar (Regler grau/blau, EQ-/DYN-Knopf).
- Reproduktion:
  1. DYN-Knopf eines Kanals links klicken (Gate + Comp an).
  2. DYN rechts klicken, im Fenster COMP auf OFF.
  3. COMP-Regler im Kanal bleibt blau (unter Xvfb reproduziert).
- Ursache:
  app.rs hält für die Strips eine eigene Anzeige-Kopie (`view_strips`, `rebuild_view_data()`).
  Sie wurde nur nach Rack-Nachrichten (Klicks im Kanal) und nach `EngineEvent::State` neu
  aufgebaut. EQ-/DYN-Panel-Nachrichten änderten `self.strips`, aber nicht die Kopie; die Engine
  sendet für Parameteränderungen keinen State. Gilt ebenso für ON/OFF im EQ-Fenster (EQ-Knopf im
  Kanal) und für Schwellen-Änderungen von GATE/COMP im DYN-Fenster.
  Das Audio war korrekt (Befehl ging an die Engine) – nur die Anzeige war veraltet.
- Lösung:
  app.rs `update`: nach `Message::EqPanel` und `Message::DynPanel` ebenfalls
  `rebuild_view_data()`.
- Betroffene Komponenten:
  crates/gui2/src/app.rs.
- Tests:
  `cargo build -p gui2` ok (35 Warnungen wie vorher), `cargo test -p gui2` 9/9 grün.
  Xvfb: DYN an → Fenster → COMP OFF → COMP-Regler im Kanal grau, GATE blau; Gate-Schwelle im
  Fenster per Pfeiltaste geändert → Wert übernommen; im EQ-Fenster ON → EQ-Knopf im Kanal leuchtet.

## BUG-014 - RESET im DYN-Fenster schaltet Gate/Kompressor aus

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02).
- Priorität: Mittel
- Beschreibung (vom Nutzer gemeldet):
  RESET bei GATE bzw. COMP setzt nicht nur die Werte zurück, sondern ändert auch, ob die
  Funktion aktiv ist.
- Erwartetes Verhalten:
  RESET setzt nur die Werte zurück; an/aus bleibt unverändert (wie beim EQ-RESET und beim
  Doppelklick in die Kompressor-Kennlinie).
- Ursache:
  app.rs `ResetComp`/`ResetGate` ersetzten die Parameter komplett durch
  `dynpanel::COMP_DEFAULTS`/`GATE_DEFAULTS` – einschließlich deren `enabled`-Feld.
- Lösung:
  app.rs: `CompParams { enabled: strip.comp.enabled, ..COMP_DEFAULTS }`, analog für Gate.
- Betroffene Komponenten:
  crates/gui2/src/app.rs.
- Tests:
  Build/Tests wie BUG-013. Xvfb: Gate an, Schwelle auf −35,8 dB, RESET → −40,0 dB, GATE bleibt ON.

## BUG-015 - Drehregler springt beim Ziehen zuerst auf das Minimum

- Status: Behoben, vom Nutzer am laufenden Programm verifiziert (2026-12-02).
- Priorität: Hoch
- Beschreibung (vom Nutzer gemeldet):
  Klick auf einen Drehregler und Maus nach oben bewegen → der Regler springt zuerst auf null
  (Minimum) und bewegt sich erst dann.
- Erwartetes Verhalten:
  Änderung relativ zur Mausbewegung, ausgehend vom aktuellen Wert: hoch = mehr, runter = weniger
  (wie Original, vdrag.ts mit 150 px für den vollen Regelweg).
- Ursache:
  knob.rs: Beim Drücken wurde `last_y` aus der **Canvas-relativen** Position gesetzt, die
  folgenden `CursorMoved { position }` liefern aber **Fensterkoordinaten**. Die erste Bewegung
  ergab daher einen Sprung um ca. die y-Position des Reglers im Fenster (hunderte Pixel nach
  unten) → Wert auf das Minimum geklemmt. Danach lief es relativ korrekt weiter. Fehler stammt
  aus der ursprünglichen Portierung. Zusätzlich rechnete jede Bewegung vom zuletzt *gerenderten*
  Wert (`self.t`) aus; Bewegungen zwischen zwei Neuaufbauten konnten verloren gehen.
- Lösung:
  knob.rs: `last_y` beim Drücken aus `cursor.position()` (Fensterkoordinaten); neuer
  `KnobState::drag_t`, beim Drücken = aktueller Wert, bei jeder Bewegung fortgeschrieben.
- Betroffene Komponenten:
  crates/gui2/src/components/knob.rs (alle Drehregler: Strips, Busse, DYN-Fenster).
- Tests:
  `cargo build -p gui2` ok (35 Warnungen wie vorher), `cargo test -p gui2` 9/9 grün.
  Xvfb (1-px-Schritte): GATE −40 dB, 2 px hoch → −39,1 dB (kein Sprung); 30 px hoch → −26,0 dB;
  danach 60 px runter → −54,0 dB (= 70 dB · 30/150 bzw. · 60/150, exakt).

## BUG-016 - Standardausgabe: Quellen landen nicht im virtuellen Gerät, KDE-Auswahl wechselt nicht

- Status: Beobachtung – beim erneuten Test des Nutzers (2026-12-02) mit beiden Engines nicht
  mehr aufgetreten. Ursache unbekannt; offen bis zur Entscheidung des Nutzers (schließen oder
  bei erneutem Auftreten mit Diagnoseausgabe weiterverfolgen). Mögliche, unbestätigte
  Erklärung: einmaliger Zustand von WirePlumber/Session (z. B. Reste eines vorherigen Laufs).
- Priorität: Hoch
- Beschreibung (vom Nutzer gemeldet):
  „der aktuelle build scheint die audio quellen nicht mehr zu übernehmen in eines der virtuellen
  geräte als default ausgabe. auch scheint es jetzt so zu sein wenn ich in KDE die Standard
  ausgabe wechsel dass alle angeklickten als aktiv gezeigt werden und nicht wechseln.“
- Erwartetes Verhalten:
  Default Out stellt ein LM-Gerät als Standard ein und laufende/neue Wiedergabe landet dort;
  ein Wechsel der Standardausgabe in KDE wird übernommen, genau ein Gerät ist aktiv.
- Ursache: unbekannt. Offen: welche Engine lief (LM_ENGINE=mixer oder Standard filter-chain),
  ob Weir lief, Zustand von WirePlumber und der „default“-Metadaten.
  Abgrenzung: Die Default-Output-Logik (apply_default_output, Metadaten-Listener) wurde in
  Phase 1/2 nicht geändert. Neu sind in LM_ENGINE=mixer die virtuellen Geräte als
  null-sink-Adapter (statt filter-chain-Capture-Nodes). Zusammenhang unbestätigt.
  Vgl. BUG-010 (Streams per target.object auf Weir gepinnt) – ähnliches Symptom, ob gleiche
  Ursache: unbestätigt.
- Nutzerangaben (2026-12-02): gestartet mit `LM_ENGINE=mixer cargo run -p gui2`, Weir aus;
  ohne laufendes LinuxMeeter tritt das Hängen in KDE nicht auf; erst seit der letzten Anpassung
  (Phase 1/2). Ob es mit der alten Engine (ohne LM_ENGINE) auftritt: noch nicht geprüft.
- Nachstellversuch im Container (PipeWire 0.3.65, WirePlumber 0.4.13, pipewire-pulse, zwei
  Null-Sinks als „Hardware“, LM_ENGINE=mixer, mit laufendem Stream): **nicht reproduzierbar.**
  pactl set-default-sink wechselt korrekt zwischen Hardware und lm.strip.N, der Stream zieht
  jeweils mit; Default Out an → Standard = lm.strip.1, vorhandener und neuer Stream landen dort.
  Keine Link-Schleife (pw-mon: keine added/removed-Ereignisse im Leerlauf, 16 Links stabil).
  Folgerung (unbestätigt): Unterschied liegt beim Nutzersystem, am wahrscheinlichsten
  WirePlumber 0.5 (andere Policy/Default-Node-Logik als 0.4) oder KDE/plasma-pa.
  Das Symptom (alle angeklickten Geräte „aktiv“) passt dazu, dass der Pulse-Server den neuen
  Standard nie bestätigt, also WirePlumber die Änderung nicht verarbeitet – Vermutung.
- Diagnose Nutzersystem im funktionierenden Zustand (2026-12-02, LM_ENGINE=mixer):
  WirePlumber 0.5.13, PipeWire 1.6.2, alle Dienste aktiv, keine CPU-Last. Metadaten
  default.configured.audio.sink = default.audio.sink = lm.strip.2 („LM System“), pactl
  bestätigt; alle Streams (Firefox, Rhythmbox, speech-dispatcher) an LM System:playback_*.
  WirePlumber-Log: zwei Meldungen „link failed: some node was destroyed before the link was
  created“ (19:19:06, 19:19:39) – vermutlich Neustarts der App während WirePlumber Streams
  verlinkt (unbestätigt, harmlos). Daneben läuft eine eigene Instanz
  `pipewire -c filter-chain.conf` (nicht von LinuxMeeter; Zusammenhang unbestätigt).
  Der Fehlerzustand selbst wurde nicht erfasst.
- Diagnose-Logs (LM_DIAG, 5 Starts, 2026-12-02): In allen Starts setzt die Engine
  default.configured.audio.sink = lm.strip.2. In 2 Starts übernimmt WirePlumber das binnen
  0,1–0,3 s als default.audio.sink; in 3 Starts **nie** – auch nicht nach mehrfachem
  Aus/Ein von Default Out. In diesen Starts hängen die Streams nicht an lm.strip.2.
  WirePlumber 0.5.13 (default-nodes/rescan.lua, Quelltext gelesen) zählt nur Knoten mit
  aktiviertem Session-Item („linkable“) und vorhandenen Eingangsports als Kandidaten; ohne
  Item auch keine Stream-Verlinkung. Passt zu beiden Symptomen.
- Ursache (Vermutung, unbestätigt): Die virtuellen Geräte setzten adapter.auto-port-config
  (Port-Konfiguration durch uns) und WirePlumber konfiguriert die Ports beim Aktivieren des
  Session-Items ebenfalls → Wettlauf, Aktivierung scheitert je nach Reihenfolge.
- Lösung (angewendet 2026-12-02, Verifikation durch Nutzer ausstehend): auto-port-config nur
  noch ohne Session-Manager (keine „default“-Metadaten = Testdaemon); mit WirePlumber
  konfiguriert es die Ports allein, wie bei jedem module-null-sink. Log-Zeile
  „virtual device ports configured by …“ (lm_diag).
- Betroffene Komponenten: crates/lm-engine/src/mixer/node.rs (virtual_device: configure_ports),
  crates/lm-engine/src/engine.rs (build_mixer).
- Tests (Container): WirePlumber 0.4 ohne auto-port-config: lm.strip.N hat playback_*/monitor_*,
  lm.bus.b1 input_*/capture_*; alle Links stehen; Ton über System→A1 (Spitze 0,5) und
  Chat→B1 (virtuelles Mikro, Spitze 0,5). Ohne Session-Manager: 9 Mixer-Audio-Tests grün.
  Nutzer: mehrere Starts mit LM_DIAG=1; jeder muss „metadata default.audio.sink = lm.strip.2“
  zeigen und die Streams dort.
- Betroffene Komponenten (alt): vermutlich lm-engine (mixer/node.rs: virtual_device, lm.engine-Filter)
  im Zusammenspiel mit WirePlumber 0.5 – unbestätigt.
- Tests: Nachstellskripte im Scratchpad (privater PipeWire+WirePlumber+pipewire-pulse unter
  dbus-run-session); Diagnoseausgabe vom Nutzersystem ausstehend.

## BUG-017 - Fenster beim Start zu schmal (Strips rechts abgeschnitten)

- Status: Fix angewendet (2026-12-02), Verifikation auf dem Nutzersystem (KDE/Wayland) ausstehend.
- Priorität: Mittel
- Beschreibung (Nutzer): Mit 4 Strips ist das Fenster abgeschnitten; man kann über eine
  Scrollbar am unteren Rand nach rechts scrollen oder das Fenster vergrößern.
- Ursache (aus dem Nutzer-Log, Ablauf belegt; Rolle von KWin vermutet):
  main.rs berechnete die Startgröße aus App::demo_data() (936 px). Die Engine lieferte 4
  Strips → resize_window fordert 1064 px an; KWin meldet kurz 1064, dann wieder 936
  (verspätete Bestätigung der Ausgangsgröße, von winit per „resize-forced“-Patch übernommen –
  vermutet). gui2 übernimmt Resized als vom Nutzer gewählte Größe (BUG-008) und fordert nicht
  erneut an, weil sich die Zielgröße nicht geändert hat.
- Lösung: Startgröße aus dem zuletzt benutzten Profil (persist::load_config/load_profile,
  Kanalzahlen) statt aus Demo-Daten; App::window_target startet mit dieser Größe
  (STARTUP_WINDOW), sodass bei passendem Engine-State gar kein Resize gesendet wird.
  Message::WindowId ruft resize_window jetzt immer auf (es tut nichts, wenn die Größe passt),
  damit eine abweichende Engine-Größe nicht verloren geht.
  Grenze: Beim allerersten Start ohne Profil bleibt es bei Demo-Daten + einem Resize.
- Betroffene Komponenten: crates/gui2/src/main.rs (startup_window_size),
  crates/gui2/src/app.rs (STARTUP_WINDOW, init, Message::WindowId),
  crates/gui2/src/components/strip_rack.rs (size_for_counts, window_size_for_counts).
- Tests: strip_rack-Tests (Größe aus Kanalzahlen = Größe aus Strips; vierter Strip verbreitert).
  Xvfb + privater Daemon, Profil mit 4 Strips: Startziel 1136 px, Engine 4 Strips, kein
  „resize to“ im Log. Nutzer: Start mit 4 Strips unter KDE, Fenster nicht abgeschnitten.

## BUG-018 - Gelegentliche Aussetzer, Ton nicht synchron zum Browser-Video (neue Engine)

- Status (2026-12-03), zwei Teile:
  - **Versatz zum Video:** „Zu beobachten“ (2026-12-03) – Nutzer kann ihn derzeit nicht
    nachvollziehen; evtl. nur bei Twitch-Streams und unabhängig vom Mixer (Nutzer-Vermutung,
    unbestätigt). Der technische Befund bleibt gültig: virtuelle Strips (null-audio-sink)
    melden Apps keine nachgelagerte Latenz (s. u., Plan §11). Ob er hörbar ist, offen.
    Bei erneutem Auftreten: gleicher Stream einmal mit, einmal ohne LM_ENGINE=mixer.
  - **Aussetzer:** „Zu beobachten“ – Nutzer kann sie derzeit mit keiner Engine
    nachvollziehen (2026-12-03). Ursache unbekannt; nicht in lm.engine (keine verlorenen/
    langsamen Zyklen in den Logs). Bei erneutem Auftreten: Lauf mit LM_DIAG=1, Uhrzeit
    notieren, pw-top-Abschnitt im Log prüfen.
- Priorität: Hoch
- Beschreibung (Nutzer): „es scheint gelegentlich kleine audio aussetzer zu geben und der ton
  ist nicht mehr synchron zum stream im browser.“ (Nutzer unsicher, ob Zusammenhang mit
  BUG-017-Fix; vermutlich LM_ENGINE=mixer – unbestätigt.)
- Befunde im Container (PipeWire 0.3.65, WirePlumber 0.4.13):
  - Ports von lm.engine haben keinen Latency-Parameter (pw-dump: leer), virtuelles Gerät und
    Ersatz-Hardware dagegen schon (dort alle 0). pw_filter (0.3.65 und 1.6.2, Quelltext
    geprüft) reicht Latenz per Standardalgorithmus nur weiter, wenn ein Nachbar einen
    Latency-Wert setzt; bei durchweg 0 im Container nicht zu unterscheiden, ob es beim Nutzer
    greift. Echte Werte konnten im Container nicht erzeugt werden (ProcessLatency auf dem
    Null-Sink ohne Wirkung).
  - Alle virtuellen Geräte (lm.strip.N, lm.bus.bN) sind node.driver=true ohne
    priority.driver; ALSA-Geräte haben normalerweise eine höhere Priorität und sollten Taktgeber
    bleiben – beim Nutzer ungeprüft.
  - livi::Instance::run reserviert keinen Speicher (Quelltext geprüft).
  - lm.engine meldet die Limiter-Lookahead-Latenz (5 ms) nicht als ProcessLatency – Fakt,
    Auswirkung gering.
- Hypothesen (unbestätigt):
  1. Sync: Latenz der Hardware kommt nicht bis „LM System“ durch → Firefox gleicht zu wenig aus.
  2. Aussetzer: xruns (Callback zu langsam oder Taktgeber-Wechsel).
- Lösung: –
- Betroffene Komponenten: vermutlich crates/lm-engine/src/mixer/node.rs – unbestätigt.
- Nutzer (2026-12-02): nach mehreren Neustarts tritt je Start mal das eine, mal das andere auf:
  Ausgaben/Default werden nicht übernommen (vgl. BUG-016), Stotterer, Verzögerung.
- Diagnosemodus eingebaut (LM_DIAG=1, crates/gui2/src/diag.rs): Logdatei im aktuellen Ordner
  mit RT-Statistik von lm.engine (Taktgeber, Quantum, Rate, ausgelassene/langsame Zyklen),
  default.*-Metadaten, neuen Streams und Schnappschüssen inkl. Port-Latenzen.
  Container-Beobachtung beim Probelauf: Quantum springt beim Start eines Streams von 1024 auf
  2048 (pw-play fordert 100 ms an) – normales PipeWire-Verhalten; Bezug zum Fehler offen.
- Auswertung der Logs (2026-12-02, 5 Starts):
  - **Keine** verlorenen oder langsamen Zyklen in lm.engine (außer 1 Lücke beim Start);
    max. ~2 ms Rechenzeit = ~5 % des Budgets. Die Stotterer entstehen nicht in unserer
    Verarbeitung. Wo sonst: offen.
  - Taktgeber ist das Arctis-Mikrofon (alsa_input…Arctis…pro-input-0, priority.driver 2600),
    da Strip 1 davon aufnimmt. A1 geht an die Onboard-Karte (analog-surround-41), A2 ans
    Arctis → zwei Soundkarten mit getrennten Quarzen im selben Graphen; die Onboard-Karte
    läuft als Folger mit Nachregelung. Ob das die Aussetzer verursacht: unbestätigt (die alte
    Engine hatte dieselbe Topologie – unbestätigt).
  - Quantum je Start unterschiedlich: 2048 (42,7 ms) oder 1024 (21,3 ms).
  - **Latenz (Fakt):** lm.engine reicht Latenz durch (strip.N-Eingänge Input q0–1), aber das
    virtuelle Gerät lm.strip.2 gibt sie nicht vom monitor-Port an playback_* weiter
    (playback Input q0–0). Firefox sieht 0 Latenz statt ≥1 Quantum + Gerätepuffer →
    passt zum A/V-Versatz. Ob sich das mit der WirePlumber-Port-Konfiguration (BUG-016-Fix)
    ändert: im nächsten Log prüfen (Port-Latenzen von lm.strip.2:playback_*).
- Log 2026-12-02 18:59:50 (nach BUG-016-Fix, Nutzer: wieder Aussetzer und Versatz): Default
  übernommen; lm.strip.2:playback_* weiterhin Input q0–0 → Port-Konfiguration durch
  WirePlumber ändert die Latenz nicht. Wieder keine verlorenen/langsamen Zyklen in lm.engine.
- **Ursache Versatz (belegt durch PipeWire-1.6.2-Quelltext):** audioconvert.c
  recalc_latencies() überspringt Monitor-Ports absichtlich (`if (port->is_monitor) …
  continue;`). Ein null-audio-sink kann nachgelagerte Latenz daher nie an seine
  playback-Ports weitergeben. Ersatzweise ProcessLatency setzen geht nicht: audioadapter
  reicht es an den Follower weiter, null-audio-sink.c kennt keine Latenz-Parameter.
  Die alte Engine (filter-chain: Capture-Stream als Audio/Sink + Playback-Stream) meldete die
  Latenz über pw_stream korrekt. → Architekturfrage für die neue Engine (Plan §11).
- Diagnose-Fehler behoben: pactl-Ausgabe war lokalisiert („Latenz:“) → Kommandos laufen mit
  LC_ALL=C; pw-top-Auswertung trennte an Knotenzeilen mit Zustand „S“ → trennt jetzt an der
  Kopfzeile (Test last_pw_top_keeps_the_whole_last_measurement).
- Aussetzer: weiter ungeklärt; pw-top-Daten (jetzt korrekt erfasst) ausstehend.
- Tests: nächste Logdateien vom Nutzersystem ausstehend.

## BUG-019 - Links und rechts auf dem Arctis Nova vertauscht

- Status: Behoben (2026-12-04), vom Nutzer bestätigt: Kanäle des Arctis Nova richtig verbunden.
- Priorität: Mittel
- Beschreibung (Nutzer): Bei Ausgabe auf das Arctis-Nova-Headset sind die Kanäle vertauscht;
  laut qpwgraph werden die Verbindungen nur bei diesem Gerät über Kreuz gelegt.
- Ursache (Vermutung, unbestätigt):
  - Das Arctis läuft im Profil „Pro Audio“ (`…Arctis_Nova_7-00.pro-output-0`, siehe BUG-010).
    Dort heißen die Kanäle AUX0/AUX1 statt FL/FR.
  - match_ports (links.rs) findet für FL/FR keinen gleichnamigen Kanal und paart im Notfallweg
    der Reihe nach, sortiert nach der globalen PipeWire-ID. Laufen die IDs der Geräteports
    nicht in Kanalreihenfolge, landet FL auf AUX1.
  - Bestätigen ließe sich das mit `pw-link -lI | grep -i -A2 arctis` (Kanalnamen und IDs der
    Ports, unsere Verbindungen) – beim Nutzer erfragt.
- Lösung: Der Notfallweg sortiert beide Seiten nach Kanalposition (MONO, FL, FR, FC … in
  SPA-Reihenfolge; AUX<n> nach n), dann nach `port.id` (gerätelokaler Index, neu in
  PortInfo.index), dann nach der globalen ID. Der dokumentierte Sonderfall „beide Seiten UNK“
  (vorübergehende Kreuzverbindung) bleibt unverändert.
- Betroffene Komponenten: crates/lm-engine/src/links.rs (match_ports, channel_order),
  crates/lm-engine/src/registry.rs (PortInfo.index aus `port.id`).
- Tests: links.rs aux_channels_pair_in_channel_order_not_by_global_id (FL/FR gegen
  AUX1/AUX0 mit umgekehrten IDs; AUX10 nach AUX9), unknown_channels_pair_by_port_index.
  Nutzer (2026-12-04): mit der neuen Version sind die Kanäle richtig verbunden. Die genaue
  Ursache (Port-IDs nicht in Kanalreihenfolge) ist damit wahrscheinlich, aber nicht per pw-link
  belegt.

## BUG-020 - LED-Pegelanzeige: grüne LED ohne Signal, LED-Kette in manchen Themes unsichtbar

- Status: Behoben (2026-12-05), Bestätigung durch den Nutzer steht aus.
- Priorität: Niedrig
- Beschreibung (Nutzer): „Mir ist aufgefallen dass manche von den themes bei der pegel anzeige
  keine led optik mehr haben. Bei den Hardware eingängen wird auch ohne aktives audio unten eine
  grüne led angezeigt.“
- Ursache (unter Xvfb in allen sechs Themes nachgestellt):
  - Bei Stille steht der Pegel auf −60 dB, dem Skalenende. Die untersten Segmente liegen
    rechnerisch knapp darunter, und `rms >= segment_db` ließ sie leuchten.
  - Unbeleuchtete Segmente waren 3 % `ink`. Auf schwarzem `panel_deep` (High Contrast,
    Starship Console) und im hellen Theme ist das praktisch unsichtbar; das Meter wirkt dann
    wie ein leerer Balken.
- Lösung:
  - `segment_lit`: Ein Segment leuchtet nur, wenn der Pegel über −60 dB liegt.
  - Unbeleuchtete LEDs zeigen ihre Zonenfarbe mit 16 % Deckkraft (`UNLIT_ALPHA`): grün, gelb,
    rot abgedunkelt, in jedem Theme als Kette sichtbar.
  - Betrifft nur die segmentierte Anzeige (Hardware-Eingänge, Themes mit
    `meter_segmented`); die Balkenanzeige bleibt unverändert.
- Betroffene Komponenten: crates/gui2/src/components/meter.rs.
- Tests: meter.rs silence_lights_no_segment; Xvfb-Ausschnitte aller sechs Themes ohne Signal.

## BUG-021 - Automatische Fensterbreite: unten erscheint eine Scrollleiste

- Status: Fix angewendet (2026-12-05), unter X11 (Xvfb) mit Skalierungsfaktoren verifiziert;
  Bestätigung auf dem Nutzersystem steht aus.
- Priorität: Niedrig
- Beschreibung (Nutzer): „bei der automatischen fenster breite erscheint unten eine scrollbar.
  ich vermute dass es sich hier um einen oder zwei pixel handelt die fehlen.“
- Ursache (unter Xvfb nachgestellt, `WINIT_X11_SCALE_FACTOR`):
  - Bei 100 % passt die Breite in allen Themes genau (1028 px Fenster = 1028 px Rack).
  - Bei gebrochener Skalierung rechnet das System die angeforderte Breite in Bildschirmpixel um
    und rundet. Bei 133 % wird abgerundet: 1028 × 1,333 = 1370,3 → 1370 px = 1027,8 logische
    Pixel. Dem Rack fehlen 0,2 px, iced zeigt die horizontale Scrollleiste. Bei 110 %, 125 % und
    150 % rundet es auf oder geht genau auf, dort erschien keine Leiste.
  - Welcher Faktor beim Nutzer läuft, ist nicht bekannt (unbestätigt, dass es dieselbe Ursache
    ist).
- Lösung: `strip_rack::WIDTH_ROUNDING_SLACK` = 1 logisches Pixel Reserve in `window_size` und
  `window_size_for_counts` (Start und automatische Breite). Das ist bei jedem Faktor mehr, als
  die Rundung wegnehmen kann; die Fläche bekommt die Rack-Farbe.
- Betroffene Komponenten: crates/gui2/src/components/strip_rack.rs.
- Tests: strip_rack window_is_wider_than_the_rack_so_pixel_rounding_never_scrolls (Faktoren
  1,0–3,0). Xvfb mit 1,0 / 1,1 / 1,25 / 1,333, Dark Amber und Voicemeeter Style: vorher
  Scrollleiste bei 1,333, nachher bei keinem Faktor.

## BUG-022 - Programmliste: Scrollleiste verdeckt rechte Rundungen und %-Anzeige

- Status: Fix angewendet (2026-12-05), unter X11 (Xvfb) verifiziert; Bestätigung durch den Nutzer
  steht aus.
- Priorität: Niedrig
- Beschreibung (Nutzer): „in der anwendungsliste in den kanälen verdeckt eine erscheinende
  scrollbar die rechten rundungen des anwendungsnamens und der % anzeige.“
- Ursache: Die senkrechte Scrollleiste der Programmliste (`input_strip::apps_panel`) lag als
  schwebende Leiste über dem Inhalt (iced-Standard), am rechten Rand der Einträge.
- Lösung: Leiste eingebettet (`Scrollbar::spacing(2)`): Sie bekommt ihre 3 px plus 2 px Abstand
  neben den Einträgen. Ohne Überlauf erscheint sie nicht, die Einträge behalten die volle Breite.
- Betroffene Komponenten: crates/gui2/src/components/input_strip.rs.
- Tests: Xvfb + privater Daemon, vier Programme (pw-play mit application.name, per pw-link
  verbunden) in „System“, eines in „Music“: Leiste neben den Einträgen, Rundungen und „100%“
  frei; „Music“ ohne Leiste mit voller Breite.

## BUG-023 - Pegelanzeige träge bei hohem Fenster; bei Voicemeeter Style ohne Bewegung

- Status: Fix angewendet (2026-12-05), unter X11 (Xvfb, Software-Rendering) gemessen; Bestätigung
  durch den Nutzer steht aus.
- Priorität: Hoch
- Beschreibung (Nutzer): „beim voicemeeter theme bewegt sich die pegelanzeige nicht mehr. alle
  anderen funktionieren normal“ und „bei allen themes, desdo höher ich das fenster skaliere um so
  träger wird die pegel anzeige.“
- Ursache (gemessen): Die Darstellung kam mit dem Zeichnen nicht nach.
  1. Jede iced-Nachricht zeichnet das ganze Fenster neu. Die Pegel-Frames der Engine (30 Hz) kamen
     als eigene Nachricht, unabhängig vom 33-ms-Tick: zwei volle Neuzeichnungen pro Takt
     (gemessen 60 Ansichten/s).
  2. Jede Canvas (Skalen, Fader, Regler, Rahmen) rechnete ihre Pfade bei jedem Bild neu.
  3. Starship Console: Der Ellbogen-Rahmen lag als `Stack`-Ebene unter jedem Kanal; jede
     Stack-Ebene ist in iced eine eigene Zeichenebene. Bei Fensterhöhe 1000 schaffte Starship nur
     15–20 Bilder/s (Rahmen aus: 30).
  Je höher das Fenster, desto mehr Fläche und Pegel-Segmente; die Bildrate fiel, die Pegel wirkten
  träge. Dass die Pegel bei Voicemeeter Style beim Nutzer ganz stehen, ließ sich hier nicht
  nachstellen (dort liefen sie, Voicemeeter fiel bei Höhe 1000 auf 36–45 Bilder/s); vermutlich
  dieselbe Ursache auf schwächerer Grafik (unbestätigt).
- Lösung:
  - Pegel-Frames gehen nicht mehr als Nachricht: Der Weiterleitungs-Thread (`engine.rs`) sammelt
    sie (höchstens 16), der Tick holt sie ab (`take_meter_frames`). Ändert sich die Kanal-/Busfolge,
    werden wartende Frames verworfen. Ergebnis: eine Neuzeichnung pro Takt.
  - `components::cached::Cached`: Skala, Dialog-Rahmen, Fader und Regler zeichnen nur neu, wenn sich
    Wert, Hover, Theme (`theme::generation()`) oder Größe ändern.
  - Kanal-Rahmen (`elbow::strip`) als Hüll-Widget `StripFrame`: zwei Rechtecke mit gerundeten Ecken
    in derselben Ebene wie der Inhalt statt Stack mit Canvas. Gleiches Aussehen.
- Messung (Release, Xvfb 12 Kerne, ein Testton; Bilder/s bei Höhe 670 / 1000, CPU-Last bei 1000):
  - Dark Amber vorher 60 / 50 Ansichten/s (doppelt) bei 564 %, nachher 30 / 30 bei 339 %.
  - Voicemeeter Style vorher 56 / 36–40 bei 473 %, nachher 30 / 30 bei 413 %.
  - Starship Console vorher 20 / 14–18 bei 659 %, nachher 30 / 30 bei 411 %.
- Tests: gui2-Tests grün (97, neu: Theme-Generation). Pixelvergleich aller Themes gegen den Stand
  davor: Dark Amber, Dark Blue, Graphite Green, Light, High Contrast und Voicemeeter Style je
  0 abweichende Pixel; Starship: Rahmen unverändert (Abweichungen nur bei Pegel/Tooltip). Pegel
  bewegen sich nach Theme-Wechsel zur Laufzeit.
- Betroffene Komponenten: crates/gui2/src/engine.rs, app.rs, components/cached.rs (neu),
  components/elbow.rs, scale.rs, fader.rs, knob.rs, input_strip.rs, bus_strip.rs, theme/mod.rs.

## BUG-024 - Pegel träge/stehend seit BUG-023 (Spitzen fallen nicht, RMS steht)

- Status: Behoben (2026-12-05), vom Nutzer bestätigt („JAMMeeter-fix-bug024.AppImage funktioniert
  gut“).
- Priorität: Hoch
- Beschreibung (Nutzer): „Die Version welche wir gegen etwa 13 Uhr gebaut haben hatte das
  performance problem mit dem pegel meter noch nicht.“ Eingegrenzt mit Zwischenständen als
  AppImage: 368833b und 262c49d gut, e848fea (auch ohne Zeichen-Zwischenspeicher) schlecht.
- Ursache: `MeterManager::ingest_frame` setzte bei jeder Pegeländerung `last_tick` auf
  `Instant::now()`. Seit e848fea (BUG-023) holt der 33-ms-Tick die Frames direkt vor
  `MeterManager::tick` ab; die Taktzeit liegt dann vor dieser Marke, dt war 0. Bei laufendem Signal
  fielen Spitzen und Peak-Hold nicht mehr, die RMS-Anzeige näherte sich nie dem Zielwert. Vorher
  kamen die Frames als eigene Nachricht zwischen zwei Takten, daher fiel es nicht auf. Meine
  Messungen zu BUG-023 zählten nur Bilder pro Sekunde, nicht die Bewegung der Anzeige; die
  Erklärung „Debug-Build“ war falsch.
- Lösung: Die Rücksetzung entfällt (der Tick läuft immer, dt ist auf 0,1 s begrenzt).
- Tests: `state::meters::tests::frames_ingested_right_before_the_tick_still_move_the_meter`
  (Taktzeit vor dem Einlesen wie in der App; schlägt mit der alten Zeile fehl: Spitze bleibt
  bei −6 dB). gui2 98 grün.
- Betroffene Komponenten: crates/gui2/src/state/meters.rs.

## BUG-025 - Autostart startet das AppImage nicht (Pfad aus dem Einhängepunkt)

- Status: Behoben (2026-12-10), Bestätigung durch den Nutzer steht aus.
- Priorität: Mittel
- Beschreibung (Nutzer): „Der Autostart button in der Titelleiste funktioniert noch nicht ganz wie
  erwartet. Wenn der Mixer als AppImage gestartet wurde muss ja das AppImage in die Autostart
  einträge nicht der jammeeter aus dem temp verzeichnis.“
- Ursache: `set_autostart` schrieb `std::env::current_exe()` in `Exec=`. Beim AppImage ist das
  `/tmp/.mount_JAMMe…/usr/bin/jammeeter`; der Einhängepunkt verschwindet nach dem Beenden und heißt
  bei jedem Start anders, der Eintrag lief also ins Leere. Zudem stand der Pfad ohne
  Anführungszeichen im Eintrag (Pfade mit Leerzeichen gingen nicht).
- Lösung (`crates/gui2/src/services/autostart.rs`): Ist `APPIMAGE` gesetzt (die AppImage-Laufzeit
  setzt es auf die `.AppImage`-Datei) und nennt eine vorhandene Datei, kommt diese in den Eintrag,
  sonst das laufende Programm. `Exec=` wird nach der Desktop-Entry-Spezifikation gequotet. Beim
  Start repariert `repair()` einen eingeschalteten Eintrag, dessen Programm fehlt oder in einem
  `.mount_*`-Ordner liegt (Einträge früherer Versionen).

## BUG-026 - Virtuelle Geräte heißen im System noch „LM …“

- Status: Behoben (2026-12-10), Bestätigung durch den Nutzer steht aus.
- Priorität: Niedrig
- Beschreibung (Nutzer): „Manche Geräte/Nodes tauchen noch mit dem prefix LM auf im wire graphen.
  Diese sollten überall als JAM geprefixed werden.“
- Ursache: Aus der Zeit als LinuxMeeter: `node.description` der virtuellen Geräte (virtuelle
  Kanäle, B-Busse) war „LM <Name>“, die VBAN-Sender „LM VBAN …“, neue VBAN-Streams hießen „LM-A1“.
- Lösung: `engine::DEVICE_PREFIX` = „JAM“ für beide Gerätearten und die VBAN-Sender; neue
  VBAN-Streams heißen „JAM-<Bus>“. Gespeicherte VBAN-Sender behalten ihren Streamnamen (die
  Gegenstelle kennt ihn). Die internen Knotennamen (`lm.strip.1`, `lm.bus.b1`, `lm.engine` …)
  bleiben: Sie sind die feste Kennung, unter der WirePlumber Zuordnungen und das Standardgerät
  speichert.

## BUG-027 - DEFAULT OUT aus: Programme bleiben auf dem System-Kanal

- Status: Behoben (2026-12-11), Bestätigung durch den Nutzer steht aus.
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Das deaktivieren des default out buttons stellt zwar das standard audio
  gerät wieder zurück, gibt abder die audio streams nicht zurück an das standard audio gerät.“
- Reproduktion (Testdaemon mit WirePlumber 0.5.8, `make graph` + `default 0|1`):
  - Stream ohne Ziel: wechselt bei an/aus korrekt hin und zurück (kein Fehler).
  - Stream mit `target.object` = Seriennummer von lm.strip.1: bleibt nach „aus“ auf lm.strip.1 –
    das Fehlerbild.
- Ursache: Ein Stream mit festem Ziel (`target.object` im `default`-Metadatum) folgt keinem
  Standardwechsel. WirePlumber (`node/state-stream.lua`, `node.stream.restore-target`) speichert
  jedes geschriebene Ziel pro Anwendung und setzt es bei jedem neuen Stream der Anwendung wieder.
  Wer die Ziele beim Nutzer geschrieben hat (Verschieben in JAMMeeter, Lautstärkeregler des
  Desktops, WirePlumber-Wiederherstellung), ist **unbestätigt** – vgl. BUG-010 (gleiche Ursache in
  Gegenrichtung).
- Lösung: `Engine::release_default_streams` beim Ausschalten: Jeder Stream, der in den
  System-Kanal spielt und dort nicht vom Nutzer platziert wurde (`app_strips`, Einzelregel
  `StreamRules::strip_of`), bekommt `target.object` und `target.node` = -1. Er folgt damit wieder
  dem Standard; -1 löscht auch das bei WirePlumber gespeicherte Ziel. Geprüft: gepinnter Stream
  wechselt danach auf das wiederhergestellte Gerät.
- Erweiterung (Nutzer, 2026-12-11): „JamMeeter soll die audio streams der Anwendungen nur
  übernehmen wenn default out aktiviert ist. Wenn JamMeeter die audio streams übernimmt dann sollen
  sie anhand der, vom benutzer festgelegten, kanalzuweisung auf die entsprechenden kanäle gebunden
  werden. wird default out wieder deaktiviert soll diese JamMeeter interne zuweisung keine relevanz
  mehr haben und wieder die standard zuweisung gelten.“
  - Zuordnungen (`app_strips`, Einzelregeln) wirken nur noch bei eingeschaltetem DEFAULT OUT
    (`queue_app_move`); beim Einschalten werden auch laufende Streams zugeordnet.
  - Ausschalten gibt **alle** Streams in virtuellen Kanälen frei (keine Ausnahme mehr für
    selbst zugeordnete; `StreamRules::strip_of` ersetzt durch `knows`).
  - Bei ausgeschaltetem DEFAULT OUT werden neue Streams zugeordneter Programme 3 s beobachtet
    (`app_release`): Stellt WirePlumber ein früher von uns gesetztes Ziel auf einen virtuellen
    Kanal wieder her (Programm lief beim Ausschalten nicht), wird es freigegeben. Der Stream
    spielt dabei kurz (Bruchteile einer Sekunde) im virtuellen Kanal.
  - Verschieben per Ziehen im Kanal wirkt weiterhin sofort, auch bei ausgeschaltetem DEFAULT OUT
    (ausdrückliche Handlung); ab dem nächsten Start des Programms gilt dann wieder die
    Systemzuordnung.
  - Geprüft (Testdaemon + WirePlumber, `make graph` mit neuem Kommando `move`): aus → Hardware;
    an → System; verschoben → Music; Programm neu gestartet → Music; aus → Hardware; an + neu →
    Music; aus + neu gestartet → WirePlumber stellt Music wieder her, Engine gibt frei →
    Hardware; an bei laufendem Programm → Music.
- Betroffene Komponenten: crates/lm-engine/src/engine.rs (`apply_default_output`,
  `release_default_streams`, `streams_into`), stream_rules.rs (`knows`),
  examples/graph.rs (Kommandos `default 0|1`, `move`), Manual/TitleBar.md,
  Manual/de/Titelleiste.md, Manual/Channels.md, Manual/de/Kanalbedienung.md, CLAUDE.md.
- Tests: Unit-Tests `streams_into` (in apps_tests), `knows_applications_with_rules`;
  manuell gegen privaten PipeWire-Daemon mit WirePlumber (s. o.). Kein automatischer Audiotest
  (`make test-audio` läuft ohne Sitzungsverwalter, ohne `default`-Metadatum).

## BUG-028 - mange Fader grafiken lassen sich nicht mittig bis zu den jeweiligen maximal und minimal werten ziehen.

- Status: Behoben (2026-12-16), Bestätigung durch den Nutzer steht aus.
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Insbesondere wenn die Regler als Grafik eingebungen werden. lässt sich die
  regler mitte nicht bis zum aktuellen wert ziehen sondern bleibt vorher am track hängen. Wenn der
  Fader Track ein sunken layout hat dann sollte der fader in der lage sein den track zu überlappen.
  ich denke wir brauchen da in den Theme einstellungen noch eine option die den abstand zur
  positions markierung definiert.“
- Ursache: Jede Kappenform rechnete den Wert über die ganze Fläche und klemmte die Kappe dann in
  die Fläche (`clamp(halbe Kappenhöhe, …)`). Je höher die Kappe (Grafik, Grip), desto früher blieb
  sie oben und unten stehen, ihre Mitte erreichte die Marke für Maximum/Minimum nicht; mit Mulde
  zusätzlich um `WELL_INSET` innerhalb der Mulde.
- Lösung: neue Formoption `fader_travel_inset` (`[shape]`, "auto" = bisheriges Verhalten, oder
  0–60 px). Gesetzt rücken die äußersten Wertmarken um die halbe Kappenhöhe nach innen
  (`fader::travel`, gilt auch für Skala und Klick), die Kappenmitte steht immer auf dem Wert und
  ragt über die Enden von Bahn bzw. Mulde; Bahn/Mulde enden `fader_travel_inset` px hinter der
  äußersten Marke (`track_span`).
- Betroffene Komponenten: crates/gui2/src/components/fader.rs (`travel`, `track_span`, `cap_half`,
  `Map`), theme/shapes.rs, theme/presets.rs, theme/user.rs, Locales.
- Tests: `fader_travel_inset_parses_auto_and_pixels`; Xvfb-Screenshot Vintage Console mit
  `fader_travel_inset = 4`: Kappenmitte bei +12 dB und −∞ auf der obersten/untersten Skalenmarke,
  Kappe ragt über die Mulde.

## BUG-029 - Einstellungen zu Send/Return übernehmen die kanal routen nicht korrekt oder gar nicht.

- Status: Behoben (2026-12-16), Bestätigung mit Carla durch den Nutzer steht aus (Carla ist im
  Container nicht installierbar).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Nach hinzufügen eines Externen Inserts im FX Fenster und einstellung von
  "Send to" auf z.B. Carla und Return from auf z.B. "Carla" werden die routen zu Carla und von Carla
  nicht korrekt gesetzt. Es tauchen lediglich zwei neue ports auf im hauptmodul insert.2.send.fl,
  insert.2.send.fr und ein neuer node mit den ports insert.2.return.fl,insert.2.return.fr. Gibt es
  generell nur einen eingang und einen return bei carla? Wäre es da möglich mehrere verschiedene
  kanäle mit verschiedenen plugins zu versorgen oder geht nur ein insert für alle kanäle?“
- Ursache (aus dem Code abgeleitet, am Nutzersystem nicht beobachtet – unbestätigt): Der
  `LinkManager` paarte alle Ports eines Knotens, MIDI eingeschlossen. Carla hat als JACK-Client
  neben `audio-in1/2` auch `events-in` (MIDI), neben `audio-out1/2` auch `events-out`. Die Ports
  haben keine Lautsprecherposition; die Paarung nach Reihenfolge verlangt gleich viele Ports –
  2 Send-Ports gegen 3 Eingänge (bzw. 3 Ausgänge gegen 2 Return-Ports) ergab keine Verbindung.
  Die Tests mit `pw-loopback` hatten keinen MIDI-Port.
- Lösung: `links::pair_ports` paart Audio nur mit Audio und MIDI nur mit MIDI.
- Antwort auf die Fragen: Carla im Rack-Modus hat genau ein Stereo-Paar Ein- und Ausgänge für
  den ganzen Rack. Ein Kanal hat höchstens einen externen Insert. Mehrere Kanäle können
  denselben Carla wählen, dann werden ihre Sends im Carla summiert und dessen Ausgang geht an
  alle Returns zurück – für verschiedene Plugins je Kanal braucht es je Kanal einen eigenen
  Carla (eigener Client-Name) oder Carla im Patchbay-Modus mit „Von Hand (Patchbay)“ bei Send
  und Return und eigener Verkabelung.
- Betroffene Komponenten: crates/lm-engine/src/links.rs.
- Tests: `a_program_s_midi_ports_do_not_spoil_the_audio_pairing`; `make test-audio` (External
  Insert, Programme, MIDI: 4 Tests grün).

## BUG-030 - Theme einstellungen für Buttons müssen aufgeteilt sein in verschiedene varianten.

- Status: Umgesetzt (2026-12-16), Bestätigung durch den Nutzer steht aus.
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Die Aufteilung sollte wie folgt sein und über die Themes getrennt
  anpassbar. Buttons A1..A2..B1..B2.. etc neben den Fadern "buttons_target". Buttons Mute und Solo
  neben den Fadern und UPMIX und Mute unter den Reglern der Busse "buttons_control". Buttons EQ,
  DYN, FX über den reglern "buttons_function". Außerdem sollen diese auch über grafiken anpassbar
  sein, ähnlich wie die Regler und der Fader. Es muss aber 3 unterschiedliche varianten geben,
  aktiv, inaktiv, mouseover. Im Falle der Grafiken muss der Text der Buttons über der Grafik liegen.
  Der Button Text muss über das Theme links, mittig, rechts ausrichtbar sein und die Schriftgröße
  muss sich ändern lassen. Alle Buttons müssen ebenfalls textfarben für aktiv, inaktiv und mouseover
  besitzen.“
- Lösung: eigene Themes können `[buttons_target]`, `[buttons_control]`, `[buttons_function]`
  setzen, je `align` (left/center/right), `font_size` (6–20), `text_active`/`text_inactive`/
  `text_hover`, `image_active`/`image_inactive`/`image_hover` (SVG, auf die Knopfgröße gestreckt,
  Text darüber; fehlende Varianten: Hover → inaktiv, sonst die andere). Ohne Eintrag bleibt der
  Knopf wie in `base`. Zuordnung: target = A1 … B2; control = M, S, SYNC neben dem Fader, UPMIX,
  NET, M unter den Bus-Reglern; function = EQ, DYN, FX. Die Hover-Grafik zeichnet eine
  Zeichenfläche unter dem Text nach der Mausposition. EXPORT schreibt die drei Abschnitte mit.
- Betroffene Komponenten: crates/gui2/src/theme/buttons.rs (neu), theme/mod.rs, theme/user.rs,
  components/routing_toggle_group.rs, mute_solo_buttons.rs, input_strip.rs, bus_strip.rs, app.rs,
  Locales.
- Tests: `sections_parse_and_report_errors`, `missing_image_variants_fall_back`,
  `export_lists_every_field_per_group`; Xvfb-Screenshot mit Test-Theme (Grafiken aktiv/inaktiv/
  Hover auf A2, rechtsbündig; EQ/DYN/FX linksbündig 13 px; M/S/SYNC/UPMIX in eigenen Farben).

## BUG-031 - Limiter Regler unter den bussen bei 0db clipping anzeige.

- Status: Behoben (2026-12-16), Bestätigung durch den Nutzer steht aus.
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Wenn der Limiter auf 0db limitiert dürfte ja eigentlich kein Clipping
  auftreten oder? Aktuell tauch ter Clipping marker im meter oben nur dann nicht auf wenn ich den
  Limiter auf -0.4db stelle.“
- Ursache: Die Clip-Anzeige rastete für alle Pegel ab −0,3 dBFS ein (`MeterManager`). Der
  Bus-Pegel wird hinter dem Limiter gemessen; ein Limiter auf 0 dB lässt Spitzen bis 0 dBFS
  durch, die Anzeige meldete also Clipping, obwohl nichts übersteuert.
- Lösung: Busse zeigen Clipping erst über 0 dBFS (`BUS_CLIP_DB`), Eingangskanäle weiter ab
  −0,3 dBFS.
- Betroffene Komponenten: crates/gui2/src/state/meters.rs.
- Tests: `buses_clip_only_above_full_scale`.

## BUG-032 - Autostart

- Status: Umgesetzt (2026-12-16).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Der Autostart Button in der Titelleiste soll in die Settings verschoben
  werden. Er soll seine aktuelle Funktionalität behalten aber über ein Häkchen im Reiter User
  Interface aktiviert oder deaktiviert werden.“
- Lösung: AUTOSTART-Knopf aus der Titelleiste entfernt; Häkchen „JAMMeeter beim Anmelden
  starten (Autostart)“ im ⚙-Reiter Oberfläche (`UiMsg::Autostart`, gleiche Funktion
  `autostart::set`).
- Betroffene Komponenten: crates/gui2/src/components/top_bar.rs, ui_settings.rs, app.rs, Locales.
- Tests: gui2-Tests grün; Xvfb-Screenshot des Reiters.

## BUG-033 - Titelleisten Knopf Kompakt Modus

- Status: Umgesetzt (2026-12-16).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Der Titelleisten Knopf für die Kompakt ansicht soll nicht nur zwischen
  kompakt und normal umschalten sondern zyklisch zwischen normal, kompakt und ultra kompakt. Dabei
  bleiben die beiden bisherigen modi gleich und der ultra kompakt modus blendet alles aus außer den
  Kanal Namen, der Pegel Anzeige, der Fader. Das icon sollte dabei wecheln zwischen einem einfachen
  pfeil grau nach unten, einfachen pfeil aktiv farbe nach unten, einem 2 fachen pfeil aktivfarbe
  nach unten.“
- Lösung: `strip_rack::Density` (Normal → Compact → Ultra → Normal). Ultrakompakt: Kopf nur mit
  Namen (ohne Geräte-/Formatzeile), Pegel und Fader; ohne Knopfspalte, dB-Zeile und Bus-Warnung;
  Fenster um `ULTRA_EXTRA_HIDDEN_HEIGHT` (58 px) niedriger als kompakt, unabhängig von der
  Buszahl. Gespeichert in `window.json` als `compact` + neues `ultra_compact` (ältere Dateien
  bleiben gültig). Knopf: ↓ grau, ↓ in Bedienfarbe, ⇊ in Bedienfarbe; Tooltip nennt Zustand und
  nächsten Schritt.
- Betroffene Komponenten: crates/gui2/src/components/strip_rack.rs, top_bar.rs, input_strip.rs,
  bus_strip.rs, strip_header.rs, services/window_prefs.rs, app.rs, main.rs, Locales.
- Tests: `strip_rack`-Tests (Höhen aller drei Stufen, Wechsel ändert die Höhe genau um die
  Differenz); Xvfb: 670 → 400 → 342 px, Screenshots.

## BUG-034 - Titelleiste Profilauswahl

- Status: Umgesetzt (2026-12-16).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Das Profilauswahl dropdown sollte breiter sein.“
- Lösung: Profilknopf fest 190 px breit (`PROFILE_WIDTH`), langer Name wird abgeschnitten.
- Betroffene Komponenten: crates/gui2/src/components/top_bar.rs.
- Tests: gui2-Tests grün; Xvfb-Screenshot der Titelleiste mit Profilknopf.

## BUG-035 - MIDI Lern Funktion

- Status: Umgesetzt (2026-12-16).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Bei den Reglern Compp, Gate, lim werden anscheinend zwei ziele zum lernen
  erkannt, der regler selbst und der text darunter. Es reicht der regler. Bei Delay scheint es nur
  ein lernziel zu geben das den regler und den text zusammenfasst, so sollten alle funktionieren.“
- Ursache: GATE/COMP/LIM hatten zwei Lernzonen (Wert oberhalb `knob::LEARN_SPLIT`, Ein/Aus auf
  der Beschriftung), DELAY nur eine.
- Lösung: eine Zone über Regler und Beschriftung (`knob_zones`) = der Wert. Folge: Ein/Aus von
  GATE/COMP/LIM lässt sich nicht mehr neu anlernen; bestehende Zuordnungen wirken weiter.
- Betroffene Komponenten: crates/gui2/src/components/input_strip.rs, bus_strip.rs, knob.rs,
  midi_learn.rs.
- Tests: gui2-Tests grün; kein eigener Test für die Lernzonen.

## BUG-036 - Falsches Logo im Header

- Status: Umgesetzt (2026-12-16).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Im Header soll nun das Logo TitlebarLogoText.svg aus Assets genutzt
  werden. Dabei wird es nun nicht mehr aus Logo+text zusammengesetzt da das Logo bereits aus beiten
  Teile JAM + Meeter besteht. Der Build Prozess sollte eigentlich immer alle Aktuellen Logos und
  Icons aus Assets übernehmen und die targets neu generieren.“
- Lösung: Titelleiste zeigt `Assets/TitlebarLogoText.svg` allein (kein „Meeter“-Text mehr).
  `brand::recolor` ersetzt das Markenorange durch die Theme-Rolle `logo`, das blaue Leuchten
  bleibt; Seitenverhältnis aus der viewBox (`brand::aspect`).
- Build: gui2 bindet die SVGs aus `Assets/` per `include_bytes!` ein – cargo übersetzt neu, sobald
  sich eine Datei ändert. `make build` (auch `make release`) rendert die Programmsymbole
  (`make icons`) jedes Mal neu aus `Assets/Icon.svg`. Es gibt keine weiteren Kopien.
- Betroffene Komponenten: crates/gui2/src/brand.rs, components/top_bar.rs.
- Tests: `templates_carry_the_brand_orange_and_recolor`; Xvfb-Screenshot der Titelleiste.

## BUG-037 - Grafik-Buttons brauchen weitere Optionen (Text im SVG, Größe, Textersatz)

- Status: Umgesetzt (2026-12-17).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Die grafik buttons brauchen noch weitere optionen.
    - der text des buttons sollte an das svg element mit der id label übergeben werden.
      In diesem fall wären die Optionen font_size und align irrelevant da sie im svg angegeben
      werden. Vermutlich auch text_active, text_inactive und text_hover. Diese wären dann nur
      noch relvant für nicht svg buttons.
    - Die button größe muss angegeben werden und der textbereich muss angegeben werden.
      bsp. 100x20 breite x höhe oder width=100, height=20
      oder eventuell noch besser, da der button seine breite automatisch anpasst und die grafik
      anscheinend passend auf die breite skaliert, sollte die höhe passend zur skalierten grafik
      gesetzt werden.
    - wir benötigen noch eine hidetext option falls der text nicht angezeigt werden soll in dem
      fall muss dann das label als leerstring gesetzt werden.
      oder evebtuell noch besser eine replace funktion für text so dass man z.B. machen kann
      replace="A1":"> Out1","A2":"> Out2" replace="S":"solo","M":"mute","SYNC":"synchonisieren".
      Das format ist dabei nur ein beispiel, bestimme selbst die beste variante für das replace.“
- Stand heute (BUG-030): Die Grafiken `image_active`/`image_inactive`/`image_hover` werden auf die
  Größe des Knopfs gestreckt (nicht im Seitenverhältnis); die Knopfhöhe ist fest (Routing, M/S,
  SYNC 22 px, UPMIX/NET 22 px, EQ/DYN/FX 19 px), die Breite folgt dem Kanal. Der Text liegt als
  eigenes Element über der Grafik.
- Lösung: Neue Felder je Knopfgruppe (`theme/buttons.rs`):
  - Grafik mit einem Element `id="label"` (meist `<text>`): die Beschriftung wird dort
    hineingeschrieben (XML-maskiert, Griff je Datei/Text/Theme-Stand zwischengespeichert), kein Text
    darüber; `align`, `font_size`, `text_*` gelten dann nur noch für Knöpfe ohne solche Grafik.
    In der eigenen Schriftliste zeigen die allgemeinen Namen (sans-serif, serif, monospace) auf
    installierte Familien: usvg/fontdb löst „sans-serif“ unter Linux auf die letzte
    fontconfig-Vorgabe auf, ob installiert oder nicht (hier „FreeSans“; ohne Angabe „Times New
    Roman“) – der Text blieb sonst leer (gemessen). Nachtrag nach 0.15.2: Die erste Lösung schrieb
    die Schriftnamen in der SVG um und zerbrach dabei CSS mit `&apos;` (Illustrator-Export:
    `font-family:&apos;Source Sans 3&apos;, sans-serif`); usvg las die SVG nicht mehr, der Knopf
    blieb leer. Jetzt wird die SVG für Schriften nicht mehr verändert.
  - `height = "auto"` (Höhe aus dem Seitenverhältnis von `image_inactive` bei der Knopfbreite)
    oder px 10–80; die Knopfspalte der Eingangskanäle rechnet mit diesen Höhen (Pfeile/Ausschnitt).
  - `text_area = [x, y, Breite, Höhe]` in den Koordinaten der Grafik (viewBox), skaliert mit.
  - `[buttons_….replace]`: Beschriftung → neuer Text, `""` blendet aus (Format statt
    `replace="A1":"…"`: eine TOML-Untertabelle, z. B. `A1 = "> Out1"`).
  - Schriften (Nachtrag, Nutzer: „können wir die schriftart mitliefern im ordner für die bilder
    oder muss sie immer im system installiert sein?“): `.ttf`/`.otf`/`.ttc` im Ordner der
    Knopfgrafiken und die eingebettete Antonio stehen der SVG zur Verfügung. gui2 wandelt den Text
    der beschrifteten SVG mit usvg und eigener Schriftliste in Pfade (`text_to_paths`), weil iceds
    SVG-Zeichnung nur Systemschriften kennt und keine weiteren aufnehmen kann.
  - Muster (Nachtrag, Nutzer: „kann man dem replacement noch etwas hinzufügen dass die nummer
    berücksichtigt? also so was wie A1 > Bus(1)?“): Schlüssel mit `{n}` (`"A{n}" = "Bus({n})"`)
    gelten für jede Nummer, `{text}` im Wert = ursprüngliche Beschriftung; genaue Schlüssel gehen
    vor.
  - Breite und Lage (Nachtrag, Nutzer: „kann ich aktuell die breite der buttons vorgeben und die
    horizontale ausrichtung innderhalb der button spalte rechts neben dem fader?“): `width` (px
    10–200, höchstens; schmaler, wenn der Platz fehlt) und `position` ("left"/"center"/"right")
    je Gruppe; in Reihen (EQ/DYN/FX, UPMIX/NET/M) gilt der Anteil des Knopfs als Platz.
  - Abstand (Nachtrag, Nutzer: „kann ich diese 3 so breit machen dass sie die gesamte breite
    nutzen oder ohne abstand direkt aneinander sitzen?“): `spacing` (px 0–20) je Gruppe zwischen
    benachbarten Knöpfen; Standard Routing 4, M/S und Bus-Reihe 4, EQ/DYN/FX 8.
  - Beschriftungen bleiben einzeilig und werden am Knopfrand abgeschnitten.
  - Die Fläche ist jetzt ein eigenes Widget (`Face`) statt Canvas + Stack.
- Betroffene Komponenten: crates/gui2/src/theme/{buttons,images,mod}.rs, theme/user.rs (Test),
  components/{routing_toggle_group,mute_solo_buttons,bus_strip,input_strip}.rs,
  Manual/themes/vintage-console-full.toml, lm-i18n-Sprachdateien, Manual/Themes.md,
  Manual/de/Themes.md, CLAUDE.md.
- Tests: `height_text_area_and_replace_parse`, `replace_maps_captions_and_empty_hides`,
  `label_text_goes_into_the_svg`, `auto_height_and_text_area_scale_with_the_picture`,
  `label_text_becomes_paths_with_any_font_spec`, `replace_patterns_carry_the_number`,
  `width_and_position_parse_and_export`, `view_box_reads_both_quote_styles`,
  `fonts_next_to_the_pictures_turn_the_label_into_paths`,
  `export_lists_every_field_per_group` erweitert; Xvfb-Screenshot mit Test-Theme (Text im SVG,
  Auto-Höhe, Textbereich, Ersetzungen).

## BUG-038 - Solo-Buttons wie Radio-Buttons

- Status: Umgesetzt (2026-12-17).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Allgemeine anpassungen zum Solo Button
    - die solo buttons müssen quasi so was wie radio buttons sein, es darf immer nur einer aktiv
      sein.“
- Stand heute: Jeder Eingangskanal hat einen eigenen S-Knopf; mehrere Kanäle können gleichzeitig
  auf Solo stehen.
- Lösung: `EngineCommand::SetSolo` mit `solo: true` nimmt allen anderen Kanälen das Solo (Engine,
  gilt auch für MIDI); gui2 setzt es beim Klick sofort ebenso (optimistisch). Ausschalten betrifft
  nur den einen Kanal.
- Betroffene Komponenten: crates/lm-engine/src/engine.rs, crates/gui2/src/app.rs,
  Manual/Channels.md, Manual/de/Kanalbedienung.md, CLAUDE.md.
- Tests: Audiotest `mixer_solo_silences_the_other_strips` erweitert (Solo auf System nach Chat:
  System hörbar, nur ein Kanal auf Solo) – grün mit `with-test-daemon.sh`.

## BUG-039 - Fader folgt beim Ziehen nur über dem Fader

- Status: Umgesetzt (2026-12-17).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „wenn ich auf den fader klicke und die maus bewege bewegt sich der fader
  nur solange ich mit der maus über dem fader bin. Wenn ich rechts oder links daneben komme bewegt
  er sich nicht mehr. Das soll er aber tun solange ich die maustaste noch gedrückt habe.“
- Ursache: Beim Ziehen las der Fader die Mausposition mit `cursor.position_in(bounds)`, das
  außerhalb seiner Fläche nichts liefert; die Bewegung wurde verworfen. Dasselbe beim Farbfeld
  (COLOR) und beim Ziehen eines Punkts im EQ-Fenster. Das Farbfeld blieb zudem im Ziehen hängen,
  wenn die Taste außerhalb losgelassen wurde (das Loslassen kam nie an).
- Lösung: Während des Ziehens zählt die Position relativ zum Regler
  (`cursor.position_from(bounds.position())`), auch außerhalb; die Werte werden wie bisher auf ihren
  Bereich begrenzt. Das Farbfeld beendet das Ziehen bei jedem Loslassen. Der Drehregler rechnete
  schon mit der absoluten Position.
- Betroffene Komponenten: crates/gui2/src/components/fader.rs, color_pad.rs, eqpanel/mod.rs.
- Tests: gui2-Tests grün; Xvfb mit xdotool: Fader gegriffen, rechts daneben nach oben (+10,6 dB),
  links aus dem Kanal heraus nach unten (−50,5 dB), nach dem Loslassen keine Änderung mehr.

## BUG-040 - Kompaktmodi: schmalere Kanäle, Breiten und Abstände über das Theme

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Im Kompaktmodus 2, also dort wo nur noch die fader und die meeter zu sehen
  sind sollen die channel schmaler werden.
  der button bereich wird dort ja nicht mehr benötigt.
  Außerdem sollte sich entsprechend über das Theme einstellen lassen wie breit die einzelnen
  Bereiche in jedem dieser Kompatmodis ist.
  Vielleicht sollten wir dafür theme bereiche einführen so was wie [default], [small], [extrasmall]
  Außerdem sollten sich die abstände zwischen hardware kanälen, virtuellen kanälen, A Bussen und B
  Bussen über das theme einstellen lassen.
  Außerdem sollten sich die abstände zwischen den einzelnen kanälen einstellen lassen.
  Beispiel:
      hardware_spacing = 10 # abstand nach hardwäre kanälen.
      hardware_channel_spacing = 5 # abstand zwischen den einzelnen hardware kanälen, sofern mehr
      als einer.
      virtual_spacing = 10 # abstand nach virtuellen kanälen
      virtual_channel_spacing = 5 # abstand zwischen den den einzelnen virtuellen kanälen, sofern
      mehr als einer.
      bus_spacing = 10 # abstand nach bussen
      bus_a_spacing = 5 # abstand zwischen allen A Kanälen, sofern mehr als einer
      bus_b_spacing = 5 # abstand zwischen allen B Kanälen, sofern mehr als einer
      bus_ab_spacing = 5 #abstand zwischen A und B Kanälen
  dabei soll der wert 0 dafür sorgen dass alle kanäle ohne abstand direkt aneinander anschließen.“
- Stand heute: Ultra (Kompaktmodus 2) blendet Knopfspalte, dB-Anzeige und Gerätezeile aus, die
  Kanalbreite bleibt `strip_width`/`bus_width` aus `[shape]`, für alle Modi gleich. Die Abstände
  sind fest in `components/strip_rack.rs`: `GROUP_GAP` 16 px zwischen den Gruppen, `STRIP_GAP` 8 px
  zwischen den Kanälen; A- und B-Busse bilden eine Gruppe.
- Lösung: Formen je Ansicht: `[shape.compact]` und `[shape.ultra]` setzen beliebige `[shape]`-Felder
  nur für diese Ansicht (statt eigener Abschnitte `[default]`/`[small]`/`[extrasmall]`, damit alles
  Formbezogene unter `[shape]` bleibt). Ohne Angabe ist ultrakompakt schmal: Kanäle 84 px, Busse 94 px
  (Rand + Pegel + Skala + Fader, mit breiter Mulde breiter; `shapes::ultra_layer`). `strip_width`/
  `bus_width` jetzt 60–200. Abstände unter `[shape]` (0–60 px) wie vorgeschlagen:
  `hardware_spacing`, `hardware_channel_spacing`, `virtual_spacing`, `virtual_channel_spacing`,
  `bus_spacing` (nach den Bussen = rechter Rand), `bus_a_spacing`, `bus_b_spacing`, `bus_ab_spacing`;
  Standard wie bisher (16 / 8). Die Busse stehen dafür als A- und B-Reihe. Die Fensterbreite folgt
  Breiten und Abständen der Ansicht; beim Umschalten der Ansicht mit ↔ an auch die Breite.
- Betroffene Komponenten: crates/gui2/src/theme/{shapes,presets,mod,user}.rs,
  components/strip_rack.rs, app.rs, main.rs, Manual/themes/vintage-console-full.toml,
  Manual/Themes.md, Manual/de/Themes.md, Manual/TitleBar.md, Manual/de/Titelleiste.md, CLAUDE.md.
- Tests: `ultra_is_as_narrow_as_meter_scale_and_fader`, `density_layers_override_shape_fields`,
  `width_follows_theme_spacing_and_the_ultra_layer`, Export-Rundlauf um die Ebenen erweitert;
  Xvfb: Standard-Theme ultrakompakt (Kanäle 84, Busse 94, Fenster schmaler), Test-Theme mit
  Abständen 0/20/30 und `[shape.ultra]`.

## BUG-041 - Pegelanzeige: RMS als Linie, Pegel als Balken, alle Farben über das Theme

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Beim Meeter wird aktuell der rms wert als heller grüner balken
  dargestellt, der allgemeine audio level als etwas dunklere version und der
  peak als kleiner weißer punkt.
  Ich möchte gerne weitere varianten über das theme anpassbar haben.
  rms als linie ähnlich wie peak, der allgemeine audio level als normal heller pegel und der peak
  weiter als weiße linie.
  Allgemein sollen dabei die farben aller elemente über das theme anpassbar sein.“
- Stand heute: `components/meter.rs`: RMS als voller Balken in der Zonenfarbe, der Bereich bis zum
  Peak in der Zonenfarbe mit `meter_peak_opacity` (oder `meter_peak_low/mid/high/clip`), der
  gehaltene Peak (`hold`, 1,5 s) als Strich in `ink`. Darstellungsformen über `meter_style`; die
  Zuordnung „was ist Balken, was ist Linie“ lässt sich nicht wählen, die Farbe des Peak-Strichs ist
  keine eigene Rolle.
- Lösung: `[shape]` `meter_mode = "rms"` (Standard, wie bisher) oder `"peak"`: Spitzenpegel als
  heller Balken, RMS als 2-px-Linie, Haltelinie weiter als Strich; gilt für alle `meter_style`.
  Farben: neue Rollen `meter_rms_line` (RMS-Linie) und `meter_hold` (Haltelinie, deckend: `ink` zu
  85 % auf `meter_bg` wie bisher; in eigenen Themes abgeleitet). Zusammen mit den vorhandenen
  `meter_low/mid/high/clip`, `meter_peak_*` und `meter_bg` sind alle Teile einstellbar.
- Betroffene Komponenten: crates/gui2/src/components/meter.rs,
  crates/gui2/src/theme/{tokens,shapes,presets,mod,user}.rs, Manual/themes/vintage-console-full.toml,
  Manual/Meters.md, Manual/de/Pegelanzeige.md, Manual/Themes.md, Manual/de/Themes.md, CLAUDE.md.
- Tests: gui2-Tests grün; Xvfb mit Testton (Sinus mit Spitzen) in „System“: `"rms"` und `"peak"`
  nebeneinander (RMS-Linie cyan, Haltelinie weiß).

## BUG-042 - FX-Kette per Drag-and-drop sortieren

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Die effekt kette im FX Popup soll sich auch per drag'n'drop sortieren
  lassen. Dabei wird der effekt erst beim ablegen an der neuen stelle
  aktiv.“
- Stand heute: Die Kette im FX-Fenster wird mit ↑/↓ je Eintrag umgestellt (`MoveChainItem`, sofort
  wirksam); Ziehen gibt es nicht.
- Lösung: Jede Zeile der Kette hat links einen Griff ⠿; ziehen zeigt die gezogene Zeile hervorgehoben
  und eine Linie an der Ablagestelle; verschoben wird erst beim Loslassen über einer Zeile (derselbe
  Weg wie ↑/↓, `MoveChainItem`), außerhalb der Liste oder mit Esc bricht es ab. Die Kettenspalte ist
  15 px breiter (Griff).
- Betroffene Komponenten: crates/gui2/src/components/fxpanel/mod.rs, crates/gui2/src/app.rs,
  Manual/Plugins.md, Manual/de/Plugins.md, CLAUDE.md.
- Tests: gui2-Tests grün; Xvfb mit xdotool: EQ am Griff auf GATE gezogen – während des Ziehens
  Linie über GATE und Reihenfolge unverändert, nach dem Loslassen EQ, GATE, COMP.

## BUG-043 - NET-Knopf bleibt bei ausgeschaltetem VBAN; besser eine eigene Zeile

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Wenn ich VBAN ausschalte verschwindet der NET Button nicht mehr solange
  noch ein Sender Konfiguriert ist. Außerdem sollte der Net Button sich
  nicht zusätzlich den platz mit upmix und mute teilen sondern lieber
  darunter stehen.“
- Stand heute: Der NET-Knopf erscheint, sobald ein Bus einen Sender hat (`App::bus_net_view`), auch
  bei ausgeschaltetem Netzwerk-Hauptschalter; dann sagt nur der Tooltip „Network audio is switched
  off in the settings“ (`master_off`). Er steht in einer Reihe mit UPMIX und M
  (`components/bus_strip.rs`).
- Lösung: `App::net_badge` liefert keinen Knopf, solange der Netzwerk-Hauptschalter aus ist (der
  Tooltip-Hinweis darauf und seine Übersetzungen entfallen). NET steht in einer eigenen Zeile über
  die ganze Breite unter UPMIX/M; zeigt irgendein Bus NET, halten die anderen die Zeile frei
  (`net_row` aus `strip_rack`), damit Meter, Fader und Knöpfe aller Busse auf einer Höhe bleiben.
  Die Fader der Busse werden dann um diese Zeile kürzer.
- Betroffene Komponenten: crates/gui2/src/app.rs, state/mixer.rs, components/bus_strip.rs,
  components/strip_rack.rs, lm-i18n-Sprachdateien, Manual/Network.md, Manual/de/Netzwerk.md,
  Manual/Channels.md, Manual/de/Kanalbedienung.md, CLAUDE.md.
- Tests: gui2- und lm-i18n-Tests grün; Xvfb mit einem Sender auf A1 im Profil: Netzwerk an → NET in
  eigener Zeile unter UPMIX/M, andere Busse bündig; Netzwerk aus → kein NET, keine Zeile.

## BUG-044 - Kanäle in sortierbare Sektionen aufteilen (Reihenfolge über das Theme)

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „können wir die kanal darstellung in sortierbare sektionen aufteilen?
  Also bei den Hardware und virtuellen Kanälen: meter, fader und buttons > sektion2, Knöpfe
  eq,dyn,fx > sektion 3, regler gate, comp > sektion 4 color pad > sektion 5, app liste > sektion 6.
  Bei Bussen: meter, fader > sektion 2, regler lim, delay > sektion 3, buttons upmix, mute, net... >
  sektion 4.
  sektion 1 ist dabei dann die Geräte und Channel Auswahl.
  Und dann im theme die möglichkeit bieten die reihenfolge der sektionen umzustellen.“
- Stand heute: Die Reihenfolge ist fest in `input_strip::view` und `bus_strip::view`; die
  Kompaktmodi blenden Teile davon aus (`strip_rack::Density`).
- Lösung: `[shape]` `strip_sections` (Namen `header`, `fader`, `functions`, `knobs`, `color`, `apps`)
  und `bus_sections` (`header`, `fader`, `knobs`, `buttons`) legen die Reihenfolge fest, wie
  vorgeschlagen eingeteilt (Sektion 1 = Kopf mit Gerät/Kanal). Nicht genannte folgen in der üblichen
  Reihenfolge; doppelte und unbekannte Namen sind Fehler. Die Kompaktansichten blenden dieselben
  Sektionen aus, wo immer sie stehen; die Trennlinie im Eingangskanal folgt der Fader-Sektion, beim
  Bus gehört sie wie bisher zu `knobs` (zwischen Latenzzeile und LIM/DELAY).
- Betroffene Komponenten: crates/gui2/src/components/{input_strip,bus_strip}.rs,
  crates/gui2/src/theme/{shapes,presets,user}.rs, lm-i18n-Sprachdateien,
  Manual/themes/vintage-console-full.toml, Manual/Themes.md, Manual/de/Themes.md, CLAUDE.md.
- Tests: `section_order_parses_and_completes`; gui2- und lm-i18n-Tests grün; Xvfb mit umgestellter
  Reihenfolge (normal und kompakt).

## BUG-045 - Elbow-Rahmen um die Kanalgruppen (Starship Console), auch nur oben/unten

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „Für das Theme Star Ship Console benötigen wir noch eine Möglichkeit einen
  Rahmen um die hardware kanäle, virtuellen kanäle und busse darzustellen,
  ich glaube die es war frame="elbow"
  am besten gibt es auch für den äußeren rahmen die möglichkeit nicht nur einen rahmen oben links
  und unten anzuzeigen sondern auch nur oben und unten, dann könnten die busse A und B auch seperat
  dargestellt werden in dem man sie entweder mit rahmen links und spacing nach A anzeigt oder ohne
  rahmen links und mit spacing 0 nach A.
  Ich habe mal in den Bildern Assets/example_star_ship_1.png und Assets/example_star_ship_2.png
  versucht zu skitzieren was ich meine.“
- Stand heute: `frame = "elbow"` (`components/elbow.rs`) zeichnet die Winkelbalken oben/links/unten
  nur um jeden einzelnen Kanal (`frame_input`, `frame_bus`) und um Dialoge, nicht um die Gruppen.
  Skizzen (Assets/example_star_ship_1.png, _2.png): ein äußerer Rahmen je Gruppe in eigener Farbe
  mit der Gruppenbeschriftung („Hardware +“, „Virtual +“, „Buses A+ B+“) im oberen Balken; Bild 1
  mit allen Bussen in einem Rahmen, Bild 2 mit A- und B-Bussen in getrennten Rahmen („B+“ ohne
  linken Balken direkt an A anschließend).
- Lösung: `[shape]` `group_frame = "elbow"` zeichnet um jede Kanalgruppe einen Ellbogen-Rahmen
  (`elbow::group`, derselbe `StripFrame` wie bei den Kanälen): oberer Balken mit Gruppenname und
  „+“, linker und unterer Balken. Farben: neue Rollen `frame_hardware`, `frame_virtual`,
  `frame_bus_a`, `frame_bus_b` (in eigenen Themes ohne Angabe aus `frame_input`/`frame_bus`).
  `bus_frame_split = true` trennt A- und B-Busse in zwei Rahmen („Buses +A“ / „+B“), Abstand
  `bus_ab_spacing` (BUG-040). `hardware_frame_left`, `virtual_frame_left`, `bus_frame_left`,
  `bus_b_frame_left = false` lassen den linken Balken weg (nur oben und unten, links ohne Rundung):
  mit Abstand 0 setzt der B-Rahmen den A-Rahmen nahtlos fort (Skizze 2). Das Fenster wird 22 px
  höher, damit die Fader ihre Länge behalten. Starship Console hat die Rahmen eingeschaltet, Farben
  nach den Skizzen (Hardware #FF9900, Virtual #CC99CC, A #CC6666, B #FF9966), alle Busse in einem
  Rahmen wie Skizze 1.
- Nachtrag (Nutzer: „ok“): Die Kanalrahmen haben eigene Rollen nach Art, `strip_frame_hardware`,
  `strip_frame_virtual`, `strip_frame_bus_a`, `strip_frame_bus_b` (Standard `frame_input` bzw.
  `frame_bus`); Starship wie die Skizzen (virtuelle lila, A rot, B braun #C07A50).
- Betroffene Komponenten: crates/gui2/src/components/{elbow,strip_rack}.rs,
  crates/gui2/src/theme/{tokens,shapes,presets,mod,user}.rs, Manual/themes/starship-console.toml,
  Manual/themes/vintage-console-full.toml, Manual/Themes.md, Manual/de/Themes.md, CLAUDE.md.
- Tests: gui2-Tests grün (Kontrastregeln um die neuen Rollen erweitert, Starship-Kopie und
  vollständige Vintage-Datei angepasst); Xvfb: Starship Console, getrennte Busrahmen mit Abstand,
  nahtlos ohne linken Balken.

## BUG-046 - DYN-Fenster: letzter Regler links angeschnitten

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „auf dem Dynamics popup wird die grafik des letzten reglers links
  angeschnitten.“
- Stand heute: Noch nicht nachgestellt (Ursache unbestätigt).
- Ursache: Das DYN-Fenster rechnete mit festen 46 px je Reglerspalte. Mit größerem `knob_size`
  (LED-Theme: 45) ist ein Regler 49 px breit (Durchmesser + 4 px); die Reihe wurde zu eng und iced
  drückte den letzten Regler (MAKEUP, HOLD) zusammen: LED-Ring links und Beschriftung angeschnitten.
- Lösung: Die Fensterbreite rechnet mit der wirklichen Reglerbreite
  (`dynpanel::panel_w`, `knob::widget_width`); beim Standard (28 px) bleibt sie wie bisher. Das
  UPMIX-Fenster hat genug Reserve (430 px für sechs Regler).
- Betroffene Komponenten: crates/gui2/src/components/dynpanel/mod.rs, components/knob.rs.
- Tests: gui2-Tests grün; Xvfb-Screenshot des DYN-Fensters mit dem LED-Theme vorher (MAKEUP/HOLD
  angeschnitten) und nachher (alle fünf Regler vollständig).

## BUG-047 - Ducking je Kanal im DYN-Fenster

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „auf der dynamics seite hätte ich gerne die möglichkeit pro kanal ein
  ducking zu konfigurieren. Dabei soll er andere Spuren automatisch
  absenken. die abzusenkenden spuren sollen dabei auswählbar sein und die
  absenkung soll einstellbar sein über regler pegel, attack und release.“
- Stand heute: Es gibt kein Ducking; Gate und Kompressor arbeiten nur auf dem eigenen Kanal (kein
  Sidechain zwischen Kanälen in `mixer/dsp.rs`). Braucht Engine, Protokoll, Profil und GUI.
- Festgelegt (Nutzer: „ja mit pegel ist die absenkung in db gemeint, ansonsten ok.“): Regler
  Schwelle, Absenkung (dB), Attack, Release plus Auswahl der abzusenkenden Kanäle.
- Lösung: `StripState.duck` (`DuckParams`, im Profil), `EngineCommand::SetDuckParams`. Im Mischkern
  misst der auslösende Kanal nach seinen Effekten und vor dem Fader (`lm_dsp::Ducker`: Pegelfolger
  mit 50 ms Abfall, Absenkung gleitet mit Attack hinein, mit Release zurück; stumm = still); jeder
  Zielkanal wird vor seinem Fader mit der stärksten Absenkung seiner Auslöser multipliziert, weich
  über den Block. Steht der Auslöser in der Verarbeitung nach dem Ziel, wirkt es einen Block später
  (bei 1024 Samples ~21 ms). Entfernte Kanäle verschwinden aus den Zielen (auch beim Laden). DYN-
  Fenster: Abschnitt „DUCKING“ mit Kanal-Umschaltern, THRESH, DEPTH, ATTACK, RELEASE, ON/OFF, RESET;
  der Inhalt scrollt (eigene schmale Leiste, damit kein Regler angeschnitten wird, vgl. BUG-046).
- Betroffene Komponenten: crates/lm-dsp/src/{duck,lib}.rs, crates/lm-protocol/src/lib.rs,
  crates/lm-engine/src/{engine,persist}.rs, crates/lm-engine/src/mixer/{dsp,fx}.rs,
  crates/lm-engine/tests/audio.rs, crates/gui2/src/components/{dynpanel/mod,knob}.rs,
  crates/gui2/src/app.rs, lm-i18n-Sprachdateien, Manual/Channels.md, Manual/de/Kanalbedienung.md,
  CLAUDE.md.
- Tests: `lowers_to_the_depth_and_releases`, `quiet_muted_or_off_leaves_the_targets_alone` (lm-dsp),
  `ducking_lowers_the_target_strip_by_the_depth` (Mischkern), `sanitize_drops_duck_targets_that_do_
  not_exist`, Audiotest `mixer_ducking_lowers_the_target_strip` (System senkt Music um 12 dB, aus →
  zurück); `make test-audio` 45/45 grün; Xvfb-Screenshot des DYN-Fensters.

## BUG-048 - Skalierung der Oberfläche in den Einstellungen

- Status: Umgesetzt (2026-12-30).
- Priorität: Offen (nicht angegeben)
- Beschreibung (Nutzer): „ich möchte gerne noch eine Skalierungs möglichkeit haben ggf über dpi
  anpassung, die aktuelle darstellung entspricht dabei 130% welche in meinem
  system momentan eingestellt ist.
  die skalierung soll in den User Interface einstellungen anpassbar sein.“
- Stand heute: gui2 übernimmt den Skalierungsfaktor des Systems; eine eigene Einstellung gibt es
  nicht (iced kennt `scale_factor` je Fenster).
- Lösung: ⚙ → Oberfläche → Skalierung: 75–200 % relativ zur Systemeinstellung (100 % = wie bisher,
  bei 130 % im System also die heutige Darstellung); die Seite zeigt Systemwert und Ergebnis
  („now 130 %; in effect: 162 %“). Relativ statt absolut, weil der Faktor beim Öffnen des Fensters
  feststehen muss, der des Systems aber erst danach bekannt ist. Umsetzung über iceds
  `scale_factor`; gespeichert in `window.json` `ui_scale`; wirkt sofort, das Fenster behält seinen
  Inhalt und ändert seine Größe.
- Betroffene Komponenten: crates/gui2/src/{main,app}.rs, services/window_prefs.rs,
  components/ui_settings.rs, lm-i18n-Sprachdateien, Manual/TitleBar.md, Manual/de/Titelleiste.md,
  Manual/README.md, Manual/de/README.md, CLAUDE.md.
- Tests: gui2- und lm-i18n-Tests grün; Xvfb: Start mit `ui_scale = 1.25` (Fenster 1286 × 838 =
  1,25 × 1029 × 670, Inhalt passt), Umschalten auf 100 % im laufenden Programm (1029 × 670).

