<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Plugins und Effektkette

[English](../Plugins.md) | **Deutsch**

Jeder Eingangskanal schickt seinen Ton vor dem Lautstärkeregler durch eine **Effektkette**. Darin
können drei Arten von Effekten stehen:

| Art | Was | Wo er läuft |
|---|---|---|
| **Eingebaut** | **GATE**, **COMP** und **EQ** (siehe [Kanalbedienung](Kanalbedienung.md#dyn-fenster)) | in JAMMeeter, immer vorhanden |
| **Plugins (interner Host)** | installierte **LV2**- und **CLAP**-Effekte | von JAMMeeter selbst geladen |
| **Externer Insert (externer Host)** | ein beliebiger Plugin-Host wie **Carla** (VST2/VST3, LADSPA, Windows-Plugins über yabridge …) | in einem anderen Programm; JAMMeeter schickt den Ton dorthin und holt ihn zurück |

Alle drei stehen in einer Liste und werden dort sortiert: im **FX-Fenster** des Kanals.
Lautstärkeregler, Pegelanzeige und Ausgänge (A1 … B2) kommen immer nach der ganzen Kette.

## FX-Fenster öffnen

- **Rechtsklick auf FX** in einem Kanal öffnet das FX-Fenster.
- **Linksklick auf FX** überbrückt die eigenen Plugins des Kanals oder schaltet sie wieder ein (die
  eingebauten Effekte laufen weiter). **FX** leuchtet, wenn der Kanal Plugins hat und sie nicht
  überbrückt sind.

## Plugin-Formate (⚙ → Plugins)

JAMMeeter ist Host für zwei Plugin-Formate. Welche geladen werden, stellt man unter
**⚙ → Plugins** ein: **LV2** ist an, **CLAP** aus, bis man es dort einschaltet. Plugins aller
eingeschalteten Formate stehen gemeinsam im FX-Fenster; in der Bedienung gibt es keinen
Unterschied. Die Einstellungsseite zeigt auch, wie viele Plugins gefunden wurden, listet Plugins,
die beim Einlesen abgestürzt sind und übersprungen werden, und hat **NEU SCANNEN** für neu
installierte Plugins. Einzelheiten: [Titelleiste → Plugins](Titelleiste.md#plugins).

JAMMeeter bringt selbst keine Plugins mit. Eine große Auswahl liefert z. B. das Paket
`lsp-plugins-lv2`.

## FX-Fenster

Im FX-Fenster hängt man installierte **LV2- oder CLAP-Effekte** in den Kanal, z. B. Hall, Delay,
Rauschunterdrückung oder einen weiteren EQ. Sie laufen **vor dem Lautstärkeregler**, anfangs nach
dem EQ, die Pegelanzeige des Kanals zeigt also schon ihr Ergebnis.

- **Links die Kette:** Alles darin läuft von oben nach unten.
  - **GATE**, **COMP** und **EQ** sind die eingebauten Effekte (markiert mit „eingebaut“). Sie
    sind immer da und haben kein **×**. **ON/OFF** schaltet sie wie die Regler und Knöpfe am
    Kanal; ein Klick auf den Namen öffnet das DYN- bzw. EQ-Fenster. Ein neuer Kanal beginnt mit
    GATE → COMP → EQ → Plugins, wie bisher.
  - **ON/OFF** schaltet ein Plugin einzeln (weich überblendet, ohne Knacken).
  - **↑ ↓** ändern die Reihenfolge, auch die der eingebauten Effekte: z. B. ein Plugin zur
    Rauschunterdrückung vor das Gate oder den EQ vor den Kompressor. Die Reihenfolge wird im Profil
    gespeichert.
  - **×** entfernt das Plugin.
  - Ein Klick auf den Namen zeigt rechts seine Regler.
  - Der Lautstärkeregler kommt immer nach der ganzen Kette.
  - Im Kopf des Fensters stehen die Latenz der Kette, **PRESETS** (siehe
    [FX-Presets](#fx-presets)) und **AKTIV/BYPASS**.
- **+ Plugin** öffnet rechts die Auswahl.
  - Das Suchfeld findet Plugins nach Name, Art (z. B. „Reverb“, „Delay“) oder Hersteller.
    Jedes eingegebene Wort muss vorkommen, „comp stereo“ findet also „LSP Compressor Stereo“.
  - Ein Klick fügt das Plugin am Ende der Kette ein.
  - Sind mehrere Formate eingeschaltet, zeigt **ALLE · LV2 · CLAP** neben der Anzahl nur die
    Plugins eines Formats, und jede Zeile nennt ihr Format. Der Filter bleibt, bis JAMMeeter
    beendet wird.
  - Angeboten werden Stereo-Effekte (2 Ein-, 2 Ausgänge) und Mono-Effekte (1 Ein-, 1 Ausgang)
    ohne Sidechain. Instrumente, Plugins mit Sidechain-Eingängen und solche, die aus Mono
    Stereo machen (1 → 2), fehlen in der Liste.
  - Mono-Plugins sind mit „Mono“ markiert. Sie laufen in jedem Kanal **zweimal**, einmal für
    links und einmal für rechts, mit denselben Einstellungen; die Seiten werden nicht gemischt.
    Das eigene Fenster eines Mono-Plugins zeigt Grafiken und Pegel des linken Kanals.
  - Direkt nach dem Programmstart dauert das Einlesen der Plugins ein paar Sekunden. Bis dahin
    steht dort „Plugin-Liste wird geladen“. Der erste CLAP-Scan lädt jedes CLAP-Plugin einmal
    und kann länger dauern; danach merkt sich JAMMeeter das Ergebnis und lädt nur neue oder
    geänderte Dateien.
- **Rechts die Regler** des gewählten Plugins: Schieberegler für Zahlenwerte, **ON/OFF** für
  Schalter, Auswahllisten für Betriebsarten.
  - Das Suchfeld filtert die Regler; große Plugins haben über hundert.
  - **Doppelklick auf einen Reglernamen** setzt diesen Regler auf seinen Standardwert.
  - **RESET** setzt alle Regler des Plugins zurück.
  - **OBERFLÄCHE** (nur bei Plugins mit eigener Oberfläche, z. B. allen LSP-Plugins) öffnet die
    Bedienoberfläche des Plugins in einem eigenen Fenster; ein zweiter Klick schließt sie
    wieder. Was man dort dreht, übernimmt JAMMeeter sofort, und umgekehrt zeigt das Fenster
    die Änderungen aus der Reglerliste und RESET. Grafiken, Spektrum und Pegelanzeigen des
    Plugins laufen live mit; bei LSP-EQs ist die Spektrumanalyse ab Werk aus (im Plugin-Fenster
    unter „FFT“ oder in der Reglerliste unter „FFT analysis“ einschalten). LSP zeigt nach jedem
    Versionswechsel einmal einen Begrüßungsdialog; den schließt man mit „Close“.
    Manche Oberflächen arbeiten direkt mit dem laufenden Plugin (z. B. Cardinal FX), ebenso jedes
    Fenster eines CLAP-Plugins. Sie öffnen sich nur, solange das Plugin läuft. Wird die Kette neu
    aufgebaut (anderes Plugin eingefügt oder entfernt, Abtastrate geändert), schließt sich so ein
    Fenster kurz und öffnet sich wieder.
    Unter Wayland läuft das Fenster wie bei LV2 über XWayland; CLAP-Plugins ohne X11-Oberfläche
    haben keinen Knopf **OBERFLÄCHE**.
- **AKTIV/BYPASS** (oben rechts) überbrückt die Plugins und den externen Insert, wie ein
  Linksklick auf **FX**; GATE, COMP und EQ laufen weiter.
- **×** oder **Esc** schließt das Fenster.

Kette und Reglerwerte werden im Profil gespeichert. Fehlt ein Plugin beim nächsten Start (z. B.
deinstalliert), steht es grau mit „(fehlt)“ in der Kette und lässt den Ton unverändert durch.
Genauso geht es Plugins eines ausgeschalteten Formats; sie sind mit „(CLAP aus)“ bzw.
„(LV2 aus)“ markiert und laufen wieder, sobald das Format eingeschaltet ist.
Liefert ein Plugin ungültige Werte, schaltet JAMMeeter es aus und zeigt oben im Fenster einen
Hinweis.

## Last und Schutz vor fehlerhaften Plugins

- Neben jedem eingeschalteten Plugin steht seine **Last**: wie viel Rechenzeit es im Verhältnis
  zur Dauer des Tons braucht (LSP-Effekte meist unter 1 %). Über 50 % wird die Zahl rot.
- Braucht ein Plugin etwa eine halbe Sekunde lang ständig mehr als die Hälfte der Zeit, schaltet
  JAMMeeter es aus, bevor der Ton auf allen Kanälen aussetzt, und meldet das im FX-Fenster.
- Stürzt JAMMeeter ab, während eigene Plugins geladen sind, startet es beim nächsten Mal mit
  **allen eigenen Plugins ausgeschaltet** und zeigt oben einen roten Hinweis. Die Plugins
  werden dann erst geladen, wenn man sie im FX-Fenster einzeln wieder einschaltet. So lässt sich
  herausfinden, welches den Absturz verursacht. **OK** blendet den Hinweis aus.
- Normales Beenden (Fenster schließen, Abmelden, Strg+C im Terminal) zählt nicht als Absturz.

## Latenz

Die Latenz eines Plugins steht neben seinem Namen („Latenz 5,0 ms“), die der ganzen Kette oben
im Fenster. SYNC gleicht sie zwischen Kanälen aus (siehe „[Ausgänge synchronisieren](Kanalbedienung.md#ausgänge-synchronisieren-sync)“).

## Zustand der Plugins

Auch der **innere Zustand** eines Plugins über die Regler hinaus wird im Profil gespeichert,
z. B. die im Plugin-Fenster geladene Datei einer Faltung (LSP Impulse Responses). JAMMeeter
liest ihn alle paar Sekunden aus dem laufenden Plugin und beim Speichern; nach einem Neustart
oder Profilwechsel lädt das Plugin die Datei wieder. Gespeichert wird nur der **Pfad**:
Wird die Datei verschoben oder gelöscht, fehlt sie dem Plugin beim nächsten Start.
**RESET** setzt nur die Regler zurück, eine geladene Datei bleibt. CLAP-Plugins behalten ihren
Zustand genauso; was er enthält, bestimmt das Plugin.

## FX-Presets

Ein FX-Preset speichert die Plugin-Kette eines Kanals unter einem Namen. So lässt sich eine
Plugin-Zusammenstellung später wieder abrufen oder in einem anderen Kanal verwenden. Presets
gehören zu keinem Profil: Jeder Kanal jedes Profils kann sie laden.

- **PRESETS** im Kopf des FX-Fensters öffnet rechts die Verwaltung, ein zweiter Klick schließt
  sie. Nach dem Laden oder Speichern steht auf dem Knopf **PRESET: Name** mit dem Preset des
  Kanals (der Name bleibt, auch wenn man die Kette danach ändert).
- Ein Preset enthält die Plugins mit allen Einstellungen und ihrem inneren Zustand (z. B. eine
  geladene Impulsantwort), den externen Insert mit seinen Programmen und seiner Latenz und die
  Plätze von **GATE**, **COMP** und **EQ** in der Kette. Die Einstellungen von Gate, Kompressor
  und EQ selbst bleiben am Kanal.
- **+ Kette als Preset speichern** fragt nach einem Namen. Gibt es schon ein Preset mit diesem
  Namen, fragt JAMMeeter vor dem Überschreiben nach.
- Ein Klick auf den Namen eines Presets lädt es in den Kanal. Laden **ersetzt** die Plugins des
  Kanals; hat der Kanal welche, fragt JAMMeeter vorher nach. Das zuletzt geladene Preset ist mit ●
  markiert.
- **SPEICHERN** neben einem Preset überschreibt es mit der Kette des Kanals (nach Rückfrage),
  **UMBENENNEN** benennt es um, **×** löscht es (nach Rückfrage). Löschen ändert nichts an den
  Kanälen, die seine Plugins verwenden.
- Plugins eines Presets, die auf diesem Rechner nicht installiert sind (oder deren Format aus
  ist), bleiben wie in einem Profil als „fehlt“ in der Kette.
- Die Presets sind Dateien in `~/.config/jammeeter/fx-presets/` (eine `.toml` je Preset); man
  kann sie auf einen anderen Rechner kopieren.

## Profile, Presets und Einstellungen: was wo gespeichert wird

| Was | Gespeichert in | Wechselt mit |
|---|---|---|
| Kette eines Kanals: Plugins mit Werten und Zustand, externer Insert, Reihenfolge einschließlich GATE/COMP/EQ, Bypass | dem **Profil** (`~/.config/jammeeter/profiles/<Name>.toml`) | dem Profil |
| Werte von GATE, COMP und EQ | dem **Profil** | dem Profil |
| FX-Presets | `~/.config/jammeeter/fx-presets/<Name>.toml` | nichts: jeder Kanal jedes Profils kann sie laden |
| Plugin-Formate an/aus, Scan-Zwischenspeicher, übersprungene Plugins | `~/.config/jammeeter/config.toml`, `plugin-cache/` | nichts: je Benutzer |

Zwischen Plugin-Zusammenstellungen wechselt man also auf zwei Wegen:

- **Je Profil:** Jedes Profil hat seine eigenen Ketten. Ein Profilwechsel (Titelleiste, siehe
  [Titelleiste → Profile](Titelleiste.md#profile)) wechselt die Plugins aller Kanäle auf einmal,
  z. B. ein Profil „Streaming“ mit Rauschunterdrückung und ein Profil „Musik“ ohne.
- **Je Kanal mit FX-Presets:** Ein Preset setzt eine gespeicherte Kette in einen Kanal, in jedem
  Profil, z. B. dieselbe Sprach-Kette für das Mikrofon in allen Profilen oder für ein zweites
  Mikrofon.

## Effekte in einem anderen Programm (externe Hosts)

Plugins können statt in JAMMeeter auch in einem eigenen Programm laufen, z. B. in **Carla**.
Carla kann zusätzlich VST2/VST3- und LADSPA-Plugins laden, über yabridge auch Windows-Plugins.
Stürzt dort ein Plugin ab, fällt nur dieses Programm aus; das Mischpult spielt weiter. Den
Arbeitsspeicher der Plugins belegt dann jenes Programm, nicht JAMMeeter.

Es gibt zwei Wege:

**Externer Insert (in Reihe, innerhalb eines Kanals).** Im FX-Fenster fügt **+ Externer Insert**
einen Eintrag „⇄ Externer Insert“ in die Kette ein. Er lässt sich wie ein Plugin ein- und
ausschalten und verschieben; ein Kanal hat höchstens einen.

- **Senden an:** das Programm, dessen Eingänge den Ton des Kanals an dieser Stelle der Kette
  bekommen.
- **Rückweg von:** das Programm, dessen Ausgänge in die Kette zurückkommen.
- **Von Hand (Patchbay)** überlässt die Verbindungen dir, z. B. in Carlas Patchbay oder in
  qpwgraph. Die Ports heißen `lm.engine:insert.<Kanal>.send.FL/FR` und
  `lm.return:insert.<Kanal>.return.FL/FR`.
- Ist am Rückweg nichts angeschlossen, geht der Ton **unverändert** durch den Insert, nicht
  stumm. „Rückweg verbunden“ zeigt, wenn etwas angeschlossen ist.
- **Rundreise:** Hin und zurück dauert mindestens **einen Audiotakt** (das PipeWire-Quantum,
  z. B. 21,3 ms bei 1024 Samples und 48 kHz), dazu, was das Programm selbst braucht. **MESSEN**
  schickt einen Klick durch das Programm und misst, wann er zurückkommt; etwa eine Sekunde lang
  hört man den Kanal dabei ohne den Insert. Der Wert lässt sich auch eintippen (Enter). SYNC
  rechnet mit ihm wie mit der Latenz eines Plugins.
- Wird ein externer Insert hinzugefügt oder entfernt, baut das Mischpult seine Engine neu auf:
  Der Ton setzt kurz aus, und die eigenen Plugins werden neu geladen.

**Aux-Weg (parallel, z. B. ein Hall für mehrere Kanäle).** Das Programm als Gerät eines
**A-Busses** wählen (es bekommt die Mischung aller Kanäle, die auf diesen Bus gehen) und als Gerät
eines **Hardware-Kanals** (seine Ausgabe kommt dort zurück und lässt sich wie jeder Kanal mit
A1 … weiterleiten). Diesen Kanal nicht auf denselben A-Bus schalten, sonst läuft der Ton im Kreis.

Ein Kanal, dessen Ton aus einem anderen Programm kommt, erreicht das Mischpult über den Knoten
`lm.return`, einen Audiotakt später. Das ist Absicht: Hat ein Programm getrennte Knoten für Ein-
und Ausgang, sieht PipeWire die Schleife durch das Mischpult nicht, und der ganze Audiograph
bliebe stehen.

### Beispiel: Carla als externer Insert

Die Schritte auf der Seite von JAMMeeter; wie man in Carla Plugins hinzufügt, beschreibt dessen
eigene Dokumentation.

1. Carla starten und dort die Effekte einfügen. Carla muss mit Audio-Ein- und -Ausgängen im
   PipeWire-Graphen laufen (über die JACK-Unterstützung von PipeWire).
2. In JAMMeeter das FX-Fenster des Kanals öffnen und **+ Externer Insert** klicken.
3. Unter **Senden an** und **Rückweg von** Carla wählen. Es steht mit seinem Namen in den Listen;
   wenn nicht, **Von Hand (Patchbay)** wählen und die Ports in Carlas Patchbay oder in qpwgraph
   verbinden.
4. „Rückweg verbunden“ erscheint. **MESSEN** klicken, damit SYNC die Rundreise kennt.
5. Den Eintrag in der Kette an die Stelle schieben, an der die Effekte wirken sollen, z. B. nach
   dem EQ.

Getestet ist das bisher mit `pw-loopback` und einem Test-Host an Stelle des Programms; ein Test mit
Carla selbst steht noch aus.
