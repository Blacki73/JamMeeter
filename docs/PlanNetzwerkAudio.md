# Plan: Netzwerk-Audio (VBAN) als zuschaltbares Modul

Stand: 2026-12-04, Entwurf; Entscheidungen E1–E4 getroffen (am Ende). Punkte mit **[ungeprüft]**
sind Annahmen, die Phase 0 klärt.

## Ziel

- LinuxMeeter kann Ton über das Netzwerk **senden** und **empfangen**, kompatibel zu VBAN
  (dem Protokoll von Voicemeeter).
- Die Funktion ist **aus**, bis der Nutzer sie einschaltet. Solange sie aus ist, wird nichts
  geladen, kein Port geöffnet und kein Knoten angelegt. Das Verhalten ist dann exakt wie heute.
- Kein eigener Netzwerkcode: PipeWire bringt VBAN mit, LinuxMeeter lädt und verbindet nur.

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
  - Diese Knoten sind die „Geräte“, die ein Eingangskanal aufnimmt.
  - Über `stream.rules` lassen sich `node.name`/`media.class` pro `sess.name` festlegen, damit
    der Knotenname stabil ist (Grundregel: nie auf Global-IDs schlüsseln).
  - Welche `media.class` der Knoten ohne Regel bekommt (Audio/Source oder ein
    Wiedergabe-Stream), ist **[ungeprüft]**.
  - `source.ip` muss auf `0.0.0.0` stehen, um von anderen Rechnern zu empfangen. Ein Filter
    auf den Absender ginge dann nur noch über die Regeln **[ungeprüft]**.
- **Takt:** Die Soundkarten zweier Rechner laufen nie exakt gleich schnell. Vermutlich gleicht
  `vban-recv` das wie das RTP-Modul über die Puffer-Füllung und adaptives Resampling aus
  **[ungeprüft]**.
- **Formate:** VBAN überträgt u. a. 16 und 24 Bit Ganzzahl sowie 32 Bit Float. Voicemeeter sendet
  nach Werkseinstellung 24 Bit **[ungeprüft]**. Der Empfang erkennt das Format am Paketkopf.
- **Laden im eigenen Kontext:** Die Engine hat ihren eigenen `pw_context`. Ein dort geladenes
  Modul gehört dem Prozess und verschwindet mit ihm. Die Regel „null `lm.*`-Knoten nach dem
  Beenden“ bleibt damit erfüllt.
  - pipewire-rs 0.10 hat dafür keine sichere Hülle. Das alte `filterchain.rs` (git, vor
    `8175531`) hatte einen kleinen FFI-Shim um `pw_context_load_module` /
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

### Phase 1 – Protokoll und Profil

- Neue Typen in `lm-protocol`, alle mit `serde(default)`. Alte Profile laden unverändert, VBAN
  ist dann aus.
  - `NetworkSettings { enabled: bool, sends: Vec<VbanSend>, receives: Vec<VbanRecv> }`
  - `VbanSend { id, bus: BusId, stream_name, ip, port, format, enabled }`
  - `VbanRecv { id, stream_name, port, latency_ms, enabled }`; ein empfangener Stream wird
    zu einem Gerät, das ein Hardware-Kanal auswählt (E1).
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
- Empfangen: ein `vban-recv`-Modul pro Port, mit `stream.rules`, die den Knoten stabil
  `lm.vban.recv.<streamname>` nennen. Die Engine meldet neu eintreffende Streams als Geräte.
- Fehler: Ist `pw_context_load_module` erfolglos (Modul fehlt, Port belegt), kommt ein
  `NetworkError`. Der Rest der Engine läuft weiter.
- Profilwechsel: Die Module folgen den Einstellungen des neuen Profils (Diff, kein
  Komplett-Neuaufbau).
- Diagnose (`LM_DIAG`): geladene Module, Argumente, empfangene Streams.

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
- Handbuch: neues Kapitel `Manual/Netzwerk.md` mit Einrichtung, Voicemeeter-Gegenstelle und
  Firewall.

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
- **Clock-Drift** bei Stunden Laufzeit: in Phase 0 beobachten.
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
