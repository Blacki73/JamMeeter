# Plan: Send/Return über externe Plugin-Hosts und frei sortierbare FX-Kette

Stand: 2026-12-10, Branch `feature/send-return` (auf `feature/plugin-scan-process`).

## Anlass

> „können wir zusätzlich zu den beiden plugin hosts auch eine send/return option anbieten die die
> plugins nicht direkt im mixer lädt sondern in einem externen plugin host?“
> „ja committe und setze dann beide arten um. Ist es möglich im plugin manager Die fx kette so
> darzustellen dass die eingebauten effekte als nichtentfernbare pluginsa angezeigt werden so dass
> man die reihenfolge durch umsortierung der plugins selbst bestimmen kann?“

Externe Hosts: Carla, Ardour, Element, jalv … Sie sind über PipeWire oder pw-jack im selben Graphen
wie JAMMeeter.

## Heutiger Aufbau (Ausgangspunkt)

- Ein Knoten `lm.engine` mit festen Ports `strip.<id>.<pos>` (Eingänge) und `bus.<id>.<pos>`
  (Ausgänge). Ändern sich die Ports, wird der Knoten neu erzeugt (`mixer_install_node`). Dabei
  werden alle Plugin-Ketten neu instanziiert.
- Kanal im RT-Callback (`MixCore::process_chunk`): Gate → Compressor → EQ → `InsertChain` (eigene
  Plugins, Trait `Insert`) → Fader → Meter → Matrix.
- B-Busse haben ein virtuelles Gerät `Audio/Source/Virtual`, für andere Programme ein Mikrofon.
  Virtuelle Kanäle haben ein `Audio/Sink`.

## Teil 1 – Aux-Send/Return (parallel)

Schon heute möglich: B-Bus in den externen Host, dessen Ausgabe in einen virtuellen Kanal. Zwei
Lücken:

1. Das virtuelle Gerät des B-Busses erscheint überall als Mikrofon, der virtuelle Kanal als
   Lautsprecher.
2. Die Verbindungen muss man im externen Host oder in qpwgraph selbst ziehen.

Vorschlag:

- **Ziel-/Quellen-Auswahl „Programme“:** In der Geräteauswahl eines A-Busses (Ziel) und eines
  Hardware-Kanals (Quelle) stehen zusätzlich laufende Programme mit Audio-Ports, die nicht von
  JAMMeeter sind.
  - Kennung über `node.name`, z. B. „Carla“, so wie heute Geräte; kommt das Programm wieder,
    verbindet der LinkManager neu.
  - Gefiltert: keine `lm.*`-Knoten, keine Hardware (die steht schon da), keine reinen Wiedergabe-
    Streams von Anwendungen (`Stream/Output/Audio` mit `application.name`, z. B. Firefox). Diese
    Abgrenzung ist zu prüfen, unbestätigt: Wie pw-jack-Clients aussehen (Medienklasse), weiß ich
    nicht sicher.
- **Aux-Send** = A-Bus mit einem Programm als Ziel, Fader und Limiter wie jeder Bus. Kein
  Mikrofon-Gerät nötig.
- **Aux-Return** = Hardware-Kanal mit einem Programm als Quelle, mit Gate/Comp/EQ/Fader und
  Routing wie jeder Kanal.
- Der Bus braucht keine neue Art; in der Auswahl steht ein Abschnitt „Programme“.

## Teil 2 – Insert-Send/Return (seriell im Kanal)

- Im FX-Fenster neuer Eintrag **„Externer Insert“**, ein Slot wie ein Plugin, verschiebbar und
  ausschaltbar. Höchstens einer pro Kanal (zunächst).
- `lm.engine` bekommt für diesen Kanal die Ports `strip.<id>.send.FL/FR` (Ausgang) und
  `strip.<id>.return.FL/FR` (Eingang). Nur Stereo, wie die Plugins.
  - Erzeugt nur, wenn der Kanal einen externen Insert hat.
  - Hinzufügen oder Entfernen erzeugt den Knoten neu, wie eine Formatänderung, mit kurzer Lücke.
  - Nicht gewählt: immer alle Kanäle mit Send/Return-Ports, das wären 4 Ports mehr je Kanal in
    jedem Patchbay.
- RT: Der Slot ist ein `Insert`. Er schreibt sein Eingangssignal in den Sendepuffer und gibt den
  Rückweg aus. Der Callback kopiert Ports ↔ Puffer.
- **Ohne Verbindung am Rückweg leitet der Slot durch, statt stumm zu werden.**
  - Erkennung: Ein Link am Return-Port existiert im `GraphModel` → Atomic am Kanal.
- Verbindung: wahlweise ein Programm aus der Liste (wie Teil 1). JAMMeeter verbindet dann Send →
  Programm-Eingänge und Programm-Ausgänge → Return. Oder „von Hand“ (qpwgraph, Carla-Patchbay).
- **Latenz:** `lm.engine` → Programm → `lm.engine` ist eine Schleife im Graphen. PipeWire behandelt
  so eine Verbindung nach meinem Stand als Rückkopplung: Der Rückweg kommt einen Takt (Quantum)
  später an, also 1024/48000 ≈ 21 ms bzw. 256/48000 ≈ 5 ms. **Unbestätigt, wird zuerst gemessen**
  (Audio-Test mit `pw-loopback` als externem Host).
  - Diese Latenz plus die des Programms (unbekannt) zählt als Plugin-Latenz des Slots für SYNC.
    Dafür gibt es einen Regler „Zusatzlatenz“ in ms am Slot.

## Teil 3 – Eingebaute Effekte als feste Glieder der FX-Kette (sortierbar)

Machbar. Die FX-Liste zeigt dann z. B.

```
[GATE]  [COMP]  [EQ]  LSP Hall  Externer Insert  Cardinal FX
```

Die eingebauten Effekte lassen sich verschieben und ein- oder ausschalten (wie heute über
DYN/EQ), aber nicht entfernen.

- Profil: `StripState.chain_order` (Liste aus `gate`, `comp`, `eq`, `slot:<id>`). Fehlt die Liste,
  gilt der heutige Ablauf; alte Profile laden unverändert.
- RT:
  - Die Reihenfolge wird als kleines festes Array an den Kanal gegeben (Atomics).
  - `InsertChain` lässt sich abschnittsweise ausführen (`process_range`), damit eingebaute
    Effekte zwischen Plugins liegen können.
  - Die Überblendung bei Bypass bleibt pro Slot.
- Analyse-Abgriffe folgen den Effekten statt festen Stellen:
  - DYN-Grafen: vor und nach dem Gate, vor und nach dem Compressor.
  - EQ-Spektrum: vor und nach dem EQ.
  - Das Verhalten bleibt gleich, nur die Stelle wandert mit.
- Fader, Meter und Routing bleiben am Ende; davor lässt sich nichts schieben.
- GUI: FX-Fenster mit Ziehen zum Umsortieren (gibt es für Plugins schon). Eingebaute Glieder sind
  gekennzeichnet und ohne ×; Klick öffnet EQ- bzw. DYN-Fenster.
- Tests: Reihenfolge Comp vor Gate ergibt messbar anderen Pegel; altes Profil = alte Reihenfolge.

## Ergebnisse der Umsetzung (2026-12-10)

- **Gemessen:** Die Rundreise durch einen externen Insert dauert genau ein Quantum (1024 Samples =
  21,33 ms bei 48 kHz), mit einem Host aus einem Knoten (JACK-Client, Test-Host) wie mit
  pw-loopback.
- **Gefunden:** Ein Rückweg direkt in `lm.engine` hält den ganzen Graphen an, sobald das Programm
  getrennte Knoten für Ein- und Ausgang hat (pw-loopback, filter-chain; vermutlich auch
  EasyEffects, unbestätigt). PipeWire sieht die Schleife durch das Programm nicht. Darum kommt
  jeder Eingang aus einem Programm in den eigenen Knoten `lm.return` und von dort über einen
  Ringpuffer einen Takt später in die Engine; für PipeWire gibt es keine Schleife mehr.
- **Teil 1:** Programme stehen in den Gerätelisten („Programm: …“). Ein Hardware-Kanal mit einem
  Programm als Quelle hängt an `lm.return` (immer einen Takt später, auch ohne Schleife).
- **Teil 2:** wie geplant, statt eines Reglers „Zusatzlatenz“ gibt es ein Feld für die Rundreise
  und MESSEN (Klick durch das Programm, Zeit bis zur Spitze im Rückweg).
- **Offen, unbestätigt:** Wie Carla/Ardour über pipewire-jack aussehen (`client.api` = jack, ein
  Knoten mit Ein- und Ausgängen, Kanalnamen der Ports). Ohne JACK im Container nicht geprüft; ohne
  Kanalnamen paart der LinkManager in Port-Reihenfolge.

- **Teil 3 (umgesetzt):** statt `chain_order` heißt das Feld `StripState.chain` (`ChainItem`:
  `gate`, `comp`, `eq`, `{slot = <id>}`), leer = alte Reihenfolge und wird dann nicht
  gespeichert. Die Plugin-Reihenfolge bleibt in `plugins` maßgeblich (daraus wird die
  `InsertChain` gebaut); die Kette legt nur fest, wo die eingebauten Effekte zwischen den Plugins
  stehen. RT: ein `AtomicU64` je Kanal mit den drei eingebauten Effekten und der Zahl laufender
  Plugins vor jedem. Kein Ziehen mit der Maus, sondern ↑ ↓ wie bisher bei den Plugins.

## Reihenfolge der Umsetzung

1. Messen: Schleifen-Latenz in PipeWire (Prototyp Insert-Ports + `pw-loopback`).
2. Teil 2 (Insert), danach Teil 1 (Programme als Ziel/Quelle; nutzt die Programmliste aus Teil 2).
3. Teil 3 (sortierbare Kette), wenn gewünscht.
4. Jeweils: Audio-Tests, Handbuch EN/DE, CLAUDE.md, Protokoll; Commit pro Teil auf Nachfrage.
