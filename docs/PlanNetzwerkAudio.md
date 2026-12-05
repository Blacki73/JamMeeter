# Plan: Netzwerk-Audio (VBAN) als zuschaltbares Modul

Stand: 2026-12-04. Phase 0 bis 4 erledigt (Ergebnisse unten), Entscheidungen E1–E4 getroffen (am
Ende). Punkte mit **[ungeprüft]** sind weiterhin offen.

## Ziel

- JAMMeeter kann Ton über das Netzwerk **senden** und **empfangen**, kompatibel zu VBAN
  (dem Protokoll von Voicemeeter).
- Die Funktion ist **aus**, bis der Nutzer sie einschaltet. Solange sie aus ist, wird nichts
  geladen, kein Port geöffnet und kein Knoten angelegt. Das Verhalten ist dann exakt wie heute.
- Kein eigener Netzwerkcode: PipeWire bringt VBAN mit, JAMMeeter lädt und verbindet nur.

Nicht Ziel (vorerst):
- VBAN-Text, VBAN-Fernsteuerung von Voicemeeter, MIDI über VBAN;
- Verschlüsselung (VBAN hat keine);
- Übertragung über das Internet.

## Bausteine in PipeWire

Beide Module liegen in `libpipewire-0.3-modules`, einer Abhängigkeit von `pipewire` (geprüft
im Container mit libpipewire 1.4.2). Ein neues Systempaket ist also nicht nötig.

| Modul | Wichtige Argumente (aus der eingebauten Hilfe des Moduls) |
|---|---|
| `libpipewire-module-vban-send` | `destination.ip` (Standard 127.0.0.1), `destination.port` (6980), `sess.name` (VBAN-Streamname), `audio.format` (Standard S16LE), `audio.rate`, `audio.channels`, `audio.position`, `net.mtu`, `net.ttl`, `net.dscp`, `local.ifname`, `stream.props` |
| `libpipewire-module-vban-recv` | `source.ip` (Standard 127.0.0.1!), `source.port` (6980), `sess.latency.msec` (Zielpuffer, Standard 100), `local.ifname`, `stream.props`, `stream.rules` (Standard: für jeden eintreffenden `sess.name` einen Stream anlegen, `create-stream`) |

Folgerungen:
- **Senden:** `vban-send` erzeugt einen Knoten mit Eingangsports. Die Engine verbindet die
  Ports eines Busses damit, genau wie heute einen A-Bus mit seiner Soundkarte (`LinkManager`,
  `match_ports`).
- **Empfangen:** `vban-recv` legt **pro eintreffendem Stream** einen Knoten an, also dynamisch.
  Diese Knoten sind die „Geräte“, die ein Eingangskanal aufnimmt. Wie sie heißen und sich
  verhalten, steht in den Ergebnissen von Phase 0 (Punkte 3 und 4).
  - `source.ip` muss auf `0.0.0.0` stehen, um von anderen Rechnern zu empfangen. Der Absender
    steht dann als `vban.ip` am Knoten.
- **Takt:** `vban-recv` regelt die Puffer-Füllung über adaptives Resampling (Phase 0, Punkt 2).
  Ob das auch die echte Drift zweier Rechner über Stunden auffängt, ist **[ungeprüft]**.
- **Formate:** VBAN überträgt u. a. 16 und 24 Bit Ganzzahl sowie 32 Bit Float. Voicemeeter sendet
  nach Werkseinstellung 24 Bit **[ungeprüft]**. Der Empfang erkennt das Format am Paketkopf.
- **Laden im eigenen Kontext:** Die Engine hat ihren eigenen `pw_context`. Ein dort geladenes
  Modul gehört dem Prozess und verschwindet mit ihm. Die Regel „null `lm.*`-Knoten nach dem
  Beenden“ bleibt damit erfüllt.
  - pipewire-rs 0.10 hat dafür keine sichere Hülle. Das alte `filterchain.rs` (git, vor
    `71216a2`) hatte einen kleinen FFI-Shim um `pw_context_load_module` /
    `pw_impl_module_destroy`, der sich wiederverwenden lässt.

## Phasen

### Phase 0 – Versuch (kein Produktcode)

Ziel: die [ungeprüft]-Punkte oben beantworten, bevor Protokoll und GUI entworfen werden.

Aufbau: `scripts/with-test-daemon.sh` bzw. eine private Sitzung, `pw-cli load-module` bzw. eine
kleine Konfigurationsdatei. Senden an 127.0.0.1, Empfang im selben Daemon (ggf. `net.loop=1`)
und zusätzlich zwischen **zwei** privaten Daemons.

Zu messen bzw. festzuhalten:
1. Kommt ein Sinus mit 0,5 Amplitude als −6,02 dBFS an (Formate S16, S24, F32)?
2. Welche Latenz entsteht (Impuls, `sess.latency.msec` 20/50/100)?
3. Welcher Knoten entsteht beim Empfang: Name, `media.class`, Ports? Lässt sich der Name per
   `stream.rules` festlegen?
4. Mehrere Streams auf einem Port, unterschieden nach `sess.name`?
5. Laden und Entladen per `pw_context_load_module` in einem eigenen Kontext: Bleibt etwas
   übrig?
6. Takt-Drift: zwei Daemons mit unterschiedlichem `default.clock.rate`-Feintuning sind schwer
   nachzubauen. Mindestens wird geprüft, ob die Puffer-Füllung über 10 min stabil bleibt.
7. Mehrkanal: Kommen 6 Kanäle (5.1) korrekt an? Das ist wichtig für Busse im Surround-Format.

Ergebnis: ein Abschnitt „Ergebnisse Phase 0“ in diesem Plan; danach Phasen 1–4 anpassen.

#### Ergebnisse Phase 0 (2026-12-04)

Aufbau:
- Private Sitzung mit PipeWire und WirePlumber (libpipewire 1.4.2 im Container).
- Sender und Empfänger laufen je als eigener Client-Prozess (`pipewire -c <conf>` mit
  `context.modules`). Das ist derselbe Weg wie später `pw_context_load_module` in der Engine.
- Zusätzlich zwei getrennte Daemons (A sendet, B empfängt) über UDP auf localhost.
- Gemessen mit `pw-play`/`pw-record` und eigener Auswertung (Standardbibliothek: RMS,
  Goertzel, Frequenz über Nulldurchgänge, Sprünge, Klick-Latenz).

1. **Pegel:** 1-kHz-Sinus mit 0,5 Amplitude → RMS −9,0 dBFS (erwartet −9,03) bei S16LE, S24LE
   und F32LE. Mit 0,25 Amplitude → −15,1 (erwartet −15,05). Keine Sprünge, keine Aussetzer.
2. **Latenz und Takt:**
   - Die Latenz entspricht `sess.latency.msec`:

     | Einstellung | gemessen |
     |---|---|
     | 100 | 100,0–100,7 ms |
     | 50 | 50,0–50,7 ms |
     | 20 | 20,0–20,8 ms |
     | 10 | 10,0–12,3 ms |

   - Dauerlauf 3 min bei 50: 180 von 180 Klicks, 49,5–50,8 ms, also stabil.
   - Der Empfänger resampelt adaptiv. In den ersten ~3 s weicht die Tonhöhe um bis zu −0,28 %
     ab (≈ 5 Cent), danach 1000 ± 0,3 Hz (±0,03 %, unhörbar).
   - Sender und Empfänger liefen dabei am selben Takt. Echte Drift zweier Rechner ist
     **[ungeprüft]**, der Mechanismus dafür ist aber vorhanden.
3. **Knoten beim Senden:**
   - `node.name`, `media.class = Audio/Sink` und `node.autoconnect = false` aus `stream.props`
     werden übernommen. WirePlumber hat den Knoten nicht von sich aus verbunden.
   - Ports: `send_FL/FR` (Eingang) plus `monitor_FL/FR`.
   - Eigenschaften `node.network = true` und `media.name = "VBAN Session <name>"`.
4. **Knoten beim Empfang:**
   - **Ohne Regel:**
     - Der Knoten ist `vban_session.<sess>.<ip>.<Absenderport>`, `Stream/Output/Audio` mit
       `node.autoconnect = true`.
     - WirePlumber verbindet ihn sofort mit dem Standardausgang.
     - Der Absenderport ist zufällig, der Name also **nicht stabil**.
   - **Mit `stream.rules` / `create-stream`:**
     - `node.name`, `node.description`, `media.class = Audio/Source` und
       `node.autoconnect = false` werden übernommen.
     - Am Knoten stehen `sess.name`, `vban.ip` (Absender) und `vban.port` (Absenderport).
     - `media.name` ist „VBAN <sess> from <ip>“.
   - **Es gelten alle passenden Regeln, nicht nur die erste.** Ein Stream, der eine benannte
     Regel und eine Auffangregel `~.*` trifft, bekommt **zwei** Knoten, und einer davon bleibt
     still.
   - Die Negation in `matches` funktioniert: `sess.name = "!StreamA"` und
     `"!~^StreamA$"`.
   - Mehrere Streams auf einem Port werden sauber nach `sess.name` getrennt (zwei Sender, zwei
     Knoten, jeder mit seinem Signal).
5. **Laden und Entladen im laufenden Prozess:**
   - `pw-cli load-module` / `unload-module` (lädt in den eigenen Kontext des Clients): Nach dem
     Entladen ist der Knoten weg, der Client läuft weiter. Dreimal Laden und Entladen hinterließ
     keine Reste.
   - Endet der Prozess, verschwinden alle Modulknoten (auch im anderen Daemon).
6. **Port-Konflikt:**
   - Ein zweiter `vban-recv` auf demselben Port lädt **ohne Fehler**.
   - Der neuere bekommt die Pakete, der ältere bleibt stumm.
   - Ein Fehler beim Laden zeigt einen belegten Port also nicht an.
7. **Mehrkanal:**
   - 6 Kanäle (5.1) kommen vollständig an, jeder Kanal mit −9,0 dBFS und seiner eigenen
     Frequenz.
   - VBAN überträgt nur die **Kanalzahl, keine Zuordnung**:
     - Ohne `audio.position` heißen die Ports bei Stereo `receive_FL/FR` (FL/FR).
     - Bei 6 Kanälen heißen sie `receive_1…6` mit Kanal `UNK`.
   - `audio.position` in der Regel setzt die Namen (`receive_FL…RR`). Passt die Zahl aber nicht
     zur gesendeten Kanalzahl (Regel `[FL FR]`, Sender 6 Kanäle), kommt **nur Rauschen** an.
   - Die Regel darf die Zuordnung daher nicht vorgeben. Die Kanalzahl ist erst bekannt, wenn
     der Stream eintrifft.
8. Paket: Die Module liegen in `libpipewire-0.3-modules` (Abhängigkeit von `pipewire`).

Weiterhin **[ungeprüft]**:
- echtes LAN/WLAN (Jitter, Paketverlust);
- Gegenstelle Voicemeeter (Formate, Streamnamen);
- Drift zweier Rechner über Stunden.

**Folgen für Phase 1–2** (dort eingearbeitet):
- **Eine Auffangregel pro Port, keine Regeln pro Stream:**
  - `matches sess.name ~.*` → `create-stream { media.class = Audio/Source,
    node.autoconnect = false, node.description = "VBAN <sess>" }`, ohne `node.name` und ohne
    `audio.position`.
  - So entsteht nie ein doppelter Knoten, Kanalzahlen stimmen immer, und das Übernehmen eines
    Streams in einen Kanal braucht kein Neuladen des Moduls.
- **Identität eines empfangenen Streams** ist `sess.name` + `vban.ip` aus den
  Knoten-Eigenschaften (`hw_key = "vban:<sess>@<ip>"`), nicht der Knotenname.
  - Die Engine löst sie bei jeder Registry-Änderung auf den aktuellen Knoten auf, so wie heute
    ein Gerät, das neu erscheint.
  - Ein Neustart des Senders (neuer Absenderport, neuer Knotenname) ist damit egal.
- **Mehr als zwei Kanäle** werden in Reihenfolge gepaart (`match_ports`-Rückfall bei `UNK`). Das
  Kanalformat des Kanals ergibt sich aus der Kanalzahl (2 → 2.0, 6 → 5.1 usw.).
- **Port-Konflikt selbst erkennen:**
  - Vor dem Laden prüfen, ob schon ein fremder `vban-recv`-Knoten bzw. -Modul im Graphen ist
    (`node.network`, `media.name` „VBAN …“, nicht von uns).
  - Gegebenenfalls einen Hinweis zeigen statt still Pakete zu „stehlen“.
- **Sicherheit:** Jeder Absender im Netz erzeugt einen (nicht verbundenen) Knoten. Er erscheint
  nur in der Geräteauswahl und wird nie automatisch geroutet.

### Phase 1 – Protokoll und Profil

- Neue Typen in `lm-protocol`, alle mit `serde(default)`. Alte Profile laden unverändert, VBAN
  ist dann aus.
  - `NetworkSettings { enabled: bool, sends: Vec<VbanSend>, receives: Vec<VbanRecv> }`
  - `VbanSend { id, bus: BusId, stream_name, ip, port, format, enabled }`
  - `VbanRecv { port, latency_ms, enabled }`, also ein Empfänger pro Port (meist nur 6980).
    Empfangene Streams werden nicht vorab eingetragen. Sie erscheinen als Geräte mit
    `hw_key = "vban:<sess>@<ip>"`, die ein Hardware-Kanal auswählt (E1). Die Zuordnung zum
    Kanal ist das gewöhnliche `hw_key` des Kanals.
- Befehle: `SetNetworkEnabled`, `AddVbanSend`/`UpdateVbanSend`/`RemoveVbanSend`, dasselbe für
  Empfang. Events: `NetworkError` (Modul fehlt, Port belegt, ungültige IP) und der Zustand im
  `AppState`, einschließlich der gerade eintreffenden Streams.
- Speicherung (E4):
  - Der Hauptschalter `enabled` ist global und steht in `config.toml`. Die Engine braucht ihn
    beim Start, unabhängig vom Profil.
  - `sends`/`receives` gehören zum Profil (`profiles/<name>.toml`), wie das Routing.
  - Ist der Hauptschalter aus, bleiben die Einträge eines Profils gespeichert, werden aber nicht
    geladen.
- Tests: Roundtrip camelCase, Migration eines alten Profils.

#### Ergebnisse Phase 1 (2026-12-04)

- **`lm-protocol`:**
  - Typen `VbanFormat` (S16/S24/F32, Standard S16), `VbanSend`, `VbanReceiver` und
    `NetworkConfig`. Standard ist kein Sender und ein Empfänger auf 6980 mit 50 ms Puffer.
  - Prüfungen: `clean_vban_name` (1–16 Zeichen, druckbares ASCII) und `clean_vban_host`
    (IPv4/IPv6, keine Hostnamen, nicht 0.0.0.0).
  - `vban_hw_key` liefert `vban:<sess>@<ip>`.
  - `NetworkConfig::sanitize`, `new_send` (Name `LM-<Bus>`, noch ohne Adresse = nicht
    `is_ready`) und `new_receiver` (nächster freier Port).
  - Im `AppState` kommen `network_enabled` und `network` hinzu.
  - Befehle `SetNetworkEnabled`, `Add/Update/RemoveVbanSend` und `Add/Update/RemoveVbanReceiver`
    (statt der im Plan genannten Empfänger-Felder `stream_name`: Empfänger gibt es pro Port, siehe
    Phase 0), dazu das Event `NetworkError`.
- **Persistenz:**
  - `Config.network_enabled` ist global, Standard aus.
  - `Profile.network` gehört zum Profil und wird bei jedem Laden mit `sanitize` geprüft:
    Sender ohne Bus fallen weg.
- **Engine:**
  - `crates/lm-engine/src/net.rs` mit der reinen Befehlslogik `apply` und `bus_removed`.
  - `cmd_network` meldet Fehler als `NetworkError`.
  - `RemoveBus` entfernt die Sender des Busses.
  - Profilwechsel, neues Profil und Neustart übernehmen die Einstellungen.
  - Geladen wird noch nichts.
- **gui2:** speichert `NetworkError` in `App::network_error`. Die Anzeige folgt in Phase 3.
- **Tests:**
  - lm-protocol: 4 neue Tests;
  - lm-engine `net`: 4 Tests;
  - persist: 2 Tests;
  - Audio-Suite: `mixer_network_settings_follow_the_profile` (Befehle, Fehler, Bus entfernen,
    Profilwechsel, Neustart).
  - `cargo test --workspace` und `make test-audio` (31/31) sind grün.

### Phase 2 – Engine

- `net.rs` (neu): Modul-Shim, `NetworkManager` mit `apply(&NetworkSettings)`.
  - Lädt bzw. entlädt nur das, was sich geändert hat (Diff wie im `LinkManager`).
  - Ist der Hauptschalter aus, ist nichts geladen.
- Senden: Pro `VbanSend` ein `vban-send`-Modul mit
  - `stream.props = { node.name = "lm.vban.send.<id>", state.restore-props = false, node.dont-reconnect = true, … }`;
  - `audio.channels`/`audio.position` aus dem Kanalformat des Busses (Formatwechsel → Modul
    neu laden);
  - Route Bus → `lm.vban.send.<id>` im `LinkManager`;
  - dazu muss WirePlumber den Knoten **nicht** automatisch verbinden (Eigenschaften prüfen,
    wie bei den virtuellen Geräten).
- Empfangen:
  - ein `vban-recv`-Modul pro Port mit `source.ip = 0.0.0.0`, `sess.latency.msec` und genau
    **einer** Auffangregel (siehe Ergebnisse Phase 0);
  - `DeviceInfo` für jeden Knoten mit `sess.name` + `vban.ip` (`hw_key = "vban:<sess>@<ip>"`,
    Label „VBAN: <sess> (<ip>)“, Kanalformat aus der Kanalzahl);
  - Hardware-Kanäle mit so einem `hw_key` werden wie heute verbunden, sobald der Knoten da ist.
- Fehler:
  - `pw_context_load_module` erfolglos (Modul fehlt) → `NetworkError`; der Rest der Engine läuft
    weiter.
  - Port belegt meldet das Modul nicht. Fremde VBAN-Empfänger erkennt die Engine selbst und
    gibt einen Hinweis.
- Profilwechsel: Die Module folgen den Einstellungen des neuen Profils (Diff, kein
  Komplett-Neuaufbau).
- Diagnose (`LM_DIAG`): geladene Module, Argumente, empfangene Streams.

#### Ergebnisse Phase 2 (2026-12-04)

- **`net.rs`:**
  - `LoadedModule` (FFI-Shim, Drop entlädt).
  - `Modules` lädt im Diff nach `key` + Argumenten. Ein fehlgeschlagenes Laden wird nicht
    wiederholt, bis sich die Argumente ändern oder ein Netzwerkbefehl kommt; es kommt einmal
    als `NetworkError`.
  - `wanted_modules` (nichts bei ausgeschaltetem Hauptschalter), `send_args`, `recv_args`,
    `vban_identity`, `is_foreign_vban`.
- **Sender:**
  - `node.name = lm.vban.send.<id>`, `Audio/Sink`, `node.autoconnect = false`.
  - Kanalformat und Positionen kommen vom Bus; auf der Leitung 48 kHz (`WIRE_RATE`).
  - Die Engine verbindet die Busports mit dem Sender. Ein Wechsel des Busgeräts
    (`mixer_relink_bus`) behält diese Verbindung.
- **Empfänger:** eine Auffangregel, wie nach Phase 0 geplant.
  - Der Knoten heißt `vban_session.<sess>.<ip>.<port>`, die Beschreibung „<sess> from <ip>“.
  - Die Registry liefert nur `node.name`, `node.description` und `media.class` als globale
    Eigenschaften; `sess.name`/`vban.ip` sind nur in der Node-Info. Gelesen wird deshalb die
    Beschreibung.
  - `NodeInfo::vban_key` liefert `vban:<sess>@<ip>`, `GraphModel::node_by_name` löst den
    Schlüssel auf. So funktionieren Verbinden, Online-Status, Auto-Format und `SetStripDevice` ohne
    Sonderfälle.
- **Geräteliste:**
  - Ein empfangener Stream erscheint als „VBAN: <sess> von <ip>“ mit `node_name` = Schlüssel.
  - Ports mit `UNK` (ab 3 Kanälen) zählen wie AUX-Ports nach der Anzahl (`node_layout`); das
    allgemeine `from_channels` bleibt unverändert.
- **Fremder Empfänger:** `NetworkStatus.foreign_receiver` und ein einmaliger Hinweis.
- **Laufzeitstatus:** `AppState.network_status` (`active_sends`, `active_receivers`,
  `foreign_receiver`).
- **Beenden:** Die Module werden vor dem Graphen entladen.
- **Tests:**
  - net: 3 neue Unit-Tests (Argumente, gewünschte Module, Identität).
  - Audio: `mixer_vban_round_trip_over_localhost` auf Port 6997.
    - Aus → keine Knoten.
    - An → Ton von A1 über VBAN in einen Hardware-Kanal auf A2 mit −6,02 dBFS (±0,5).
    - Aus → Knoten weg, Kanal offline.
    - Beenden bei laufendem Netzwerk → keine Reste.
  - `make test-audio` 32/32.
- **Manuell mit WirePlumber** (private Sitzung, gui2):
  - Der Sender hängt nur an `bus.a1`.
  - Den empfangenen Stream verbindet WirePlumber nicht.
  - Die Standardgeräte bleiben unverändert.
  - Nach dem Beenden gibt es null VBAN-Knoten.
- **Offen/bekannt:**
  - Ein Stream mit mehr Kanälen als der Kanal (z. B. 5.1 in einen 2.0-Kanal) wird nicht
    verbunden: unterschiedliche Anzahl, `UNK`. Abhilfe ist Format „Auto“ am Kanal. In Phase 3
    könnte die GUI beim Wählen eines VBAN-Geräts Auto vorschlagen bzw. setzen.
  - Der Sender ist ein `Audio/Sink` und erscheint daher in Desktop-Lautstärkereglern als
    Ausgabegerät.
  - Echtes LAN und Voicemeeter sind weiter ungeprüft.

### Phase 3 – Oberfläche (gui2)

- Abschnitt **Netzwerk (VBAN)** im Einstellungsfenster (⚙):
  - Hauptschalter;
  - Liste „Senden“: Bus, Ziel-IP, Port, Streamname, Format, An/Aus, ×;
  - Liste „Empfangen“: Port, Puffer (ms), gefundene Streams mit Absender, Pegel und
    „als Kanal verwenden“;
  - Hinweiszeile: unverschlüsselt, nur im eigenen Netz, Firewall UDP 6980.
- Eingangsseite (E1): Empfangene Streams stehen in der Geräteauswahl der Hardware-Kanäle
  (z. B. „VBAN: Stream1 (192.168.1.5)“). Gate, EQ und Routing bleiben wie gewohnt; es gibt
  keinen neuen Kanaltyp. Ein ausgewählter Stream, der gerade nicht eintrifft, erscheint wie
  heute ein abgestecktes Gerät (grau, Hinweis).
- Ausgangsseite: Im Bus ein kleines Netzwerkzeichen, wenn der Bus zusätzlich sendet (Tooltip:
  Ziel und Streamname).
- Handbuch: neues Kapitel `Manual/de/Netzwerk.md` mit Einrichtung, Voicemeeter-Gegenstelle und
  Firewall.

#### Ergebnisse Phase 3 (2026-12-04)

- **Einstellungsdialog (⚙):** `components/network_settings.rs` unter den Audio-Einstellungen,
  beide in einem Scrollbereich. Beschriftung englisch wie der übrige Dialog.
  - Hauptschalter (Toggler) und Hinweistext (unverschlüsselt, Firewall).
  - Liste SEND: Bus, Streamname, IP, Port, Format, „on“, ×, Zustand (sending / needs an address
    / off / not running).
  - Liste RECEIVE: Port, Puffer (10–500 ms), „on“, ×, Zustand (listening / off / not running).
  - INCOMING STREAMS: ankommende Streams mit Kanalzahl und dem Kanal, der sie nutzt.
  - Meldungen der Engine (`NetworkError`, deutsch) mit OK; Hinweis bei fremdem Empfänger.
- **Textfelder sind Entwürfe** (`Drafts`): Tippen ändert nichts, Enter schickt den ganzen
  Eintrag (`UpdateVbanSend`/`UpdateVbanReceiver`), der Rahmen ist amber, solange etwas offen
  ist. Ist der Port keine Zahl, meldet das schon die GUI.
- **Behobener Fehler beim Test:** Eine neu erscheinende Fehlerzeile verschob den Eingabefokus in
  ein anderes Textfeld; iced merkt sich den Fokus über die Position im Widget-Baum. Hinweise
  stehen deshalb immer im Baum, leer als `Space` der Höhe 0.
- **Bus:** Knopf **NET** zwischen UPMIX und M, nur bei Bussen mit Sender.
  - Amber, solange ein Sender läuft.
  - Klick schaltet alle Sender des Busses; Rechtsklick öffnet ⚙.
  - Tooltip mit den Zielen und einem Hinweis, wenn der Hauptschalter aus ist.
- **Hardware-Kanal:** Beim Wählen eines `vban:`-Geräts setzt die GUI das Format auf Auto. Damit
  ist die in Phase 2 offene Einschränkung behoben: Ein 5.1-Stream an einem 2.0-Kanal bleibt nicht
  mehr unverbunden.
- **Handbuch:** neues Kapitel `Manual/de/Netzwerk.md`; README und Titelleiste verweisen darauf.
- **Tests:**
  - gui2 55 (neu 4 in `network_settings`: Entwürfe, Port-Prüfung, sofort wirkende Listen,
    Aufräumen).
  - Unter Xvfb in privater PipeWire- und WirePlumber-Sitzung geprüft:
    - Dialog mit „sending“, „needs an address“, „listening“ und dem ankommenden Stream;
    - NET leuchtet, Klick schaltet aus;
    - neuer Hardware-Kanal wählt „VBAN: … von 127.0.0.1“ → „A 2.0“, Ton auf A2;
    - falsche Adresse → rote Meldung, Fokus bleibt im Feld.
- Screenshots: `docs/screenshot-vban.png` (⚙-Dialog mit Sendern, Empfänger und ankommendem
  Stream) und `docs/screenshot-vban-mixer.png` (Hardware-Kanal auf dem VBAN-Stream, NET an A1).

### Phase 4 – Tests und Doku

- `make test-audio`:
  - Bus → `vban-send` → 127.0.0.1 → `vban-recv` → Kanal: Sinus kommt mit −6,02 dBFS an
    (Toleranz je nach Format);
  - aus → kein Modul, kein Knoten;
  - an/aus/an ohne Reste;
  - Beenden → null `lm.*`-Knoten.
- Manuell beim Nutzer: zwei Rechner im LAN; wenn vorhanden, ein Windows-Rechner mit Voicemeeter
  in beide Richtungen.
- `CLAUDE.md` (Architektur: Netzwerk), Protokoll, `packaging/README.md` (keine neue
  Abhängigkeit, nur Hinweis Firewall).

#### Ergebnisse Phase 4 (2026-12-04)

- **`make test-audio`: 33/33 grün.** Neu sind zwei Prüfungen:
  - `mixer_vban_round_trip_over_localhost` prüft zusätzlich jedes Format (S24, F32, S16): der
    Sinus kommt jeweils mit −6,02 dBFS (±0,5) an.
  - `mixer_vban_carries_a_51_bus` (Port 6996): Ein 5.1-Bus (Upmix Copy) sendet; der Stream
    erscheint mit 6 Kanälen als Gerät mit Layout 5.1. Ein Hardware-Kanal auf Auto wird 5.1 und
    bringt den Ton auf A1.
  - Aus → kein Modul, kein Knoten; an/aus/an; Beenden ohne VBAN-Knoten: schon seit Phase 2 im
    Rundlauf-Test.
- **Befund (beobachtet mit PipeWire 1.4.2, `vban-recv`):**
  - Eine Empfangssitzung (Streamname + Absenderadresse) behält das Format ihres ersten Pakets.
  - Wechselt der Sender das Format, spielt der Empfänger **Rauschen bei etwa −1 dBFS**.
  - Die Sitzung bleibt auch nach 15 s Sendepause bestehen; `cleanup.sec = 2` als Modul-Argument
    ändert daran nichts.
  - Erst ein Neustart des Empfängers hilft.
  - Für JAMMeeter ↔ JAMMeeter (und jede andere PipeWire-Gegenstelle) heißt das: nach einem
    Formatwechsel den Empfänger dort aus- und einschalten. Das steht im Handbuch.
  - Ob Voicemeeter als Empfänger das Format pro Paket liest, ist ungeprüft. Das VBAN-Protokoll
    trägt es in jedem Paket.
  - Möglicher späterer Ausweg: Die Engine erkennt einen Formatwechsel nicht, weil sie die Pakete
    nicht sieht. Ein Knopf „Empfänger neu starten“ oder ein automatischer Neustart wäre nur eine
    Linderung.
  - **Umgesetzt am 2026-12-05 als Option `VbanReceiver.format_guard`** („Catch format changes“,
    `crates/lm-engine/src/net_guard.rs`):
    - Ein Thread der Engine nimmt den UDP-Port selbst an und liest den Kopf jedes Pakets.
    - Er reicht die Pakete unverändert über Loopback an je ein `vban-recv` pro Stream (Name + IP)
      weiter.
    - Bei einem Formatwechsel bekommt der Stream einen neuen lokalen Port; damit lädt
      `net::Modules::sync` sein Modul neu.
    - Knotenname und -beschreibung wie beim direkten Modul, die Geräte-Kennung bleibt.
    - Ursache im PipeWire-Quelltext bestätigt (`module-vban-recv.c`, 1.4.2 und master):
      `find_stream` sucht nur nach dem Streamnamen, das Format wird nur in `do_setup_stream`
      gelesen.
    - Gemessen: Weiterleitung im Median 0,02 ms, höchstens 0,1 ms pro Paket.
    - Audiotest `mixer_vban_format_guard_follows_format_changes`: S16 → S24 → F32 → S16 jeweils
      −6,02 dBFS. Gegenprobe ohne Option: nach dem ersten Wechsel −1,00 dBFS Rauschen.
- **Doku:** `packaging/README.md` (keine neue Abhängigkeit, Modul aus `libpipewire-0.3-modules`,
  Firewall-Port Sache des Nutzers); Handbuch: Hinweis beim Format und Zeile in der Fehlersuche;
  `CLAUDE.md`.
- **Offen, manuell beim Nutzer:** zwei Rechner im LAN; Voicemeeter in beide Richtungen; Drift
  über Stunden.

### Phase 5 – optional

- RTP/AES67 (`rtp-sink`/`rtp-source`, Ankündigung per SAP) über denselben Mechanismus, für
  Linux↔Linux und professionelle Geräte.
- ROC (robuster im WLAN), braucht `roc-toolkit` **[ungeprüft, ob in Ubuntu]**.
- VBAN-Text/Fernsteuerung bräuchte eigenen Code, da PipeWire es nicht anbietet.

## Risiken

- **Sicherheit:**
  - Jeder im Netz kann an den offenen Port senden; der Ton landet dann als „gefundener Stream“
    in der Liste.
  - Deshalb wird nichts automatisch in einen Kanal geroutet, der Nutzer wählt den Stream aus.
  - Standardmäßig nur senden, wenn ein Ziel eingetragen ist.
- **WLAN:** UDP ohne Fehlerkorrektur; Aussetzer bei Paketverlust. Puffer einstellbar.
- **Clock-Drift** bei Stunden Laufzeit: Phase 0 zeigt adaptives Resampling am selben Takt (3 min stabil); zwei echte Rechner über Stunden sind ungeprüft.
- **Verhalten der Module zwischen PipeWire-Versionen** (1.0 → 1.6): Die Argumente können
  abweichen. Getestet wird auf der Referenz Ubuntu 26.04.

## Entscheidungen (Nutzer, 2026-12-04)

- **E1 – Empfang:** Ein empfangener Stream ist ein **Gerät in der Geräteauswahl eines
  Hardware-Kanals**. Es gibt keinen eigenen Kanaltyp.
- **E2 – Senden:** Ein **bestehender A- oder B-Bus sendet zusätzlich** an ein Netzwerkziel;
  es gibt keine eigenen Netzwerk-Busse.
- **E3 – Ort:** Abschnitt **„Netzwerk (VBAN)“ im Einstellungsfenster (⚙)**.
- **E4 – Speicherung:** **Hauptschalter global** (`config.toml`), **Sende-/Empfangseinträge
  pro Profil**.
