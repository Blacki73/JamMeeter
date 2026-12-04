# Plan: Mehrkanal-Audio (Surround) und Upmix

Stand: 2026-12-04. Phase 0 bis 4 erledigt (Ergebnisse unten); Phase 5 ist optional. Punkte mit **[ungeprüft]** sind Annahmen,
die in Phase 0 geklärt werden.

## Ziel

- Kanäle (Eingänge) und Busse (Ausgänge) arbeiten nicht mehr fest in Stereo, sondern in einem
  **Kanalformat**: 2.0, 2.1, 4.0, 4.1, 5.1, 7.1, 7.2 (dazu Mono für Mikrofone).
- Der Nutzer wählt das Format pro Kanal und pro Bus selbst. Alternativ gibt es **Auto** = wie
  das Gerät.
- Ausgabe-Busse können **Upmix** aktivieren: Stereo (oder weniger Kanäle) wird auf alle
  Surround-Kanäle verteilt, mit mehreren Methoden und einstellbaren Pegeln.
- Umgekehrt wird Mehrkanal auf weniger Kanäle **heruntergemischt** (Downmix), z. B. ein
  5.1-Spiel auf Stereo-Kopfhörer.
- Bestehende Profile verhalten sich unverändert: Standard bleibt 2.0, Upmix aus.

## Kanalformate (PipeWire/SPA-Positionen)

| Format | Kanäle | Positionen |
|---|---|---|
| 1.0 Mono | 1 | MONO |
| 2.0 Stereo | 2 | FL FR |
| 2.1 | 3 | FL FR LFE |
| 4.0 Quadro | 4 | FL FR RL RR |
| 4.1 | 5 | FL FR LFE RL RR |
| 5.1 | 6 | FL FR FC LFE RL RR |
| 5.1 (Side) | 6 | FL FR FC LFE SL SR |
| 7.1 | 8 | FL FR FC LFE RL RR SL SR |
| 7.2 | 9 | FL FR FC LFE RL RR SL SR LFE2 |

- Die Reihenfolge entspricht PipeWires Standardbelegung, z. B. bei `analog-surround-51`
  **[ungeprüft für jedes Gerät]**.
- 5.1 gibt es mit hinteren (RL/RR) oder seitlichen (SL/SR) Surround-Kanälen. Beim Verbinden
  werden beide Varianten als gleichwertig behandelt, wenn das Gerät nur eine davon hat.
- 7.2: `SPA_AUDIO_CHANNEL_LFE2` existiert in SPA (`spa/param/audio/raw.h`). Ob reale Geräte bzw.
  ALSA-Profile ihn anbieten, ist **[ungeprüft]**. Deshalb gilt 7.2 als niedrige Priorität:
  Format vorhanden, aber nur getestet, wenn ein Gerät es liefert.
- Obergrenze `MAX_CHANNELS = 9`. Die RT-Arrays werden einmal für diese Kapazität angelegt (wie
  `MAX_BUSES`).

## Ergebnisse Phase 0 (2026-12-04)

Container mit PipeWire 1.4.2 + WirePlumber. Das Referenzsystem hat PipeWire 1.6; dort ist das
Verhalten **[ungeprüft]**.

Aufbau:
- Ein Null-Sink „Card S“ mit `[ FL FR FC LFE RL RR ]`.
- Testsignale: Stereo mit L 1 kHz und R 2 kHz; Mono-Inhalt (L = R); Gegenphase (L = −R);
  5.1 mit eigener Frequenz je Kanal.
- Aufnahme über den Monitor mit 6 Kanälen; Auswertung pro Kanal (Goertzel).

Skripte: `session51.sh`, `spike.sh`, `nosm.sh`, `sig.py` im Scratch-Verzeichnis der Sitzung,
nicht im Repository.

| Versuch | Ergebnis |
|---|---|
| E1 Eigenschaften des 5.1-Sinks | `audio.position` am Node; jeder Port trägt `audio.channel` (FL … RR), `playback_*`/`monitor_*`. `EnumFormat` nennt `channels: 6`, `position: [...]`. |
| E2 Stereo-Programm → 5.1-Sink (WirePlumber verbindet) | Nur FL/FR (−6 dB, kein Übersprechen), FC/LFE/RL/RR **stumm**: **kein Upmix durch PipeWire** in der Standardkonfiguration. Mono-Inhalt und Gegenphase ebenso nur vorn. |
| E3 5.1-Programm → 5.1-Sink | Kanalgenau; Übersprechen ≤ −100 dB. |
| E4 direkte Port-Links Stereo → FL/FR des 5.1-Sinks (wie die Engine) | Nur FL/FR, Rest stumm (wie erwartet: keine Wandlung bei Port-Links). |
| E5 Stereo-Programm mit `channelmix.upmix = false` | Wie E2. |
| E6 Testdaemon ohne Session-Manager: 5.1-Sink und 5.1-Quelle mit `audio.format/rate/channels` + `auto-port-config` | 6 `playback_*`/`monitor_*` bzw. `input_*`/`capture_*`. **Ohne `audio.channels`** nur ein Port `playback_1`: dieselbe Falle wie bei Stereo; die Kanalzahl muss fest gesetzt werden. |

Folgerungen:
- **Eigener Upmix ist nötig.** PipeWire mischt weder bei Port-Links noch (standardmäßig) bei
  Programm-Streams hoch.
- Ein Stereo-Programm in einem virtuellen 5.1-Kanal kommt dort als FL/FR an; FC/LFE/R* bleiben
  stumm. Hat der Nutzer PipeWires Upmix systemweit eingeschaltet (`20-upmix.conf`), kommt es
  schon hochgemischt an. LinuxMeeters Bus-Upmix greift nur bei Quellen mit weniger Kanälen,
  doppelt hochgemischt wird also nicht.
  - Folge für den Bus-Upmix: Er wirkt auf Kanäle mit weniger Kanälen als der Bus, nicht auf
    „Stereo-Inhalt in einem 5.1-Kanal“. Wer Stereo-Programme hochmischen will, lässt den Kanal
    auf 2.0.
- Positionen eines Geräts liest man aus den Port-Eigenschaften (`audio.channel`, schon in
  `PortInfo.channel`). `DeviceInfo.channels` kann daraus gezählt werden.
- Virtuelle Mehrkanal-Geräte brauchen ohne Session-Manager `audio.channels = N` und dieselbe
  Position wie `audio.position`.
- Nicht geprüft (keine Hardware im Container): echte Soundkarten in Surround-Profilen,
  HDMI 7.1, LFE2.

## Ergebnisse Phase 1 (2026-12-04)

- **Protokoll** (`lm-protocol`, noch an nichts angeschlossen):
  - `Channel` (SPA-Namen), `ChannelLayout` (1.0 … 7.2, serde-Namen „2.0“, „5.1“, „5.1-side“),
    `MAX_CHANNELS = 9`;
  - `UpmixMethod` (off/copy/simple/psd), `UpmixParams` mit PipeWire-Standardwerten. Fehlende
    Felder fallen auf die Standardwerte zurück.
- **Effekte** (`lm-dsp`):
  - Gate, Kompressor, EQ und Limiter haben `process_multi(&mut [&mut [f32]])` für bis zu 9
    Kanäle, verkoppelt. `process(l, r)` ruft `process_multi([l, r])` auf.
  - Die Stereo-Ausgaben sind **bitgleich** mit vorher: Prüfsumme über Gate → Comp → EQ →
    Limiter mit Parameterwechsel, Debug und Release.
  - Die Engine ist unverändert.
- **`lm_dsp::upmix::Upmixer`** (Stereo → Bus-Format, addiert in die Bus-Kanäle):
  - Methoden wie in der Tabelle oben.
  - Pegel gleiten mit 20 ms; ein Teil mit Pegel 0 kostet nichts.
  - LFE: zwei Butterworth-Stufen (−6 dB bei der Grenzfrequenz, 24 dB/Oktave).
  - PSD-Surround: Tiefpass 7 kHz, Verzögerung bis 50 ms auf das Sample genau.
  - SL/SR bekommen dasselbe wie RL/RR. Ein getrennter Pegel für SL/SR fehlt noch; das kommt
    bei Bedarf in Phase 4.
  - Eine geänderte Verzögerung springt sofort, ohne Überblendung.
  - Ein Mono-Bus bekommt (L + R)/2.
- **`lm_dsp::downmix`**:
  - `matrix(from, to, lfe_to_front)` und `apply`.
  - BS.775: C und Surround mit 0,707 auf die Fronts; LFE wird weggelassen oder mit −10 dB
    eingemischt.
  - Rear ↔ Side wird 1:1 umgesetzt, 7.1 → 5.1 legt die Seiten auf die Rears, LFE2 → LFE.
  - Mono geht auf beide Fronts, ein Mono-Bus bekommt (L + R)/2.
  - Keine Normierung; das übernimmt der Limiter.
- **Last** (Release, `cost`): Ein Stereo-Kanal mit Bus braucht 0,87 % eines Kerns (vorher
  0,84 %). Ein 7.1-Kanal mit einem 7.1-Bus und PSD-Upmix braucht 2,0 %.
- **Tests** (`make test`, alle grün):
  - `upmix`: Off nur vorn; PSD: Mono-Inhalt vorn und in der Mitte, Gegenphase hinten mit
    entgegengesetzter Polarität; LFE bei 50 Hz/150 Hz/1 kHz; Verzögerung 0/12/20 ms auf das
    Sample genau; Kopie/Einfach; Quad/Mono; Methodenwechsel ohne Knacken; Stille und extreme
    Werte.
  - `downmix`: Identität, BS.775, Positionswechsel, Mono, `apply`.
  - Mehrkanal-Effekte: verkoppelte Dynamik, gleiche EQ-Kurve auf jedem Kanal,
    Limiter-Decke auf 9 Kanälen, stille Zusatzkanäle ändern das Stereo-Paar nicht.

## Ergebnisse Phase 4 (2026-12-04)

- **Formatknopf** (`strip_header::format_select`) rechts neben der Geräteauswahl, bei Kanälen
  und Bussen:
  - zeigt „2.0“, „5.1“ … bzw. „A 5.1“ für Auto;
  - Surround-Formate in Amber, ein festes Format, das nicht zum Gerät passt
    (`DeviceInfo.layout`), in Rot mit Hinweis;
  - die Liste bietet Auto nur, wo die Engine es kann (Hardware-Kanal, A-Bus);
  - ohne Pfeil, damit die Geräteauswahl Platz behält (36 px).
- **Meter**: ein dünner Balken pro Kanal (Entscheidung 1). Stereo bleibt unverändert 10 px. Bei
  mehr Kanälen wird das Meter breiter, höchstens 17 px im Kanal (die Knopfspalte braucht den
  Rest) bzw. 26 px im Bus; die Kanalbreite bleibt. `MeterManager` führt die Ballistik für
  bis zu 9 Kanäle (`strip_extra`/`bus_extra`).
- **UPMIX-Knopf** neben M im Bus (Entscheidung 5): Klick schaltet zwischen „Aus“ und der zuletzt
  benutzten Methode (anfangs Einfach; nur für die Sitzung gemerkt), Rechtsklick öffnet das
  Fenster.
- **Upmix-Fenster** (`components/upmixpanel.rs`, Overlay wie DYN):
  - Format des Busses, Methode (Aus/Kopie/Einfach/PSD), Regler CENTER, C-BAND, SURR, DELAY,
    LFE, LFE-HZ (von der Methode nicht benutzte Regler grau), RESET;
  - Haken „LFE beim Heruntermischen einmischen (−10 dB)“;
  - Lautsprecherbild mit dem Live-Pegel jedes Kanals (aus dem Bus-Meter);
  - Hinweis, wenn der Bus 2.0 ist.
  - `SetBusUpmix` schickt die Engine ohne State-Echo zurück (wie Gain), Regler kämpfen also
    nicht mit dem Echo.
- **Handbuch**: „Kanalformat und Surround“ und „Upmix-Fenster“ in `Manual/Kanalbedienung.md`,
  Mehrkanal-Balken in `Manual/Pegelanzeige.md`.
- **Screenshots** (Xvfb, private PipeWire+WirePlumber-Sitzung mit einer 5.1-Null-Senke):
  `docs/screenshot-surround.png` (Busse, A2 Auto 5.1 mit UPMIX und sechs Balken) und
  `docs/screenshot-upmix.png` (Fenster, PSD).
- **Geprüft** unter Xvfb: Formatliste, Auto am 5.1-Gerät → „A 5.1“, roter Hinweis bei 2.0 an
  5.1, UPMIX an/aus, Fenster mit leuchtenden Lautsprechern (LFE dunkel bei einem 1/2-kHz-Ton,
  wie erwartet), Methodenwechsel.
- **Tests**: Meterbreite und Balkenlage für 1–9 Kanäle, Wertebereiche der Upmix-Regler,
  Lautsprecherplätze ohne Überlappung.
- **Nicht** gemacht: eigene Zuordnung AUX ↔ Lautsprecher, Hinweis „Soundkarte nur in Stereo“
  mit Profilumschaltung (Phase 5).

## Ergebnisse Phase 3 (2026-12-04)

- **Virtuelle Geräte im gewählten Format**:
  - `virtual_device(.., layout)` setzt `audio.position` und eine feste `audio.channels`.
  - Ein 5.1-Kanal erscheint im System als 6-Kanal-Sink mit 6 Monitor-Ports, ein B-Bus
    entsprechend als Quelle.
  - Formatwechsel (Entscheidung 4: sofort): Das Gerät wird unter demselben Namen neu angelegt.
    Streams, die hineinspielten, werden vorgemerkt (`app_pending`) und zurückgelegt, sobald
    das Gerät da ist.
  - Geprüft mit WirePlumber in einer privaten Sitzung: `pw-play` hängt danach wieder an „LM
    System“, das jetzt 6 Ports hat.
  - Ein B-Mikrofon verliert beim Formatwechsel kurz seine aufnehmenden Programme; der
    Session-Manager verschiebt sie.
  - Beim Profilwechsel wird ein Gerät nur noch wiederverwendet, wenn Name **und** Format
    gleich sind.
- **Auto** (nur Hardware-Kanäle und A-Busse):
  - `SetStripLayout`/`SetBusLayout` mit `layout: None` setzen `layout_auto`. Für virtuelle
    Kanäle und B-Busse wird das abgelehnt (Warnung im Log).
  - Erkennung über die `audio.channel` der Geräte-Ports (`ChannelLayout::from_channels`):
    gleiche Positionen in beliebiger Reihenfolge; AUX-Geräte nach Kanalzahl (1, 2, 3, 4, 5, 6,
    8 oder 9 Kanäle).
  - Ein erkanntes Format gilt erst nach 15 stabilen Takten (0,5 s), weil Ports einzeln
    ankommen.
  - Wechselt das Ziel eines Auto-A-Busses auf ein Stereo-Gerät, wird der Bus von selbst 2.0;
    5.1-Kanäle werden dann heruntergemischt.
  - `DeviceInfo.layout` zeigt das erkannte Format (für die Formatwahl in Phase 4).
- **Pro Audio (AUX)**:
  - Benannte Positionen gegen `AUX<n>` werden auch bei unterschiedlicher Anzahl verbunden:
    die k-te Position in Layout-Reihenfolge geht an `AUX<k>`. Ein Port, der noch nicht da
    ist, verschiebt die anderen nicht.
  - `channel_order` folgt jetzt der PipeWire-Reihenfolge (… RL RR SL SR LFE2) statt der
    SPA-Aufzählung.
  - Welcher AUX-Kanal einer echten Karte welcher Lautsprecher ist, ist **[ungeprüft]**.
    Abhilfe ist ein festes Format; eine eigene Zuordnung käme in Phase 5.
- **Plugin-Latenz der Nebenkanäle** (offen aus Phase 2): Die Kanäle außer FL/FR eines
  Surround-Kanals werden um die Latenz der eigenen Plugins verzögert
  (`StripControls.side_delay`), zusätzlich zur SYNC-Verzögerung und mit derselben
  Überblendung.
- **Testdaemon**: Zweiter Null-Sink `test_output.surround51` (5.1, mit Monitor). Er heißt
  nicht `alsa_*`, damit die Engine ihn nie selbst wählt.
- **Tests**:
  - Unit:
    - `from_channels` (auch AUX, UNK, Lücken);
    - AUX-Zuordnung (`positions_meet_aux_by_number_whatever_the_counts`);
    - Nebenkanal-Verzögerung (`side_channels_wait_for_the_plugin_latency`).
  - Audio:
    - `mixer_surround_bus_reaches_every_channel_of_a_51_device`: Ein A-Bus in 5.1 mit
      Simple-Upmix erreicht das 5.1-Gerät über 6 Links; ein 5.1-Hardware-Kanal am Monitor
      misst FL −6, FC −9, LFE still und RL/RR −9 dB. Mit Auto bleibt der Bus 5.1; nach dem
      Wechsel auf den Stereo-Sink wird er 2.0. `DeviceInfo.layout` stimmt.
    - `mixer_51_strip_into_stereo_bus_is_downmixed`: Die Kette Stereo → A2 5.1 (Kopie) →
      5.1-Sink → 5.1-Kanal → A1 Stereo ergibt −2,50 dBFS (BS.775). Ein virtueller
      5.1-System-Kanal hat 6 Geräteports und wird nicht hochgemischt (A1 −6,02). Auto wird für
      virtuelle Kanäle abgelehnt.
- **REPL** (`make graph`): neue Befehle `layout <kanal|bus> <format|auto>` und
  `upmix <bus> <methode>`.

## Ergebnisse Phase 2 (2026-12-04)

- **Protokoll und Profil**:
  - Neue Felder `StripState.layout`, `BusState.layout` und `BusState.upmix`. Sie haben
    Standardwerte, alte Profile laden deshalb als 2.0 mit Upmix aus; ein Test sichert das ab.
  - Neue Befehle `SetStripLayout`, `SetBusLayout` und `SetBusUpmix`. `SetBusUpmix` wirkt ohne
    Neuaufbau und sendet wie die Gain-Befehle kein `State`.
  - `MeterFrame` hat zusätzlich `strip_extra` und `bus_extra` mit `[peak, rms]` für jeden
    Kanal ab dem dritten. Die ersten zwei Kanäle bleiben in `strips`/`buses`; ein Mono-Kanal
    erscheint dort auf beiden Seiten.
  - `DeviceInfo.channels` zählt jetzt die Ports des Geräts: Playback-Ports bei Sinks,
    Capture-Ports bei Quellen. Solange noch keine Ports da sind, gilt 2.
- **Mischkern** (`mixer/dsp.rs`):
  - Kanäle und Busse haben eigene Kanalzahlen. Puffer und SYNC-Ringe werden nur für die
    tatsächlichen Kanäle angelegt.
  - Die Effekte arbeiten verkoppelt über alle Kanäle (`process_multi`).
  - Mono- und Stereo-Kanäle auf einem Surround-Bus landen in der Stereo-Vorsumme des Busses;
    der Upmixer verteilt sie einmal pro Zyklus. Alle anderen Kombinationen laufen über eine
    Downmix-/Remap-Matrix. Ändert sich `downmix_lfe`, rechnet die RT-Seite sie neu.
  - Stereo → Stereo bleibt sampelgleich, die bisherigen Matrix-Tests laufen unverändert.
  - Eigene Plugins bearbeiten nur FL/FR (Entscheidung 2). Bei einem Mono-Kanal bekommt das
    Plugin den Kanal doppelt.
  - Die übrigen Kanäle waren hier noch nicht um die Plugin-Latenz verzögert; erledigt in
    Phase 3.
- **Node** (`mixer/node.rs`): Für jede Position des Formats gibt es einen Port, z. B.
  `strip.1.FC` oder `bus.a1.LFE`. Ein Formatwechsel baut die Node neu auf, die virtuellen
  Geräte bleiben.
- **Fehler aus Phase 1 behoben**: Die Pegel des Upmixers blieben beim Gleiten kurz vor dem Ziel
  stehen (0,99997 statt 1,0), weil der letzte Schritt kleiner war als die Auflösung von f32.
  Jetzt landen sie genau auf dem Ziel; ein Test prüft das bei 44,1, 48 und 192 kHz.
  - Vermutlich betrifft dasselbe Muster auch die Gate-Hüllkurve bei sehr langem Release und
    hoher Rate (Restabstand < 0,2 dB, unhörbar). **[unbestätigt, nicht geändert]**
- **Tests**:
  - Engine-Unit-Tests: 107 bisherige plus 7 neue.
    - 2.0 → 5.1 für jede Upmix-Methode;
    - zwei Stereo-Kanäle in einer gemeinsamen Vorsumme;
    - Mono → 5.1;
    - 5.1 → 2.0 nach BS.775, mit und ohne LFE (zur Laufzeit umgeschaltet);
    - 5.1 → 5.1 als 1:1;
    - Pegel aller 8 Kanäle eines 7.1-Busses;
    - Kanalzahl der Geräte.
  - Dazu: Meter-Test für N Kanäle, Profil-Rundreise und Codec der Upmix-Parameter.
  - Neuer Audiotest `mixer_layouts_reshape_ports_and_upmix_per_bus`:
    - A1 → 5.1 erzeugt 6 Ports;
    - Kopie: hinten −3 dB, kein Center;
    - Einfach: Center −9 dBFS;
    - System-Kanal 5.1: 6 Eingangsports, vorne −6,02 dB, der Rest still;
    - zurück auf 2.0 gibt 2 Ports.
- Die Punkte für Phase 3 sind dort erledigt: virtuelle Geräte im Format, Zurücklegen der
  Streams, AUX-Zuordnung, Auto und die Plugin-Latenz der Nebenkanäle.
- **Noch nicht** (Phase 4): gui2 zeigt die zusätzlichen Kanäle nicht an und hat keine
  Formatwahl.

## Ist-Zustand: wo Stereo fest eingebaut ist

| Stelle | Datei |
|---|---|
| Engine-Ports `strip.N.FL/FR`, `bus.X.FL/FR` | `crates/lm-engine/src/mixer/node.rs` (`MixerNode::new`) |
| Virtuelle Geräte `audio.position = [ FL FR ]`, `audio.channels = 2` | `mixer/node.rs` (`virtual_device`) |
| Mixkern: `[Vec<f32>; 2]`, `StripIn`/`BusOut` = 2 Kanäle, Ringpuffer pro Kanal | `mixer/dsp.rs` |
| Effekte `process(l, r)` (Gate, Comp, EQ, Limiter) | `crates/lm-dsp/src/*.rs` |
| Meter: 2 Kanäle; `MeterFrame` = `[peakL, peakR, rmsL, rmsR]` | `meter.rs`, `lm-protocol` |
| Analyse (Spektrum/Dynamik): Mono aus L+R | `mixer/dsp.rs` (`Analyzer`) |
| Eigene Plugins: Stereo 2→2 oder Dual-Mono | `lm-host`, `mixer/inserts.rs` |
| `DeviceInfo.channels` fest 2 | `engine.rs` (Geräteliste) |
| Port-Zuordnung kanalgenau, Fallback über `channel_order` (11 Positionen, AUX) | `links.rs` |
| GUI: Meter-Widget mit 2 Balken, Pegelanzeigen | `gui2/components/meter.rs` |

Gut vorbereitet sind:
- `match_ports` (FC→FC, LFE→LFE funktioniert schon);
- die Lautstärke von Programm-Streams (`channel_volumes_n`, n Kanäle);
- der Neuaufbau des Nodes bei Port-Änderungen (wie bei Kanälen und Bussen).

## Grundentscheidungen (Vorschlag)

1. **Up- und Downmix rechnet LinuxMeeter selbst** (in `lm-dsp`), nicht PipeWires
   `channelmix`.
   - Grund: Die Engine verbindet Mono-Ports direkt (DSP-Modus). PipeWire mischt dabei nicht
     hoch; standardmäßig auch nicht bei Programm-Streams (Phase 0, E2/E4).
   - Eigener Code bietet außerdem: eine Methode pro Bus, Pegel einstellbar, Messung in Tests,
     dieselbe Kurve in Anzeige und Klang (wie bei den eingebauten Effekten).
   - Methoden und Standardwerte orientieren sich an PipeWire (`simple`, `psd`, `lfe-cutoff`
     150 Hz, `fc-cutoff` 12 kHz, `rear-delay` 12 ms), damit das Verhalten vertraut ist.
2. **Format pro Kanal und Bus**: `Auto` (Gerät) oder fest gewählt. Standard ist 2.0.
3. **Effekte bleiben verkoppelt**:
   - Gate, Kompressor und Limiter erkennen den Pegel über alle Kanäle gemeinsam, damit das Bild
     nicht wandert.
   - Der EQ wirkt mit derselben Kurve auf jeden Kanal.
   - LFE wird vom EQ nicht ausgenommen (einfach und vorhersagbar).
4. **Upmix ist eine Eigenschaft des Busses**:
   - Ein Kanal mit weniger Kanälen als der Bus wird nach der Upmix-Einstellung des Busses
     verteilt.
   - Ein Kanal mit mehr Kanälen als der Bus wird heruntergemischt.
   - Bei gleichem Format wird 1:1 durchgereicht.

## Signalfluss

```
Kanal (N Kanäle) ─ Gate ─ Comp ─ EQ ─ [Plugins] ─ Fader ─ Meter ─┬─► Bus X (M Kanäle)
                                                                  └─► Bus Y …
Bus: Σ(native Quellen, M Kanäle) + Upmix(Σ Quellen mit weniger Kanälen) ─ Fader ─ Limiter ─ Ports
```

- **Effizient**: Alle linearen Upmix-Methoden (Kopie, Simple, PSD mit Filtern und Verzögerung)
  vertragen das Summieren vorher. Ein Bus sammelt deshalb Stereo-Quellen in einer Stereo-Vorsumme
  und rechnet den Upmix **einmal pro Bus**, nicht einmal pro Quelle.
  - Mehrkanal-Quellen landen direkt in der M-Kanal-Summe.
  - Downmix (Quelle hat mehr Kanäle) ist eine feste Matrix pro Paar (Kanal, Bus).
- **Mono-Quellen** (Mikrofon 1.0) gehen wie heute auf FL+FR (−3 dB pan-law optional, später)
  bzw. in die Stereo-Vorsumme.
- **SYNC-Verzögerungen**: Der Ringpuffer existiert pro Kanal.
  - Speicher: 104 000 Samples × 4 B ≈ 0,4 MB pro Kanal und Strip, bei 8 Kanälen ≈ 3,3 MB pro
    Strip. Vertretbar; die Puffer werden nur für die tatsächliche Kanalzahl angelegt.

## Upmix-Methoden (pro Bus, nur wirksam bei Quellen mit weniger Kanälen)

| Methode | Front L/R | Center (FC) | LFE | Surround (RL/RR, SL/SR) |
|---|---|---|---|---|
| **Aus** | L, R | – | – | – (heute: nur FL/FR) |
| **Kopie** | L, R | – | – | L bzw. R kopiert (Pegel einstellbar) |
| **Einfach** (wie PipeWire `simple`) | L, R | (L+R)/2 · Center-Pegel | Tiefpass(L+R) | L bzw. R · Rear-Pegel |
| **Matrix/PSD** (passive Surround-Dekodierung, wie PipeWire `psd`) | L, R | (L+R), bandbegrenzt (`fc-cutoff`) | Tiefpass(L+R) | (L−R) bzw. −(L−R), Tiefpass ≈ 7 kHz, Verzögerung `rear-delay` |

- **Parameter**: Methode, Center-Pegel, Surround-Pegel, LFE-Pegel, LFE-Grenzfrequenz (150 Hz),
  Center-Bandbreite (12 kHz), Surround-Verzögerung (12 ms).
  - Standardwerte so, dass die Gesamtlautstärke etwa gleich bleibt.
  - Der Limiter fängt den Rest ab.
- **7.1 und 7.2**: SL/SR bekommen dasselbe wie RL/RR (Pegel getrennt einstellbar). LFE2 = LFE.
- **Später (nicht in diesem Plan)**: aktiver bzw. adaptiver Upmix, der die Richtung der
  Signale verfolgt (Pro-Logic-II-ähnlich).

**Downmix** (Quelle hat mehr Kanäle als der Bus), Koeffizienten nach ITU-R BS.775:
- `L' = L + 0,707·C + 0,707·Ls`, entsprechend für R.
- LFE wird standardmäßig weggelassen; als Option mit −10 dB eingemischt.
- 5.1 → 4.0: C auf L/R mit 0,707.
- 7.1 → 5.1: SL/SR in RL/RR.

## Eingänge (Kanäle)

- **Virtueller Kanal**: Das Format bestimmt das virtuelle Ausgabegerät
  (`audio.position = [ FL FR FC LFE RL RR ]`). Programme wie Spiele oder Player sehen dann ein
  5.1-Gerät und geben 5.1 aus.
  - Ein Formatwechsel braucht ein neues Gerät mit neuen Ports. Laufende Streams werden danach
    automatisch wieder auf den Kanal gelegt (vorhandene `app_move`-Logik).
  - Der Ton ist dabei kurz unterbrochen; siehe offene Entscheidung 4.
- **Hardware-Kanal**:
  - `Auto` übernimmt die Kanäle des Eingangsgeräts, z. B. ein 8-Kanal-Interface.
  - Ein festes Format verbindet nur die passenden Ports.
  - Ein Mono-Mikrofon bleibt wie heute (Fan-out auf FL/FR).
  - Pro-Audio-Geräte (AUX0…) ordnen über `channel_order` zu (BUG-019 beachten).
- **Effekte**: `lm-dsp` bekommt N-Kanal-Varianten. Die Stereo-Methoden bleiben als Spezialfall
  erhalten; ihre Tests laufen unverändert.
- **Analyse** (EQ-Spektrum, DYN-Graphen): Summe aller Kanäle ohne LFE.
- **Eigene Plugins** (LV2, Stereo oder Mono) auf Mehrkanal-Kanälen; siehe offene Entscheidung 2:
  - Mono-Plugins laufen als N Instanzen. Das ist eine Verallgemeinerung des heutigen Dual-Mono.
  - Stereo-Plugins wirken auf FL/FR; die übrigen Kanäle laufen trocken durch, um die
    Plugin-Latenz verzögert.

## Ausgänge (Busse)

- **A-Bus**:
  - `Auto` übernimmt die Kanäle des Zielgeräts. Sie werden aus den Ports bzw.
    `audio.position` des Sinks gelesen; `DeviceInfo.channels` bekommt den echten Wert plus
    Positionen.
  - Bei einem festen Format mit mehr Kanälen, als das Gerät hat, wird auf das Gerät
    heruntergemischt und ein Hinweis angezeigt.
- **Gerät nur in Stereo**: Viele Soundkarten liefern 5.1 erst, wenn in den Systemeinstellungen
  das Profil „Analog Surround 5.1“ bzw. „HDMI 7.1“ gewählt ist. LinuxMeeter zeigt dann einen
  Hinweis. Das Profil direkt aus LinuxMeeter umzuschalten ist eine optionale spätere Phase.
- **B-Bus**: Das Format bestimmt das virtuelle Mikrofon. Standard ist 2.0; OBS z. B. kann 5.1
  aufnehmen.
- **Limiter**: verkoppelt über alle Kanäle.
- **Port-Zuordnung**: `channel_order` lernt die fehlenden Positionen (RC, LFE2, TFL …). Die
  5.1-Varianten (RL/RR ↔ SL/SR) werden nur als Ausweichlösung zugeordnet, wenn eine Seite keine
  der beiden hat.
- **SYNC** (Geräte-Latenz) gilt unverändert pro Bus.

## Protokoll und Profil

- `lm-protocol`:
  - `ChannelLayout` (Enum aus der Tabelle oben) mit `positions()` und `channels()`.
  - `LayoutChoice { Auto, Fixed(ChannelLayout) }`.
  - `UpmixParams { method, center_db, surround_db, lfe_db, lfe_cutoff_hz, fc_cutoff_hz,
    rear_delay_ms, downmix_lfe }`.
- `StripState`:
  - `layout: LayoutChoice` (`serde(default)` = 2.0);
  - Laufzeitwert `channels: Vec<String>` = tatsächlich aktive Positionen.
- `BusState`:
  - `layout`, `upmix: UpmixParams` (`serde(default)` = aus);
  - Laufzeitwert `channels`.
- `DeviceInfo`: `channels` echt, dazu `positions`.
- `MeterFrame`:
  - Bisher pro Strip und Bus `[f32; 4]`, neu `Vec<[f32; 2]>` (peak/rms pro Kanal).
  - Das ist eine **Formatänderung**. Nur GUI und Tests lesen das Format, Profile sind nicht
    betroffen.
- Neue Befehle: `SetStripLayout`, `SetBusLayout`, `SetBusUpmix`. Das Ändern des Upmix
  baut nichts neu auf: Parameter-Bank wie beim Limiter, gleitend.
- `persist::sanitize`: Formate, die das Gerät nicht hat, bleiben gespeichert. Gewählt ist
  gewählt; zur Laufzeit wird gemischt.

## Oberfläche (gui2)

- **Formatwahl**: kleiner Knopf im Kopf neben der Geräteauswahl, z. B. „2.0“ / „5.1“ / „A 5.1“
  für Auto. Klick öffnet die Liste: Auto (5.1), 2.0, 2.1 … Bei einem Unterschied zum Gerät
  erscheint ein Warnsymbol mit Tooltip.
- **Upmix-Fenster** (Overlay wie DYN): Rechtsklick auf einen neuen Knopf **UPMIX** im Bus (neben
  LIM) oder Klick zum An/Aus.
  - Inhalt: Methode, Regler für die Pegel, Grenzfrequenzen und die Verzögerung.
  - Dazu ein **Lautsprecherbild**, das jeden Kanal mit Live-Pegel zeigt.
- **Meter**: siehe offene Entscheidung 1.
- Das Handbuch bekommt einen Abschnitt „Surround“.

## Phasen

0. **Klärung (Spike), ohne Produktcode**:
   - Wirkt PipeWires `channelmix` bei unseren Port-Links (erwartet: nein)?
   - Wie meldet ein Sink im Profil 5.1/7.1 seine Positionen (Port-`audio.channel`,
     `audio.position`)?
   - Ein 6-Kanal-Null-Sink im Testdaemon (`with-test-daemon.sh`) samt
     `adapter.auto-port-config`.
   - Ein 5.1-Testsignal mit `pw-play` (Kanal-Identifikation) auf einem virtuellen 5.1-Kanal.
   - Ergebnis ins Protokoll.
1. **`lm-dsp` (reines Rust, `make test`)**:
   - N-Kanal-Gate, -Comp, -EQ und -Limiter (verkoppelt);
   - Modul `upmix` (Kopie, Einfach, PSD) und Modul `downmix`, RT-sicher, gleitende
     Parameter.
   - Tests:
     - Mono-Inhalt (L = R) landet bei PSD vorn und in der Mitte, nicht hinten.
     - Gegenphasiger Inhalt (L = −R) landet hinten.
     - LFE enthält nur Anteile unter der Grenzfrequenz (Messung bei 50 Hz und 1 kHz).
     - Die hintere Verzögerung ist auf das Sample genau.
     - Die Downmix-Koeffizienten stimmen mit BS.775 überein.
     - Keine NaN/Inf, Stille bleibt Stille.
     - Die Stereo-Ergebnisse sind identisch mit heute.
2. **Engine-Kern**:
   - `MixCore` mit Kanalzahl pro Strip und Bus;
   - Stereo-Vorsumme plus Upmix pro Bus, Downmix-Matrizen;
   - Meter für N Kanäle, `MeterFrame` neu;
   - Protokoll, Profil, `types` und Befehle;
   - die echte Kanalzahl der Geräte in `DeviceInfo`.
   - Tests: Alle heutigen Matrix- und Audiotests laufen unverändert, weil der Standard 2.0
     bleibt. Neu: Matrix-Unit-Tests 2.0→5.1 (je Methode), 5.1→2.0, 5.1→5.1.
3. **Geräte und Verbindungen**:
   - Virtuelle Geräte mit Format, Formatwechsel samt Zurücklegen der Streams;
   - A-Bus `Auto` nach den Gerätekanälen, Downmix bei weniger Kanälen;
   - Ports und `channel_order` erweitert.
   - Audiotests mit einem 6-Kanal-Null-Sink:
     - Stereo-Ton auf einem A-Bus 5.1 mit PSD: FL/FR −6 dB, FC/LFE/RL/RR je nach Methode.
     - Pegel pro Port über einen Mess-Stream je Kanal.
     - Ein 5.1-Ton auf einem virtuellen 5.1-Kanal kommt kanalgenau an.
     - 5.1 → Stereo-Bus: Downmix-Pegel.
4. **Oberfläche**: Formatknopf, Meter, Upmix-Fenster, Hinweise, Handbuch, Screenshots unter
   Xvfb.
5. **Optional, später**:
   - Profil der Soundkarte aus LinuxMeeter umschalten;
   - Stereo-Plugins paarweise auf den Surround-Kanälen;
   - adaptiver Upmix;
   - 7.2 auf echter Hardware prüfen;
   - Bassmanagement (Tiefen der Hauptkanäle ins LFE).

Pro Phase gibt es einen Protokolleintrag (AGENT.md); committet wird nur auf Anweisung.

## Risiken

- **CPU**: 15 EQ-Bänder × 8 Kanäle × mehrere Strips.
  - Maßnahme: EQ-Bänder nur rechnen, wenn ihre Verstärkung ≠ 0 dB ist (prüfen, ob das schon so
    ist).
  - Messung mit `LM_DIAG` (Last pro Zyklus).
- **Lautstärke**: Upmix kann lauter wirken. Der Limiter schützt; die Standardpegel werden
  konservativ gewählt.
- **Pro-Audio-Profile** (AUX-Kanäle ohne Positionen): Die Zuordnung erfolgt nur über die
  Reihenfolge, das Risiko vertauschter Kanäle kennt man aus BUG-019. Der Nutzer kann ein festes
  Format wählen.
- **Formatwechsel virtueller Geräte**: Programme reagieren unterschiedlich auf ein neues Gerät.
  Eine Prüfung mit Firefox, mpv und einem Spiel ist manuell nötig.
- **WirePlumber** merkt sich Gerätezustände. `state.restore-props = false` ist bereits gesetzt.
  Ob WirePlumber die Kanalbelegung virtueller Geräte überschreibt, ist **[ungeprüft]**.

## Entscheidungen (Nutzer, 2026-12-04)

1. **Meter**: ein dünner Balken pro Kanal im vorhandenen Platz (Kanalbreite bleibt).
2. **Eigene Plugins auf Mehrkanal-Kanälen**: nur FL/FR; die übrigen Kanäle laufen trocken mit
   derselben Latenz durch.
3. **Standardformat** neuer Hardware-Kanäle und A-Busse: 2.0 (Surround nur auf Wunsch).
4. **Formatwechsel eines virtuellen Kanals**: sofort; Gerät neu anlegen, Streams zurücklegen
   (kurzer Aussetzer).
5. **Upmix-Bedienung**: eigener Knopf **UPMIX** im Bus (Klick = an/aus, Rechtsklick = Fenster
   mit Methode, Pegeln, LFE-Grenze, Verzögerung), wie EQ/DYN.
