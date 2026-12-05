# Plan: MIDI-Steuerung mit Lernmodus

Stand: 2026-12-05, Branch `feature/midi-learn`. Phase 0 bis 4 erledigt bis auf den Test beim Nutzer
(Ergebnisse unten), Entscheidungen E1–E4 getroffen (am Ende). Punkte mit
**[ungeprüft]** werden in Phase 0 geklärt, offene Entscheidungen stehen am Ende (E1–E4).

## Ergebnisse Phase 0

**Beim Nutzer (2026-12-05), Oxygen Pro 49 eingesteckt**, `pw-link -o`:

```
Midi-Bridge:Midi Through: Port-0 (capture)
Midi-Bridge:Oxygen Pro 49: USB MIDI (capture)
Midi-Bridge:Oxygen Pro 49: MIDI DIN (capture)
Midi-Bridge:Oxygen Pro 49: Mackie/HUI (capture)
Midi-Bridge:Oxygen Pro 49: Editor (capture)
bluez_midi.server:out
```

Folgerungen:
- WirePlumber legt die ALSA-MIDI-Brücke an. Alle Hardware-Geräte hängen als Ausgangsports an
  **einem** Knoten `Midi-Bridge`, nicht als eigene Knoten. Der PipeWire-Weg funktioniert also
  für echte Geräte.
- Ein Gerät kann **mehrere Ports** haben. Beim Oxygen Pro 49 sind es vier: USB MIDI, MIDI DIN,
  Mackie/HUI, Editor. Welcher Port die Fader und Regler sendet, ist **[ungeprüft]**; vermutlich
  „USB MIDI“, im DAW-Modus eventuell „Mackie/HUI“.
- Deshalb werden **Ports** verbunden, nicht Knoten. `lm.midi` hört auf alle MIDI-Ausgangsports
  außer:
  - `Midi Through` (ALSA-Durchleitung: Echo von Programmen, kein Gerät);
  - eigenen `lm.*`-Ports;
  - Ports von Programmen.
- `bluez_midi.server` (Bluetooth-MIDI) ist eine Gerätequelle und wird mit verbunden.
- **Gerätename** (E2) = Portname ohne „ (capture)“, z. B. `Oxygen Pro 49: USB MIDI`. Er enthält
  keine ALSA-Client-Nummer und ist damit über Neustarts stabil. Ob er sich beim Umstecken an
  einen anderen USB-Port ändert, ist **[ungeprüft]**.
- Beim Nutzer: PipeWire **1.6.2**; alle 12 MIDI-Ports melden `format.dsp` = „8 bit raw midi“.

**Spike** (`docs/spikes/midi-filter-spike.c`, C, zwei pw_filter): Ein Sender mit MIDI-Ausgang
schreibt CC 7 und Note 36 entweder als `SPA_CONTROL_Midi` oder als `SPA_CONTROL_UMP` (MIDI 1.0 in
UMP, Typ 2). Ein Empfänger hat einen Eingang „8 bit raw midi“, ohne Angabe von Kontrolltypen, und
druckt, was ankommt. Gelaufen im privaten Testdaemon:

| PipeWire | Sender schreibt | Empfänger bekommt |
|---|---|---|
| 1.4.2 (Entwicklungscontainer) | Midi | Midi `b0 07 10`, `90 24 64` |
| 1.4.2 | UMP | **Midi** `b0 07 10` (PipeWire wandelt um) |
| 1.0.5 (noble-Umgebung) | Midi | Midi `b0 07 10`, `90 24 64` |
| 1.0.5 | UMP | UMP unverändert (`10 07 b0 20`, also das 32-Bit-Wort 0x20b00710 in Little Endian) |

Folgerungen:
- Ein Eingangsport „8 bit raw midi“ ohne `SPA_FORMAT_CONTROL_types` bekommt ab 1.4 klassische
  MIDI-Bytes, auch wenn die Quelle UMP liefert. Auf 1.0 liefern Geräte (ALSA-Brücke) ohnehin
  MIDI.
- `lm.midi` wertet deshalb `SPA_CONTROL_Midi` aus und dekodiert **zusätzlich** UMP-Nachrichten
  vom Typ 2 (MIDI-1.0-Kanalnachricht: Status, Daten1, Daten2 im 32-Bit-Wort). Das ist eine
  Absicherung für UMP-Sender auf 1.0. Andere Kontrolltypen werden ignoriert.
- Dass die Umwandlung auch auf 1.6 für die echte Midi-Bridge gilt, ist **[ungeprüft]**. Das
  zeigt der erste Test mit dem Oxygen Pro 49.
- Phase 0 ist damit abgeschlossen: **PipeWire-MIDI**, kein ALSA-Sequencer.

## Ziel

- Bedienelemente von JAMMeeter lassen sich mit Reglern, Fadern und Tasten **beliebiger
  MIDI-Geräte** verknüpfen.
- **Lernmodus:** Der Nutzer schaltet ihn ein, klickt ein Bedienelement an und bewegt dann einen
  Regler am Gerät. Danach sind beide verknüpft.
- Die Verknüpfungen gehören zum **Profil** (Nutzerentscheidung 2026-12-05).
- Funktioniert auch bei verstecktem Fenster (Tray): Die Zuordnung läuft in der Engine.
- Kein Gerät wird vorausgesetzt. Getestet wird mit einem M-Audio Oxygen Pro 49 (Gerät des
  Nutzers), ausgelegt für jedes Gerät, das CC- oder Noten-Nachrichten sendet.

Nicht Ziel der ersten Version:
- Rückmeldung an das Gerät (LEDs, Motorfader, Displays), also kein MIDI-Ausgang;
- 14-Bit-CC (MSB/LSB-Paare), NRPN, Pitch Bend als Fader, Mackie Control / HUI;
- Regler in den Fenstern EQ, DYN, FX, Upmix und Parameter eigener Plugins;
- Profilwechsel per Program Change.
Die Datenstruktur soll diese Erweiterungen später ohne Formatbruch erlauben.

## Wie MIDI ankommt: PipeWire statt ALSA direkt

Möglichkeiten:

| Weg | Für | Gegen |
|---|---|---|
| **PipeWire-MIDI**: ein eigener Knoten `lm.midi` mit MIDI-Eingangsport, verbunden mit den MIDI-Quellen im Graphen | Kein neuer Systemzugang, alles im eigenen PipeWire-Kontext wie der Rest. Gerät ein/aus ist ein Registry-Ereignis wie bei Audio-Geräten (LinkManager-Muster). **Testbar im privaten Testdaemon:** Ein Test-Knoten mit MIDI-Ausgang ersetzt das Gerät. | Das MIDI-Format hat sich geändert: PipeWire 1.0 (noble) nutzt `SPA_CONTROL_Midi`, ab 1.4 ist `SPA_CONTROL_UMP` Standard, `SPA_CONTROL_Midi` gilt als veraltet (`spa/control/control.h`). Ob PipeWire zwischen beiden umwandelt, ist **[ungeprüft]**. Hardware erscheint nur, wenn WirePlumber die ALSA-MIDI-Brücke anlegt ("Midi-Bridge"), **[ungeprüft]** für 24.04 und 26.04. |
| **ALSA-Sequencer** direkt (z. B. Crate `midir`) | Bewährt, sieht jedes Gerät unabhängig vom Session-Manager | Braucht `/dev/snd/seq`. Den gibt es in der Entwicklungs- und CI-Umgebung nicht (geprüft: kein `/dev/snd` im Container), Tests mit echtem MIDI-Weg wären dort unmöglich. Neue Abhängigkeit, zweiter Ereignisweg neben PipeWire. |

**Vorschlag:** PipeWire-MIDI. ALSA-Sequencer nur als Rückfall, falls Phase 0 zeigt, dass
Hardware-Controller auf 24.04 nicht im PipeWire-Graphen auftauchen.

Eigener Knoten statt Port an `lm.engine`: `lm.engine` wird bei jedem neuen Kanal oder Bus neu
angelegt (`mixer_install_node`). Ein MIDI-Port dort würde dabei jedes Mal verschwinden und neu
verbunden. `lm.midi` lebt dagegen von Start bis `Shutdown` und ist nicht zeitkritisch.

Die Sauberkeitsregel gilt auch hier: Nach dem Beenden zeigt `pw-dump` keinen `lm.*`-Knoten.

## Datenmodell (`lm-protocol`)

Umgesetzt in `crates/lm-protocol/src/midi.rs` (Phase 1). Die Skizze von vorher wurde dabei
TOML-freundlicher:

- `MidiSource { kind: Cc | Note, channel, number }`.
- `MidiTarget { control: MidiControl, strip: Option<StripId>, bus: Option<BusId> }`.
  `MidiControl` hat 15 Werte: `gain`, `mute`, `solo`, `route`, `sync`, `gateThreshold`,
  `gateOn`, `compThreshold`, `compOn`, `eqOn`, `dynOn`, `fxOn`, `limiterThreshold`, `limiterOn`,
  `extraDelay`. Dazu gibt es Bereich (`range`), Zuständigkeit (Kanal, Bus oder beides, `scope`)
  und die Art für neue Verknüpfungen (`default_mode`).
- `MidiBinding { device, source, #[serde(flatten)] target, mode }`.
- `MidiConfig { bindings, soft_takeover }`.

Im Profil sieht das so aus:

```toml
[[midi.bindings]]
device = "Oxygen Pro 49: USB MIDI"
source = { kind = "cc", channel = 0, number = 7 }
control = "gain"
strip = 1
mode = "absolute"
```

Welche Regler und Knöpfe ein Kanal genau hat, wird beim Umsetzen aus `input_strip.rs` und
`bus_strip.rs` übernommen. Die Liste oben ist der Rahmen, keine fertige Aufzählung.

- **Ziele** hängen an `StripId` und `BusId` wie Routen und Profile. Ein Kanal, der gelöscht
  wird, nimmt seine Verknüpfungen mit (`RemoveStrip`/`RemoveBus`).
- **Gerätename:** stabil über Neustarts, also aus Knoten- oder Portbeschreibung ohne die
  wechselnde ALSA-Client-Nummer. Wie der Name bei der Midi-Bridge genau aussieht,
  **[ungeprüft]** (Phase 0).
- **Eine Quelle steuert genau ein Ziel.** Lernt man eine schon belegte Quelle neu, wandert sie.
  Ein Ziel darf mehrere Quellen haben (z. B. Fader am Keyboard und am zweiten Controller).
- **Profil:** `Profile.midi: Vec<MidiBinding>` mit `#[serde(default)]`. Alte Profile laden
  unverändert. serde-Format camelCase wie der Rest, Test im Protokoll-Roundtrip.
- **Fader-Verlauf:** CC 0–127 wird über denselben Verlauf wie der Bildschirm-Fader auf dB
  abgebildet. 0 ist ganz unten, 127 ganz oben, und um 0 dB wird fein geregelt.
  `pos_to_db`/`db_to_pos` liegen heute in `crates/gui2/src/utils/db.rs`. Sie ziehen in ein
  gemeinsames Crate (`lm-protocol` oder `lm-dsp`), damit Engine und GUI dieselbe Rechnung
  nutzen.
- **Knöpfe:**
  - `Toggle`: jede Note-On bzw. jeder CC-Wert ≥ 64 schaltet um. Der Normalfall für Pads und
    Tasten.
  - `Momentary`: an, solange gedrückt.
  - Im Lernmodus wird die Art vorgeschlagen: Note → Toggle, CC an einem Knopf → Toggle, CC an
    einem Fader oder Regler → Absolute.

## Ablauf in der Engine (`lm-engine`, Modul `midi/`)

- `lm.midi` (pw_filter, ein MIDI-Eingangsport) wird beim Graphaufbau angelegt, nur wenn MIDI
  eingeschaltet ist (E1).
- **Verbinden:** Der LinkManager bekommt als gewünschte Routen „jede MIDI-Quelle → `lm.midi`“.
  - MIDI-Quellen sind Knoten oder Ports mit MIDI-Format, die von einem Gerät stammen.
  - Eigene Knoten und die von anderen Programmen werden nicht verbunden. Ob sich das sauber
    unterscheiden lässt, **[ungeprüft]**.
- **Ereignisweg:**
  - Der Prozess-Callback von `lm.midi` liest die Sequenz, filtert CC und Note-On/Off und legt
    sie mit Gerätekennung in einen lock-freien Ring.
  - Die Engine leert den Ring im 30-Hz-Tick. Das sind bis zu 33 ms Verzögerung, für Fader
    ausreichend.
  - Bei schnellen Bewegungen zählt pro Ziel und Tick nur der letzte Wert, so laufen keine
    Befehle auf.
- **Lernen:**
  - `EngineCommand::MidiLearn { target: Option<MidiTarget> }` mit `Some` wartet auf die nächste
    CC- oder Note-On-Nachricht. Daraus wird die Verknüpfung, und die Engine meldet
    `EngineEvent::MidiLearned { binding }`.
  - Note-Off und CC-Wert 0 einer losgelassenen Taste lösen nichts aus.
  - `None` bricht ab.
- **Anwenden:**
  - Eine gelernte Nachricht wird zum selben internen Aufruf wie der entsprechende
    `EngineCommand` (z. B. `SetGain`). Es gibt keine zweite Logik.
  - Weil Gain-Befehle absichtlich keinen `State` erzeugen, meldet die Engine MIDI-Änderungen
    über ein schlankes `EngineEvent::ControlChanged { target, value }`. Die GUI zieht Fader und
    Knöpfe nach.
- **Soft Takeover (Fader ohne Motor):**
  - Weicht die Hardware-Stellung vom aktuellen Wert ab, übernimmt der Regler erst, wenn er den
    aktuellen Wert erreicht oder überquert. Sonst springt die Lautstärke beim ersten Anfassen.
  - Die GUI zeigt in dieser Zeit die Geräte-Stellung als kleine Markierung (optional).
  - Abschaltbar pro Profil.
- **Befehle:** `SetMidiEnabled`, `MidiLearn`, `RemoveMidiBinding`, `SetMidiBindingMode`,
  `ClearMidiBindings`.
- **Status in `AppState`:** `midi_enabled`, `midi_devices` (erkannte Geräte mit Name und ob
  verbunden), `midi_bindings`.
- **Fehler:** Probleme mit dem Knoten oder unbekanntem Format melden sich einmal als
  `EngineEvent::MidiError`, übersetzt mit `tr!`.

## Oberfläche (gui2)

- **Titelleiste:** Knopf **MIDI** links von ↕, nur sichtbar, wenn MIDI eingeschaltet ist.
  - Klick schaltet den Lernmodus ein oder aus, Esc beendet ihn ebenfalls.
  - Im Lernmodus leuchtet der Knopf wie ein aktiver Schalter (`control`).
- **Lernmodus im Mischpult:**
  - Jedes lernbare Element bekommt einen Rahmen. Belegte Elemente zeigen zusätzlich eine kleine
    Marke (z. B. „CC 7“ oder „N 36“; Tooltip mit Gerät und Art).
  - Klicks verändern im Lernmodus keine Werte.
  - Klick auf ein Element wählt es aus: Rahmen blinkt, `MidiLearn { target }` geht an die
    Engine. Kommt `MidiLearned`, ist die Marke da und das Element nicht mehr ausgewählt.
  - Rechtsklick auf ein belegtes Element entfernt die Verknüpfung.
  - Umsetzung als Wrapper-Widget `components/midi_learn.rs`: legt sich um Fader, Knopf oder
    Regler, fängt im Lernmodus die Maus ab und zeichnet Rahmen und Marke.
    Ohne Lernmodus reicht er alles durch und kostet nichts.
  - Farben nur aus dem Theme. Vorschlag: vorhandene Rollen (`control` für Rahmen,
    `text_on_color` für die Marke). Ist eine neue Rolle nötig, bekommt jedes Theme einen Wert
    (`docs/PlanThemes.md`).
- **Einstellungen:** neuer Reiter **MIDI** im ⚙-Dialog (`components/midi_settings.rs`), mit:
  - Hauptschalter;
  - Liste der erkannten Geräte;
  - Soft Takeover an/aus;
  - Tabelle der Verknüpfungen des Profils (Gerät, Nachricht, Ziel, Art) mit × und Auswahl der
    Art;
  - „Alle entfernen“;
  - kurzer Hilfetext zum Lernmodus.
- **Texte** über `tr!` mit Einträgen in `de.toml` und `fr.toml`. Abkürzungen wie CC oder
  MIDI bleiben unübersetzt.

## Tests

- **`make test`:**
  - Zuordnung von CC-Werten auf dB: 0 → ganz unten, 127 → +12 dB (Maximum), Mitte liegt wie
    beim Bildschirm-Fader.
  - Toggle/Momentary; Soft Takeover (übernimmt erst beim Erreichen, von oben und von unten).
  - Neu-Lernen verschiebt eine Quelle; Löschen eines Kanals entfernt seine Verknüpfungen.
  - Profil ohne `midi` lädt; serde-Format von `MidiBinding`.
  - Parser für MIDI-Bytes (laufender Status, Note-On mit Velocity 0 = Note-Off, SysEx und
    Clock werden übersprungen) und, falls nötig, für UMP.
- **`make test-audio`** (privater Daemon, kein Gerät nötig):
  - Ein Test-Knoten mit MIDI-Ausgang sendet CC.
  - Prüfungen: `lm.midi` wird verbunden; Lernen erzeugt die Verknüpfung; ein CC-Wert senkt den
    gemessenen Pegel um den erwarteten dB-Wert; eine Note schaltet Mute.
  - Nach `Shutdown` gibt es keinen `lm.midi`-Knoten mehr.
  - Möglichst auf PipeWire 1.0 (noble-Umgebung) und 1.4+ ausführen, wegen des Formatwechsels.
- **GUI unter Xvfb:** Screenshots von Lernmodus, Marken und MIDI-Reiter in allen drei
  Sprachen; nichts läuft über.
- **Beim Nutzer mit dem Oxygen Pro 49:**
  - Fader, Drehregler, Pads und Tasten lernen;
  - Neustart, dann sind die Verknüpfungen wieder da;
  - Ab- und Anstecken während des Betriebs;
  - Profilwechsel.

## Phasen

0. **Klären (Spike, kein Produktcode):**
   - Im Testdaemon (1.4.2) und in der noble-Umgebung (1.0.5) einen pw_filter mit MIDI-Port
     anlegen und von einem Test-Knoten Nachrichten empfangen.
   - Festhalten, in welchem Format (Midi oder UMP) sie ankommen und ob PipeWire umwandelt.
   - Beim Nutzer: `pw-dump`/`pw-link -l` mit eingestecktem Oxygen Pro 49 zeigt, wie das Gerät im
     Graphen heißt (Knoten- und Portnamen, Midi-Bridge) und ob WirePlumber es überhaupt
     einbindet.
   - Daraus folgt die Entscheidung PipeWire-MIDI oder ALSA-Sequencer. Ergebnis hier eintragen.
1. **Protokoll und Logik:**
   - Typen, Profilfeld, Fader-Verlauf in ein gemeinsames Crate.
   - Zuordnungs- und Takeover-Logik als reiner Code mit Unit-Tests.
2. **Engine:**
   - `lm.midi`, Verbinden, Ereignisweg, Lernen, Anwenden, `ControlChanged`;
   - Audiotests.
3. **Oberfläche:**
   - Lern-Wrapper in Eingangs- und Bus-Kanälen;
   - MIDI-Knopf in der Titelleiste und MIDI-Reiter;
   - Übersetzungen, Screenshots.
4. **Doku:**
   - `Manual/Midi.md` und `Manual/de/Midi.md` mit Sprachumschaltzeile;
   - README EN/DE (Funktionsliste);
   - CLAUDE.md (Abschnitt MIDI);
   - Protokolleintrag je Phase.
   - Test beim Nutzer.
5. *(später)* Rückmeldung an Geräte (MIDI-Ausgang, LEDs, Motorfader), 14-Bit-CC, relative
   Drehgeber, Regler der Effektfenster und Plugin-Parameter, Program Change → Profil.

## Entscheidungen (2026-12-05, Nutzer: „ja“ zu den Vorschlägen)

- **E1 – Hauptschalter:** MIDI ist global ein- und ausschaltbar (`config.toml` `midi_enabled`),
  standardmäßig **an**. Gilt auch für eine `config.toml` von vor MIDI.
  **Geändert 2026-12-05 (Nutzer):** standardmäßig **aus**, auch für eine `config.toml` von vor
  MIDI. Erst nach dem Einschalten unter ⚙ → MIDI gibt es `lm.midi` und den Knopf MIDI.
- **E2 – Gerätebindung:** Eine Verknüpfung gilt für das Gerät, auf dem gelernt wurde. In der
  Tabelle lässt sie sich auf „jedes Gerät“ umstellen (`device = None`).
- **E3 – Soft Takeover:** standardmäßig an, abschaltbar pro Profil (`soft_takeover`).
- **E4 – Umfang der ersten Version:** Fader (Kanäle und Busse), M, S, Routing, SYNC, die
  Schalter EQ/DYN/FX und die Regler GATE, COMP, LIM und DELAY samt An/Aus.

## Stand Phase 1 (2026-12-05)

- `lm-protocol/src/midi.rs`:
  - Typen wie oben.
  - Wertebereiche der Regler als gemeinsame Konstanten (`GATE_THRESHOLD_RANGE` usw.). gui2
    nutzt sie für GATE, COMP, LIM und DELAY.
  - Der Fader-Verlauf (`pos_to_db`/`db_to_pos`, vorher `gui2/src/utils/db.rs`) liegt jetzt
    hier; gui2 exportiert ihn nur weiter.
  - 7-Bit-Abbildung (`MidiRange::value_of_midi`):
    - Fader: 0 → −72 dB (unterstes Ende des Bildschirm-Faders), 127 → +12 dB, 0 dB bei CC 99.
    - DELAY: 64 → genau 0 ms.
- Profil `midi` (Standard: keine Verknüpfungen, Soft Takeover an) und `Config.midi_enabled`.
  `AppState` hat `midi_enabled` und `midi`.
  - `sanitize` verwirft Verknüpfungen auf fehlende Kanäle oder Busse.
  - `RemoveStrip`/`RemoveBus` nehmen ihre Verknüpfungen mit.
- `lm-engine/src/midi/parse.rs`:
  - MIDI-Bytes mit Running Status. Note-On mit Velocity 0 gilt als Note-Off. SysEx, Clock und
    andere Nachrichten werden übersprungen.
  - UMP Typ 2 (MIDI 1.0) und Typ 4 (MIDI 2.0, auf 7 Bit verkleinert).
- `lm-engine/src/midi/map.rs` (`Mapper`):
  - Regler mit Soft Takeover. Übernahme in der Nähe (±1,5 Stufen) oder beim Überqueren; eine
    Änderung von anderer Stelle löst die Übernahme wieder.
  - Schalter: `Toggle` reagiert auf Note-On bzw. auf CC, der 64 von unten überschreitet.
    `Momentary` ist an, solange gedrückt. `Absolute` folgt dem CC-Wert.
- Tests:
  - 11 in `lm_protocol::midi`: Format, Lernen, Gerät, Aufräumen, Bereiche, Umkehrbarkeit.
  - 15 in `lm_engine::midi`: Parser, UMP, Mapper.
  - In `persist`: Profil-Roundtrip in TOML und der Standard von `midi_enabled`.

## Stand Phase 2 (2026-12-05)

- **`midi/node.rs`:**
  - `MidiInputNode` (`lm.midi`): `pw_filter` ohne `RT_PROCESS`. PipeWire ruft `process` dann
    auf der Hauptschleife auf, also im Engine-Thread. Damit können Ports zur Laufzeit dazukommen
    und wegfallen, und die Ereignisse landen in einer einfachen Warteschlange, die der 30-Hz-Tick
    leert.
  - Ein Eingangsport `in.<n>.midi` je Controller-Port (`port.alias` = Gerätename).
  - Die Sequenz-Pods liest und schreibt sicherer Rust-Code (`parse_sequence`/`build_sequence`).
  - `MidiSourceNode` ist ein Test-Controller mit `media.class` `Midi/Bridge`.
- **`midi/sources.rs`:** Welche Ports verbunden werden: MIDI-Ausgänge von `Midi/Bridge`-Knoten,
  ohne „Midi Through“ und ohne `lm.*`. Gerätename wie in Phase 0.
- **Neues Feld:** `PortInfo.midi` (aus `format.dsp`).
- **Engine:**
  - `midi_sync` (in jedem `send_state` und wenn MIDI-Ports kommen oder gehen) legt `lm.midi`
    nach dem Hauptschalter an oder entfernt es. Es setzt die Routen jedes Mal neu, weil ein
    Profilwechsel alle Routen löscht.
  - `midi_tick` lernt oder wendet an.
  - `apply_midi` führt denselben `EngineCommand` aus wie ein Klick und meldet die Änderung
    einmal pro Regler und Tick als `EngineEvent::MidiControl`.
  - Neue Befehle: `SetMidiEnabled`, `MidiLearn`, `SetMidiSoftTakeover`, `UpdateMidiBinding`,
    `RemoveMidiBinding`, `ClearMidiBindings`.
  - Neue Ereignisse: `MidiLearned`, `MidiControl`, `MidiError` (übersetzt).
  - `AppState.midi_devices` listet die verbundenen Geräte.
  - `lm.midi` wird beim Beenden vor `lm.engine` entfernt.
- **gui2:** übernimmt `MidiControl` in den eigenen Zustand (`apply_midi_control`), damit Fader und
  Knöpfe mitlaufen. Lernmodus, Marken und Einstellungsreiter folgen in Phase 3.
- **Tests:**
  - `mixer_midi_learns_a_fader_and_a_pad`:
    - Gerät erkannt und verbunden.
    - CC 7 gelernt. Fader über Soft Takeover von CC 99 auf 70: der Pegel ändert sich um den
      dB-Wert des Fader-Verlaufs.
    - Pad gelernt, ohne beim Lernen umzuschalten. Der nächste Druck schaltet stumm, der
      übernächste wieder an.
    - Hauptschalter aus und wieder an.
    - Danach kein `lm.*`-Knoten mehr.
  - `mixer_midi_bindings_survive_a_restart_and_replugging`: Gerät ab- und wieder anstecken;
    nach einem Engine-Neustart ist die Verknüpfung noch da.
  - Gelaufen auf PipeWire 1.4.2 (alle 36 Audiotests grün) und in der noble-Umgebung auf 1.0.5
    (MIDI- und Grundtests grün).
  - **[ungeprüft]:** PipeWire 1.6 mit der echten Midi-Bridge und dem Oxygen Pro 49 (Phase 4
    beim Nutzer).

## Stand Phase 3 (2026-12-05)

- **Titelleiste:** Knopf **MIDI** links von ↕, nur bei eingeschaltetem MIDI. Ein Klick schaltet
  den Lernmodus, im Lernmodus leuchtet er wie ein aktiver Schalter. Der Tooltip erklärt den
  Ablauf.
- **`components/midi_learn.rs`:**
  - `wrap` legt im Lernmodus eine Hülle (`LearnFrame`) um ein Bedienelement. Ohne Lernmodus
    gibt sie das Element unverändert zurück.
  - Die Hülle fängt die Maus ab, damit Klicks keine Werte ändern:
    - Linksklick wählt das Element (`MidiLearn`). Der Rahmen blinkt in `accent`, bis die Engine
      `MidiLearned` meldet. Ein zweiter Klick bricht ab.
    - Rechtsklick entfernt die Verknüpfungen des Elements.
    - Esc gibt zuerst ein wartendes Element frei und beendet beim nächsten Druck den
      Lernmodus.
  - **Rahmen:** alle lernbaren Elemente in `control` (halbtransparent), belegte deckend.
  - **Marken:** `control` mit `text_on_color`, also keine neuen Theme-Rollen.
    - Große Elemente (Fader, Drehknopf) tragen die Marke oben rechts.
    - Kleine Elemente (Knöpfe, Reglerbeschriftung, bis 24 px Höhe) füllt die Marke ganz; der
      Text wird bei Bedarf gekürzt (`N 36/10` → `N36/10` → `N36`).
    - Der Tooltip nennt Quelle, Gerät und Art aller Verknüpfungen des Elements.
  - Gezeichnet wird auf einer eigenen Ebene, sonst lägen die Canvas-Bilder darüber.
- **Lernbare Elemente:**
  - Kanal: Fader, A1…/B…, M, S, SYNC, EQ, DYN, FX.
  - GATE und COMP mit zwei Zonen: Drehknopf = Schwelle, Beschriftung = an/aus.
  - Bus: Fader, M, LIM (zwei Zonen), DELAY.
- **⚙-Reiter MIDI (`components/midi_settings.rs`):**
  - Hauptschalter, erkannte Geräte, Soft Takeover.
  - Liste der Verknüpfungen: Quelle, Ziel (Kanal- bzw. Busname · Element), Gerät (Auswahl: jedes
    oder ein bestimmtes, E2), Art (bei Schaltern auswählbar), ×.
  - „Alle entfernen“ fragt nach.
  - MIDI-Fehler stehen auf der Seite und als roter Punkt am Reiter.
- **Texte:** de/fr, 32 neue Einträge. CC, N, MIDI, M, S, SYNC, DELAY bleiben unübersetzt.
- **Tests:**
  - neu `midi_learn` (Marken, Kürzen, Zonen) und `midi_settings` (Befehle, Zielnamen);
  - gui2 105, Übersetzungstest grün.
- **Unter Xvfb geprüft**, im privaten Testdaemon mit einem Test-Controller (C, `Midi/Bridge`,
  Port „Oxygen Pro 49: USB MIDI (capture)“):
  - Fader, M, GATE (Wert und an/aus), A1 und LIM gelernt.
  - Neustart: Verknüpfungen und Marken sind wieder da.
  - Rechtsklick entfernt; Esc beendet.
  - Ohne Lernmodus bewegen CC 7 und Note 36 den Fader (−15,3 dB) und M sichtbar mit.
  - Deutsch und Französisch passen; nur „GATE marche/arrêt“ bricht in der Liste um.
- **Screenshots:** `docs/screenshot-midi-learn.png` (Lernmodus mit Marken),
  `docs/screenshot-midi-settings.png` (Reiter MIDI).

## Stand Phase 4 (2026-12-05)

- **Handbuch:** `Manual/Midi.md` und `Manual/de/Midi.md` mit Sprachumschaltzeile. Inhalt:
  Voraussetzungen (Midi-Bridge, `pw-link -o`), Lernen, lernbare Elemente, Arten, Soft Takeover,
  Seite MIDI, Tipps (mehrere Ports, DAW-Modus, Encoder, keine Rückmeldung).
- Titelleiste (EN/DE): Abschnitt MIDI-Lernmodus, Zeile MIDI in der Tabelle der Einstellungsseiten.
- Handbuch-Übersicht (EN/DE): Kapitel MIDI.
- README EN/DE: Funktion „MIDI control“ mit Screenshot, Verweis aufs Handbuchkapitel.
- CLAUDE.md: Handbuchliste und Stand.
- Beim Schreiben gegen den Code geprüft und abweichend vom Plan festgehalten:
  - CC-Wert 0 ist lernbar, nur Note Off nicht.
  - Fader ganz unten = aus, knapp darüber −72 dB.
  - „Absolut“ wirkt bei Noten wie „Solange gedrückt“.
- **Offen:** Test beim Nutzer mit dem Oxygen Pro 49:
  - Fader, Regler, Pads lernen;
  - Neustart;
  - Ab- und Anstecken;
  - Profilwechsel;
  - welcher Port sendet;
  - ob der Gerätename an einem anderen USB-Anschluss gleich bleibt.
