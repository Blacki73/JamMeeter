<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Kanalbedienung

[English](../Channels.md) | **Deutsch**

Der Mixer besteht aus senkrechten Streifen (Strips). Links stehen die **Eingangskanäle** –
alles, was in den Mixer hineingeht –, rechts unter „Busse“ die **Ausgänge**.

- **Hardware**: Eingänge von echten Geräten, z. B. ein Mikrofon.
- **Virtuell**: virtuelle Ausgabegeräte (z. B. „System“, „Music“, „Chat“). Programme wählen sie in
  den Audioeinstellungen des Systems als Ausgabegerät; dort heißen sie „JAM System“, „JAM Music“ …
- **Busse**: A-Busse (A1, A2 …) geben auf echte Geräte aus (Lautsprecher, Kopfhörer), B-Busse
  (B1, B2 …) sind virtuelle Mikrofone, die andere Programme (Discord, OBS …) als Mikrofon
  auswählen können.

## Kanäle hinzufügen und entfernen

- **Hinzufügen:** **+** neben „Hardware“ oder „Virtuell“ klicken. Der neue Kanal erscheint rechts
  in der Gruppe, das Fenster wird breiter.
  - **Hardware** („Input 4“ …): startet **ohne Gerät** („—“); das Eingangsgerät in der
    Auswahlliste wählen. Ab Werk geht er auf **B1**.
  - **Virtuell** („Virtual 5“ …): bekommt ein eigenes Ausgabegerät „JAM Virtual 5“, das Programme
    auswählen können. Ab Werk geht er auf **A1**.
- **Entfernen:** **×** oben rechts im Kanal klicken – es erscheint **entfernen?** – und zum
  Bestätigen noch einmal klicken. Der Kanal verschwindet samt Einstellungen; bei einem
  virtuellen Kanal auch sein Ausgabegerät (Programme, die dorthin spielten, wechseln auf ein
  anderes Gerät). Ein anderes **×** oder **+** bricht die Nachfrage ab.
- Ist **DEFAULT OUT** an und wird der erste virtuelle Kanal entfernt, übernimmt der nächste
  virtuelle Kanal die Rolle; ist keiner mehr da, wird die vorherige Standardausgabe
  wiederhergestellt.
- Während ein Kanal hinzugefügt oder entfernt wird, ist der Ton aller Kanäle kurz
  unterbrochen (Bruchteil einer Sekunde).

## Busse hinzufügen und entfernen

- **Hinzufügen:** Neben **Busse** stehen **+A** und **+B**:
  - **+A** legt einen Hardware-Ausgang an („A3 Output 3“). Er spielt zunächst auf die
    Standardausgabe des Systems; das Gerät wählt man wie bei A1 in der Auswahlliste im Kopf.
    Ohne Ausgabegerät im System lässt sich kein A-Bus anlegen.
  - **+B** legt ein neues virtuelles Mikrofon an („B3 Mic 3“, im System „JAM Mic 3“), das
    Programme als Mikrofon auswählen können.
  - Neue Busse bekommen die nächste freie Nummer und stehen sortiert: erst alle A-, dann alle
    B-Busse. Kein Kanal geht anfangs auf den neuen Bus.
- **Höchstens 8 Busse** (A und B zusammen); dann sind +A und +B ausgegraut.
- Jeder weitere Bus verlängert die Knopfspalte neben jedem Fader um einen Knopf. Ab dem fünften
  Bus wird das Fenster deshalb pro Bus 26 Pixel höher, damit die Fader nicht kürzer werden (auch
  in der Kompaktansicht); mit weniger Bussen wird es entsprechend niedriger.
- **Entfernen:** **×** oben rechts im Bus, es erscheint **entfernen?**, noch einmal klicken.
  Der Bus verschwindet samt Einstellungen, alle Kanäle verlieren diesen Ausgang; bei einem
  B-Bus verschwindet auch sein virtuelles Mikrofon (Programme, die davon aufnahmen, bekommen
  ein anderes Mikrofon). Der **letzte Bus** lässt sich nicht entfernen (kein ×).
- Busse lassen sich in jedem Profil anders zusammenstellen; sie werden im Profil gespeichert.
- Auch beim Hinzufügen und Entfernen eines Busses ist der Ton kurz unterbrochen.

## Kanäle und Busse umbenennen

- **Doppelklick** auf den Namen eines Kanals (Hardware oder virtuell, z. B. „Music“) oder eines
  Busses (z. B. „Speakers“; das Kürzel A1 bleibt) öffnet ein Eingabefeld, der alte Name ist
  markiert.
- **Enter** übernimmt den neuen Namen, **Esc** bricht ab. Leere Namen werden ignoriert, Namen
  sind höchstens 32 Zeichen lang.
- Der Name im Mixer ändert sich sofort und wird im Profil gespeichert.
- Virtuelle Kanäle: Der Name des Ausgabegeräts im System folgt („JAM Music“ → „JAM Spiele“):
  - Spielt gerade **kein** Programm in den Kanal, ändert er sich sofort.
  - Spielt ein Programm hinein, bleibt der alte Systemname bis zum nächsten Start von
    JAMMeeter – sonst würde das Programm vom Gerät getrennt.
- B-Busse: Ebenso folgt der Name des virtuellen Mikrofons („JAM Stream Mic“ → „JAM Stream“), sofort,
  wenn gerade **kein** Programm davon aufnimmt, sonst beim nächsten Start.
- Hardware-Kanäle und A-Busse: Nur der Name im Mixer ändert sich; die Geräte (Mikrofon,
  Lautsprecher) behalten ihren Systemnamen.

## Programme zwischen Kanälen verschieben

Unter dem Color-Pad jedes virtuellen Kanals steht, welche Programme gerade in diesen
Kanal spielen, z. B. „Firefox“ oder „Spotify“. Ein Programm mit mehreren Streams
erscheint einmal, mit der Anzahl in Klammern („▸ Firefox (2)“). Spielt nichts, steht dort
„keine Wiedergabe“.

![JAMMeeter](../../docs/screenshot-appstream-DnD.png)

Unter jedem Programmnamen sitzt ein waagrechter Lautstärkeregler mit Prozentanzeige. Er
regelt die Lautstärke dieses Programms selbst, unabhängig vom Fader des Kanals. Die Skala
entspricht der Lautstärkeregelung des Systems (pavucontrol, KDE): 100 % = unverändert,
50 % ≈ −18 dB. Änderungen dort erscheinen auch hier und umgekehrt; WirePlumber merkt sich
die Lautstärke pro Programm.

Um ein Programm in einen anderen Kanal zu leiten, den Eintrag mit der Maus auf einen
anderen virtuellen Kanal ziehen und loslassen. Der Zielkanal ist beim Ziehen amber umrandet.
Loslassen über einer anderen Stelle oder **Esc** bricht ab.

Das entspricht dem Verschieben in der Lautstärkeregelung des Systems (z. B. pavucontrol):
Der Session-Manager (WirePlumber) verbindet den Stream um.

**JAMMeeter merkt sich die Wahl** im Profil, pro Programm (unter dem Namen, der im Kanal
steht). Es leitet das Programm zurück auf diesen Kanal:

- wenn es später erneut abspielt,
- wenn es weitere Streams öffnet,
- nach einem Neustart von JAMMeeter, auch wenn das Programm schon vorher lief.

Das gilt auch, wenn das Programm selbst ein anderes Ausgabegerät verlangt. Wird ein Programm
woanders gebraucht, einfach wieder auf einen anderen Kanal ziehen. Wird ein Kanal entfernt,
vergisst JAMMeeter die Programme, die dorthin gehörten.

Verschieben in pavucontrol merkt sich JAMMeeter **nicht**. Ein später neu gestarteter Stream
landet dann wieder auf dem gemerkten Kanal.

### Gruppen aufklappen: einzelne Streams

Ein **Rechtsklick** auf ein Programm mit mehreren Streams klappt die Gruppe auf („▾ Firefox (3)“),
ein weiterer klappt sie zu. Darunter steht jeder Stream eingerückt mit seinem **Titel**, so wie
das Programm ihn meldet (bei Firefox der Titel des Tabs bzw. der Seite; ändert er sich, folgt die
Anzeige). Meldet ein Stream keinen Titel, steht dort „Stream <Nummer>“.

- Jeder Stream hat seinen **eigenen Lautstärkeregler**. Der Regler der Gruppe stellt weiterhin
  alle Streams gleich ein und zeigt den **lautesten** Stream.
- Einen Stream am Titel **auf einen anderen Kanal ziehen** verschiebt nur ihn. Der Kanal des
  Programms bleibt; neue Tabs landen weiter dort. Wie der verschobene Tab nach Neuladen oder
  Seitenwechsel wiedererkannt wird, steht im nächsten Abschnitt.
- Den Namen der Gruppe zu ziehen verschiebt wie bisher das ganze Programm und merkt es sich.

### Wie JAMMeeter Programme und Tabs wiedererkennt

**Ganze Programme** erkennt JAMMeeter an ihrem Namen (`application.name`, z. B. „Firefox“).
Diese Zuordnung steht im Profil und gilt dauerhaft (siehe oben).

**Einzelne Tabs oder Fenster** lassen sich nicht so sicher erkennen. Ein Browser meldet jeden
Tab als eigenen Stream, aber ohne Kennung für Tab oder Fenster. In
`pactl list sink-inputs` unterscheiden sich die Streams von Firefox nur in:

| Eintrag         | Bedeutung                                | Taugt zum Wiedererkennen?                                                                                                                       |
| --------------- | ---------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `media.name`    | Titel der Seite bzw. des Videos          | nur solange der Titel gleich bleibt                                                                                                             |
| `object.id`     | Nummer des Streams in PipeWire           | nein: frei gewordene Nummern werden sofort neu vergeben; ein neuer Stream bekommt oft die alte Nummer, auch wenn er zu einem anderen Tab gehört |
| `object.serial` | fortlaufende Nummer, nie wiederverwendet | zeigt, ob es ein **neuer** Stream ist, aber nicht, zu welchem Tab er gehört                                                                     |
| `pulse.corked`  | Wiedergabe pausiert                      | nein                                                                                                                                            |

`client.id` und `application.process.id` sind für **alle** Tabs gleich: Firefox spricht mit
einer einzigen Verbindung (einem „Client“) für alle Tabs mit PipeWire.

**Wann ein neuer Stream entsteht:** Beim **Neuladen** und beim **Wechsel auf eine andere Seite**
beendet der Browser den Stream und öffnet einen neuen (neue `object.serial`). Beim **Pausieren**
bleibt er bestehen. Beim **nächsten Video** in einer YouTube-Liste ändert sich vermutlich nur
der Titel desselben Streams; prüfen lässt sich das an einer gleichbleibenden `object.serial`.

**So folgt die Zuordnung einem verschobenen Tab:**

1. Solange sein Stream läuft, bleibt er auf dem Kanal, auch wenn sich der Titel ändert.
2. Endet der Stream, übernimmt ein neuer Stream **desselben Programms** den Kanal, wenn er
   - **denselben Titel** hat, den der verschobene Stream zuletzt hatte (Neuladen; auch wenn das
     Video erst viel später startet), oder sonst
   - **innerhalb von 10 s** nach dem Ende startet (andere Seite im selben Tab, die gleich
     abspielt).
3. Ein neuer Stream, auf den beides nicht zutrifft, geht zum Kanal des Programms.

**Grenzen:**

- Startet in diesen 10 s ein **anderer** Tab desselben Programms, landet er auf dem Kanal des
  verschobenen Tabs.
- Haben zwei Tabs denselben Titel (z. B. dasselbe Video), kann der falsche übernommen werden.
- Eine neue Seite, auf der man erst nach mehr als 10 s auf Abspielen drückt und die einen
  anderen Titel hat, landet wieder beim Programm. Dann den Tab einfach erneut ziehen.
- Die Zuordnung einzelner Tabs wird **im Profil gespeichert**, mit Programmname und dem
  letzten **Seitentitel** (er steht also in der Profildatei unter `~/.config/jammeeter/`).
  Nach einem Neustart von JAMMeeter, von Firefox oder des Rechners kommt ein Tab mit diesem
  Titel wieder auf seinen Kanal. Nach einem Neustart zählt **nur der Titel**: Die 10-s-Regel gilt
  erst wieder für Tabs, die in dieser Sitzung verschoben wurden oder ihre Regel übernommen
  haben.
- Gemerkt werden höchstens 32 Tabs; danach fallen die ältesten weg. Tabs ohne Titel werden nicht
  gespeichert. Jedes Profil hat seine eigenen Zuordnungen.
- Aufgehoben wird sie, wenn man den Tab auf den Kanal des Programms zurückzieht, die ganze
  Gruppe verschiebt, das Profil wechselt oder den Kanal entfernt.

**Selbst nachsehen:** `pactl list sink-inputs` im Terminal zeigt alle Streams mit diesen
Einträgen. Vor und nach dem Neuladen eines Tabs aufgerufen, sieht man an `object.serial`, ob
ein neuer Stream entstanden ist.

## Ausgänge synchronisieren (SYNC)

Spielt ein virtueller Kanal auf zwei Geräte gleichzeitig (z. B. A1 = Lautsprecher, A2 =
Bluetooth-Box), kommt der Ton auf dem langsameren Gerät später an – bei Bluetooth oft
200–300 ms. **SYNC** (unter M/S im Kanal) gleicht das aus: Der Ton auf dem schnelleren Ausgang
wird so lange verzögert, bis beide gleichzeitig klingen.

- SYNC verzögert **nur diesen Kanal**. Kanäle ohne SYNC werden nie verzögert.
- Es zählen nur die A-Ausgänge, auf die der Kanal gerade geht. Für die Gerätelatenz werden
  B-Busse (virtuelle Mikrofone) nicht verzögert.
- **Latenz eigener Plugins:** Plugins mit Vorausschau (Limiter, manche Rauschunterdrücker)
  verzögern ihren Kanal um einige Millisekunden. Teilen sich Kanäle einen Ausgang (auch einen B-Bus),
  wartet ein Kanal mit SYNC dort auf den langsameren: Läuft z. B. am Mikrofon eine
  Rauschunterdrückung mit 10 ms und spielen Mikrofon und Spiel auf B1, kommt das Spiel mit SYNC
  auf B1 10 ms später, also gleichzeitig mit der Stimme. Der Kanal mit dem Plugin braucht dafür
  selbst kein SYNC (Hardware-Kanäle haben keins). Unter SYNC steht dann z. B. „B1 +10“.
  Die Latenz zeigt das FX-Fenster pro Plugin und für die ganze Kette; sie folgt den Einstellungen
  (z. B. Lookahead) automatisch und zählt nicht, solange das Plugin aus oder die Kette im Bypass
  ist.
- Unter dem eingeschalteten SYNC steht, **was gerade verzögert wird**, z. B. „A1 +243“ = der Ton
  dieses Kanals kommt auf A1 243 ms später. „±0“ = nichts wird verzögert (der Kanal geht nur auf
  einen A-Ausgang, oder beide Geräte melden die gleiche Latenz).
- In jedem A-Bus steht unter der Lautstärke links die **Latenz, die das Gerät meldet** (z. B.
  „21 ms“ für Lautsprecher, „264 ms“ für eine Bluetooth-Box; „– ms“ = keine Angabe). SYNC gleicht
  diese Unterschiede automatisch aus.
- Rechts daneben steht das Feld **[ 0 ] ms**: eine **zusätzliche Verzögerung dieses Ausgangs**
  für alle Kanäle mit SYNC. Sie **wirkt sofort beim Tippen**, Enter ist nicht nötig.
  Bereich −500 … 1500 ms.
- Denselben Wert stellt der Drehregler **DELAY** neben **LIM** ein (nur A-Busse). **0 steht oben
  in der Mitte**, nach rechts positiv (grüner Bogen), nach links negativ (roter Bogen). Um 0 ist
  er fein (wenige ms pro Mausbewegung), zu den Enden hin grob. Bedienung wie bei den anderen
  Reglern: ziehen (hoch/runter), Mausrad, Pfeiltasten (mit Umschalt feiner), **Doppelklick = 0**.
  Beim Überfahren zeigt er den Wert („+34 ms“). Feld und Regler zeigen immer denselben Wert.
- Unter SYNC steht die **gesamte** Verzögerung: automatischer Ausgleich + Zusatz. Beispiel
  Lautsprecher 21 ms, Box 264 ms, Zusatz bei A1 = 30 → „A1 +273“ (243 + 30).
- **Feinjustage nach Gehör:** Kommen die Lautsprecher (A1) trotz SYNC noch **zu früh**, bei A1
  z. B. `30` eintragen. Kommen sie **zu spät**, bei A1 einen negativen Wert eintragen
  (z. B. `-20`) oder bei A2 einen positiven. Ohne SYNC wirkt das Feld nicht.
- Der Ausgleich folgt automatisch, wenn sich die gemeldete Latenz ändert (anderes Gerät, anderer
  Bluetooth-Codec, andere Puffergröße).
- Zum Einstellen nach Gehör: etwas mit klarem Anschlag abspielen (Klatschen, Metronom) und die
  Zusatz-Verzögerung in 10–20-ms-Schritten ändern, bis kein Echo mehr zu hören ist.
- Hinweis: Durch die Verzögerung kommt der Ton dieses Kanals auf dem schnelleren Gerät später
  als vorher. Bei Videos kann das Bild dann dem Ton etwas vorauslaufen.

## Eingangskanal im Überblick

```
┌───────────────────────┐
│ System             ×  │ ◄ Name, × = Kanal entfernen
│ [lm.strip.1 ] [Stereo]│ ◄ Gerät (nur bei Hardware-Eingängen wählbar), Kanalformat
│                       │
│ ▌▌ 12 ┃       [A1]    │
│ ▌▌  6 ┃       [A2]    │ ◄ Ausgänge, auf die der Kanal geht
│ ▌▌  0─╂─      [B1]    │
│ ▌▌  6 ┃       [B2]    │
│ ▌▌ 12 ┃       [M ]    │ ◄ Stumm (Mute)
│ ▌▌ 20 ┃       [S ]    │ ◄ Solo
│ ▌▌ …  ┃               │
│  ▲  ▲  ▲              │
│  │  │  └ Lautstärkeregler (Fader)
│  │  └ Skala
│  └ Pegelanzeige
│        0.0            │ ◄ eingestellte Lautstärke in dB
│ ───────────────────── │
│ [EQ]  [DYN]  [FX]     │ ◄ Klangregelung / Dynamik / eigene Plugins
│    (◠)      (◠)       │
│   GATE     COMP       │ ◄ Rauschsperre / Kompressor
│ ┌───────────────────┐ │
│ │         •         │ │ ◄ Klangfarbe (Color-Pad)
│ └───────────────────┘ │
│        FARBE          │
└───────────────────────┘
```

Die Pegelanzeige ist im Kapitel [Pegelanzeige](Pegelanzeige.md) beschrieben.

Das Bild zeigt das Standard-Theme. Andere [Themes](Themes.md) zeichnen dieselben Elemente anders,
bedient werden sie immer gleich:

- **Fader:** schmale Kappe, Pille, runder Knopf auf breiter Bahn oder eine bis zum Wert gefüllte
  breite Bahn, deren obere Rundung der Knopf ist; beim runden Knopf steht der dB-Wert im Knopf
  statt darunter.
- **Skala:** Ohne Skala wird der Fader entsprechend breiter.
- **Drehregler:** Bogen, waagerechter Balken oder Ring mit Punkt.
- **Ausgangsknöpfe:** wahlweise mit Dreieck davor (▶ A1).
- **Breite:** Kanäle und Busse können breiter oder schmaler sein.

## Gerät

- **Hardware-Eingang**: In der Auswahlliste das Eingangsgerät wählen (z. B. das Mikrofon).
- **Virtueller Kanal**: Das Feld ist ausgegraut und zeigt den internen Namen (`lm.strip.1` …).
  Welche Programme hier ankommen, stellt man im Programm oder in den Audioeinstellungen des
  Systems ein, indem man „JAM System“, „JAM Music“ … als Ausgabegerät wählt.
- **Gerät ausgeschaltet oder abgesteckt** (z. B. eine Bluetooth-Box): Das Feld zeigt weiter den
  zuletzt bekannten Namen („JBL Grip“), aber **grau**. Ein Hinweis beim Darüberfahren sagt „Nicht
  verbunden“. Die Zuordnung bleibt: Ist das Gerät wieder da, spielt JAMMeeter wieder darauf.
  Gilt genauso für die Ausgabegeräte von A1 und A2. Der Name wird im Profil gespeichert. Dafür
  muss das Gerät einmal verbunden gewesen sein, während JAMMeeter lief.
- **Andere Programme** stehen nach den Geräten als „Programm: …“ in der Liste, z. B. ein
  Plugin-Host wie Carla. Ein Hardware-Kanal kann seinen Ton von dort holen, ein A-Bus dorthin
  spielen. Siehe „[Effekte in einem anderen Programm](#effekte-in-einem-anderen-programm-senden-und-zurückholen)“.

## Kanalformat und Surround

Rechts neben der Geräteauswahl steht bei jedem Kanal und jedem Ausgang das **Kanalformat**:
wie viele Kanäle das Signal hat und welche Lautsprecher sie sind. Standard ist **Stereo**;
bestehende Profile ändern sich nicht.

| Format | Kanäle | Lautsprecher                                |
| ------ | ------ | ------------------------------------------- |
| Mono   | 1      | Mono                                        |
| Stereo | 2      | vorn links/rechts (FL FR)                   |
| 2.1    | 3      | FL FR + Subwoofer (LFE)                     |
| 4.0    | 4      | FL FR + hinten links/rechts (RL RR)         |
| 4.1    | 5      | FL FR LFE RL RR                             |
| 5.1    | 6      | FL FR + Center (FC) + LFE + RL RR           |
| 5.1S   | 6      | wie 5.1, aber seitlich (SL SR) statt hinten |
| 7.1    | 8      | FL FR FC LFE RL RR SL SR                    |
| 7.2    | 9      | wie 7.1 + zweiter Subwoofer                 |

- **Klick auf das Format** öffnet die Liste.
- **Auto** (nur Hardware-Eingänge und A-Busse): Das Format folgt dem Gerät. Der Knopf zeigt
  dann z. B. **A 5.1**. Wechselt man das Gerät, passt sich das Format von selbst an, z. B. von
  5.1 auf Stereo für Kopfhörer. Eine Surround-Soundkarte liefert 5.1 meist erst, wenn in den
  Audioeinstellungen des Systems ihr Profil auf „Surround 5.1“ (bzw. 4.1, 7.1 …) steht; sonst
  meldet sie sich als Stereo.
- **Farben**: Formate mit mehr als zwei Kanälen stehen in Amber. **Rot** heißt: Das feste
  Format passt nicht zum Gerät (z. B. Stereo an einer 5.1-Karte). Kanäle ohne Gegenstück bleiben
  dann unverbunden; der Hinweis beim Darüberfahren nennt das Format des Geräts. Abhilfe:
  Auto wählen.
- **Virtueller Kanal** (System, Music …): Das Format bestimmt das Ausgabegerät, das Programme
  sehen. Mit 5.1 erscheint „JAM System“ als 5.1-Gerät, und Spiele oder Videoplayer geben echtes
  5.1 aus. Beim Umschalten wird das Gerät neu angelegt; der Ton setzt kurz aus, laufende
  Programme werden danach automatisch wieder auf den Kanal gelegt.
- **B-Busse**: Das Format bestimmt das virtuelle Mikrofon (Standard Stereo; OBS z. B. kann 5.1
  aufnehmen).
- **Zusammenmischen**: Ein Kanal mit mehr Kanälen als der Ausgang wird heruntergemischt (5.1 →
  Kopfhörer: Center und hintere Kanäle anteilig nach vorn, nach ITU-R BS.775). Ein Kanal mit
  weniger Kanälen landet nur auf seinen eigenen Lautsprechern – Stereo also vorn links/rechts –,
  außer der Ausgang hat **UPMIX** eingeschaltet (siehe [Upmix-Fenster](#upmix-fenster)).
- Eigene Plugins (FX) bearbeiten bei Surround-Kanälen nur vorn links/rechts; die übrigen Kanäle
  laufen unbearbeitet, aber gleich verzögert, durch.

## Lautstärkeregler (Fader)

| Aktion                  | Wirkung                                |
| ----------------------- | -------------------------------------- |
| Ziehen                  | Lautstärke einstellen (−72 bis +12 dB) |
| Mausrad über dem Regler | in Schritten von 0,5 dB                |
| Doppelklick             | zurück auf 0 dB                        |
| Rechtsklick             | zurück auf 0 dB                        |

0 dB bedeutet: unverändert. Darüber wird das Signal lauter, darunter leiser. Die Zahl unter dem
Regler zeigt den eingestellten Wert. In Themes mit rundem Fader-Knopf (z. B. Voicemeeter Style)
steht der Wert im Knopf, die Zeile darunter bleibt leer.

## Ausgänge A1, A2, B1, B2 …

Die Knöpfe rechts neben dem Regler (einer pro Bus) legen fest, **wohin der Kanal geht**. Jeder Knopf
schaltet einen Ausgang an oder aus; ein Kanal kann auf beliebig viele Ausgänge gleichzeitig gehen.
Ein leuchtender Knopf bedeutet: Der Kanal ist auf diesem Ausgang zu hören.

Beispiel: Musik soll auf Lautsprecher und Kopfhörer, aber nicht in den Stream → bei „Music“
A1 und A2 an, B1 aus.

## Stumm (M) und Solo (S)

- **M** schaltet den Kanal stumm.
- **S** (Solo) schaltet alle **anderen** Kanäle stumm, solange er aktiv ist. Sind mehrere Kanäle
  auf Solo, sind genau diese zu hören. Praktisch, um schnell nur einen Kanal abzuhören.
- Solo wird beim Beenden nicht gespeichert; nach einem Neustart ist es aus.

## EQ, DYN und FX

| Knopf   | Linksklick                                                          | Rechtsklick                                                        |
| ------- | ------------------------------------------------------------------- | ------------------------------------------------------------------ |
| **EQ**  | Klangregelung des Kanals an/aus                                     | Einstellungsfenster der Klangregelung öffnen                       |
| **DYN** | Rauschsperre und Kompressor gemeinsam an/aus                        | Einstellungsfenster der Dynamik öffnen                             |
| **FX**  | eigene Plugins des Kanals überbrücken (Bypass) / wieder einschalten | FX-Fenster öffnen (siehe [FX-Fenster](#fx-fenster-eigene-plugins)) |

**FX** leuchtet, wenn der Kanal eigene Plugins hat und sie nicht überbrückt sind.

Ein Knopf leuchtet, wenn die Funktion eingeschaltet ist. **DYN** leuchtet, sobald Rauschsperre
_oder_ Kompressor an ist; ein Linksklick schaltet dann beide aus, sonst beide ein. Einzeln
schaltet man sie über die Beschriftung unter dem jeweiligen Drehregler (siehe unten).

## Drehregler GATE und COMP

- **GATE (Rauschsperre)**: Alles, was leiser als die eingestellte Schwelle ist, wird
  unterdrückt – z. B. Rauschen oder Tastaturgeklapper zwischen gesprochenen Sätzen.
  Bereich −70 bis 0 dB, Standard −40 dB.
- **COMP (Kompressor)**: Alles, was lauter als die Schwelle ist, wird abgeschwächt. Laute und
  leise Stellen liegen dadurch näher beieinander. Bereich −60 bis 0 dB, Standard −18 dB.

| Aktion                                   | Wirkung                                                                 |
| ---------------------------------------- | ----------------------------------------------------------------------- |
| Maus über den Regler                     | Beschriftung zeigt statt des Namens den aktuellen Wert (z. B. −40.0 dB) |
| Nach oben/unten ziehen                   | Schwelle einstellen                                                     |
| Mausrad über dem Regler                  | in kleinen Schritten                                                    |
| Pfeil hoch/runter (Maus über dem Regler) | in kleinen Schritten, mit Umschalt-Taste sehr fein                      |
| Doppelklick                              | zurück auf den Standardwert                                             |
| Klick auf die Beschriftung GATE/COMP     | Funktion einzeln an/aus                                                 |

Ist die Funktion aus, ist der Regler grau; ist sie an, ist er farbig. Je nach Theme ist der Regler
ein Bogen, ein waagerechter Balken oder ein Ring mit Punkt; die Bedienung ist dieselbe.

## Klangfarbe (Color-Pad)

Das Feld unten im Kanal ist eine schnelle Klangregelung für Stimmen. Den Punkt mit der Maus an die
gewünschte Stelle ziehen:

```
          präsent
             ▲
             │
 dunkel ◄────┼────► hell
             │
             ▼
           weich
```

- **Links/rechts**: dunkler ↔ heller (Tiefen und Höhen werden gegeneinander gekippt,
  bis ±10 dB).
- **Oben**: präsenter, die Stimme setzt sich besser durch (Anhebung um 3 kHz bis +10 dB,
  gleichzeitig weniger „Dröhnen“ um 400 Hz).
- **Unten**: weicher, wärmer (umgekehrt).
- **Rechtsklick** auf das Feld: zurück in die Mitte (neutral).

Bewegen des Punktes schaltet die Klangregelung (EQ) des Kanals automatisch ein. Das Color-Pad und
das EQ-Fenster arbeiten unabhängig voneinander: Einstellungen im einen verändern das andere nicht.

## EQ-Fenster

![JAMMeeter](../../docs/screenshot-eq.png)

Öffnen mit **Rechtsklick auf EQ**. Das Fenster zeigt die Frequenzkurve des Kanals mit elf
Punkten, ab Werk verteilt von 32 Hz bis 16 kHz: ganz unten Tiefen (100 Hz, „LOW“), ganz oben
Höhen (8 kHz, „HIGH“), dazwischen neun Glocken („PEAK“). Alle stehen zunächst auf 0 dB.

Über der Kurve wählt **PRESET** eine fertige Klangeinstellung: Normal (flach), Classical,
Dance, Heavy Metal, Hip Hop, Jazz, Pop, Rock, Acoustic, Vocal Boost, Bass Boost, Treble Boost,
R&B, Reggae, Country, K-Pop. Ein Preset setzt alle elf Bänder auf seine Werksfrequenzen und
Pegel und schaltet den EQ ein. Preamp und Color-Pad bleiben, wie sie sind. Sobald man selbst
etwas ändert (Punkt ziehen, Güte, Doppelklick), zeigt das Feld **Manual**. Stellt man die Werte
eines Presets wieder genau her, erscheint wieder dessen Name. Normal entspricht RESET, lässt
aber den Preamp stehen.

Hinter der Kurve läuft eine **Live-Analyse** dessen, was gerade über den Kanal spielt:

- **grau**: das Signal **vor** dem EQ;
- **grün**: das Signal **nach** dem EQ, also das, was der Kanal ausgibt.

So sieht man direkt, was eine Einstellung bewirkt. Die Skala der Analyse steht rechts am Rand
(−20 / −40 / −60 dBFS; oben = Vollaussteuerung). Die Analyse läuft nur, solange das Fenster
offen ist.

| Aktion                         | Wirkung                                                                         |
| ------------------------------ | ------------------------------------------------------------------------------- |
| Punkt ziehen                   | links/rechts: Frequenz, hoch/runter: Anhebung oder Absenkung (±18 dB)           |
| Mausrad über einem Punkt       | Bandbreite (Q): schmaler oder breiter                                           |
| Doppelklick auf einen Punkt    | dieses Band auf 0 dB                                                            |
| Feld unter der Kurve anklicken | Band auswählen; rechts unten stehen Art, Frequenz, Verstärkung und Q            |
| PREAMP                         | Pegel vor dem EQ, −24 bis +12 dB; Strg+Klick setzt ihn auf 0                    |
| RESET                          | alle elf Bänder und den Preamp zurücksetzen (an/aus bleibt unverändert)         |
| ON/OFF                         | Klangregelung an/aus (wie Linksklick auf EQ); aus = auch der Preamp wirkt nicht |
| × oder Esc                     | Fenster schließen                                                               |

Die Punkte dürfen sich überholen; die Felder unter der Kurve ordnen sich immer nach Frequenz.
Die Felder zeigen „+“ vor Anhebungen, unveränderte Bänder bleiben grau.

## DYN-Fenster

![JAMMeeter](../../docs/screenshot-dyn.png)

Öffnen mit **Rechtsklick auf DYN**. Oben die Preset-Auswahl, darunter der Kompressor
(„Kompressor“) und die Rauschsperre („Gate“) – jeweils mit Überschrift, links eine eigene Kennlinie (Eingangspegel → Ausgangspegel dieser Stufe), rechts daneben ihre Regler.
Gleiche Regler (THRESH, ATTACK, RELEASE) stehen genau untereinander. Im Kanal kommt zuerst die
Rauschsperre, dann der Kompressor: die Kennlinie des Kompressors bekommt also das Signal, das die
Rauschsperre durchgelassen hat.

**Presets:** Das Dropdown **PRESET** stellt Gate und Kompressor auf einmal ein – Werte und an/aus:

| Preset      | Gate                     | Kompressor           | gedacht für                         |
| ----------- | ------------------------ | -------------------- | ----------------------------------- |
| Normal      | aus                      | aus                  | Werkseinstellung, keine Dynamik     |
| Voice       | −45 dB                   | −20 dB, 3:1, +4 dB   | Sprache allgemein                   |
| Podcast     | −50 dB                   | −18 dB, 4:1, +6 dB   | gleichmäßig laute Sprache           |
| Streaming   | −40 dB                   | −22 dB, 4:1, +6 dB   | Mikrofon im Stream                  |
| Gaming Chat | −38 dB                   | −20 dB, 3:1, +4 dB   | Headset, Tastatur/Lüfter ausblenden |
| Vocals      | aus                      | −16 dB, 3:1, +3 dB   | Gesang                              |
| Noise Gate  | −35 dB, Absenkung −60 dB | aus                  | nur Rauschen ausblenden             |
| Gentle      | aus                      | −24 dB, 2:1, +2 dB   | leichte Verdichtung                 |
| Broadcast   | −45 dB                   | −28 dB, 8:1, +8 dB   | Radio-Stimme, stark verdichtet      |
| Music       | aus                      | −20 dB, 2,5:1, +2 dB | Musik                               |
| Brickwall   | aus                      | −6 dB, 20:1          | Spitzen hart begrenzen              |

Sobald ein Regler verändert oder eine Stufe ein-/ausgeschaltet wird und die Einstellung zu keinem
Preset mehr passt, zeigt das Dropdown **Manual**.

**Live-Analyse:** Hinter jeder Kennlinie läuft der Pegel der letzten etwa 5 Sekunden von rechts
nach links durch – grau („ein“) der Pegel _vor_ dieser Stufe, grün („aus“) _danach_. Wo grau über
grün herausragt, schwächt diese Stufe gerade ab. Der **grüne Punkt** („jetzt“) zeigt, wo das
Signal im Moment auf der Kennlinie arbeitet; darunter rechts stehen die beiden Werte
(„−12.0 → −15.3 dB“), bei Stille „kein Signal“. Die Analyse läuft nur, solange das Fenster offen
ist.

**Kompressor (COMP)** – fünf Regler in einer Reihe:

| Regler                     | Bedeutung                                                      | Standard |
| -------------------------- | -------------------------------------------------------------- | -------- |
| THRESH (Schwelle)          | ab welchem Pegel abgeschwächt wird                             | −18.0 dB |
| RATIO (Verhältnis)         | wie stark: bei 4:1 wird aus 4 dB Überschreitung nur noch 1 dB  | 4.0:1    |
| MAKEUP (Aufholverstärkung) | gleicht den Lautstärkeverlust durch das Abschwächen wieder aus | 0.0 dB   |
| ATTACK (Ansprechzeit)      | wie schnell der Kompressor eingreift                           | 20 ms    |
| RELEASE (Rücklaufzeit)     | wie schnell er wieder loslässt                                 | 100 ms   |

In der Kennlinie des Kompressors lässt sich direkt ziehen: der **Knickpunkt** (Kreis) verschiebt
Schwelle und Aufholverstärkung, die **Linie rechts vom Knick** ändert das Verhältnis. Doppelklick
in diese Kennlinie setzt die Kompressor-Werte zurück (an/aus bleibt unverändert).

**Rauschsperre (GATE)** – fünf Regler:

| Regler                 | Bedeutung                                                                        | Standard |
| ---------------------- | -------------------------------------------------------------------------------- | -------- |
| THRESH (Schwelle)      | unterhalb davon wird das Signal unterdrückt                                      | −40.0 dB |
| RANGE (Absenkung)      | wie weit die geschlossene Rauschsperre absenkt; ganz links (−∞) = völlige Stille | −24 dB   |
| ATTACK (Ansprechzeit)  | wie schnell sie öffnet, wenn das Signal lauter wird                              | 20 ms    |
| RELEASE (Rücklaufzeit) | wie schnell sie wieder schließt                                                  | 100 ms   |
| HOLD (Haltezeit)       | wie lange sie mindestens offen bleibt, nachdem das Signal leiser wurde           | 50 ms    |

Die Rauschsperre öffnet an der Schwelle und schließt erst 3 dB darunter wieder (nach Ablauf
der Haltezeit). So flattert sie nicht, wenn das Signal knapp um die Schwelle liegt.

In der Kennlinie der Rauschsperre fällt die Linie unterhalb der Schwelle um den RANGE-Wert ab –
so weit senkt die geschlossene Rauschsperre ab. Das **Quadrat** an der Schwelle lässt sich waagerecht
ziehen; Doppelklick in diese Kennlinie setzt die Rauschsperre zurück. Eingeschaltete Kennlinien
sind orange, ausgeschaltete grau.

Unter jedem Regler steht sein Name; fährt man mit der Maus darüber, erscheint dort der aktuelle
Wert. Bedienung wie bei den Drehreglern im Kanal (ziehen, Mausrad, Doppelklick = Standardwert).
**ON/OFF** schaltet Kompressor bzw. Rauschsperre einzeln – der zugehörige Regler im Kanal wird
dabei grau bzw. farbig. **RESET** setzt nur die Werte zurück; ob die Funktion an oder aus ist,
bleibt unverändert. **×** (oben rechts) oder **Esc** schließt das Fenster.

## FX-Fenster (eigene Plugins)

Rechtsklick auf **FX** öffnet das Fenster. Hier hängt man installierte **LV2- oder
CLAP-Effekte** in den Kanal, z. B. Hall, Delay, Rauschunterdrückung oder einen weiteren EQ. Sie
laufen **vor dem Lautstärkeregler**, anfangs nach dem EQ, die Pegelanzeige des Kanals zeigt also
schon ihr Ergebnis. JAMMeeter bringt selbst keine solchen Plugins mit. Eine große Auswahl liefert z. B.
das Paket `lsp-plugins-lv2`. Beide Formate funktionieren im Kanal gleich; welche geladen werden,
stellt man unter **⚙ → Plugins** ein (LV2 ist an, CLAP aus, bis man es dort einschaltet, siehe
[Titelleiste](Titelleiste.md#plugins)).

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
- **AKTIV/BYPASS** (oben rechts) überbrückt die ganze Kette, wie ein Linksklick auf **FX**.
- **×** oder **Esc** schließt das Fenster.

Kette und Reglerwerte werden im Profil gespeichert. Fehlt ein Plugin beim nächsten Start (z. B.
deinstalliert), steht es grau mit „(fehlt)“ in der Kette und lässt den Ton unverändert durch.
Genauso geht es Plugins eines ausgeschalteten Formats; sie sind mit „(CLAP aus)“ bzw.
„(LV2 aus)“ markiert und laufen wieder, sobald das Format eingeschaltet ist.
Liefert ein Plugin ungültige Werte, schaltet JAMMeeter es aus und zeigt oben im Fenster einen
Hinweis.

**Schutz vor fehlerhaften Plugins:**

- Neben jedem eingeschalteten Plugin steht seine **Last**: wie viel Rechenzeit es im Verhältnis
  zur Dauer des Tons braucht (LSP-Effekte meist unter 1 %). Über 50 % wird die Zahl rot.
- Braucht ein Plugin etwa eine halbe Sekunde lang ständig mehr als die Hälfte der Zeit, schaltet
  JAMMeeter es aus, bevor der Ton auf allen Kanälen aussetzt, und meldet das im FX-Fenster.
- Stürzt JAMMeeter ab, während eigene Plugins geladen sind, startet es beim nächsten Mal mit
  **allen eigenen Plugins ausgeschaltet** und zeigt oben einen roten Hinweis. Die Plugins
  werden dann erst geladen, wenn man sie im FX-Fenster einzeln wieder einschaltet. So lässt sich
  herausfinden, welches den Absturz verursacht. **OK** blendet den Hinweis aus.
- Normales Beenden (Fenster schließen, Abmelden, Strg+C im Terminal) zählt nicht als Absturz.

Die Latenz eines Plugins steht neben seinem Namen („Latenz 5,0 ms“), die der ganzen Kette oben
im Fenster. SYNC gleicht sie zwischen Kanälen aus (siehe „Ausgänge synchronisieren“).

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

## Effekte in einem anderen Programm (senden und zurückholen)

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

## Ausgänge (Busse)

```
┌───────────────────────┐
│ A1 Speakers           │ ◄ Kennung und Name
│ [ Arctis Nova ▾][A5.1]│ ◄ Zielgerät (nur A-Busse), Kanalformat
│ ▌▌ Skala  Fader       │
│        0.0            │
│ 21 ms      [  0 ] ms  │ ◄ Gerätelatenz, Zusatz-Verzögerung (nur A-Busse)
│ ───────────────────── │
│   (◠)        (◠)      │
│   LIM       DELAY     │ ◄ Begrenzer, Verzögerung (DELAY nur A-Busse)
│ [UPMIX] [NET] [M    ] │ ◄ Upmix, Netzwerk (nur mit VBAN-Sender), Stumm
└───────────────────────┘
```

- **Zielgerät** (A-Busse): auf welches Gerät der Ausgang spielt. „none“ = kein Gerät.
  B-Busse zeigen „virtuelle Quelle“: Sie sind virtuelle Mikrofone und haben kein Zielgerät.
- **Fader**: Gesamtlautstärke des Ausgangs, Bedienung wie beim Eingangskanal.
- **LIM (Begrenzer)**: Verhindert, dass der Ausgang die eingestellte Obergrenze überschreitet –
  Schutz vor Übersteuerung. Leisere Signale bleiben unverändert; der Begrenzer hebt nichts an. Bereich −12 bis 0 dB, Standard −1 dB. Maus über den Regler zeigt den
  Wert, Klick auf die Beschriftung LIM schaltet den Begrenzer an/aus.
- **Latenzzeile und DELAY** (A-Busse): links die Latenz des Geräts, rechts und am Regler DELAY
  eine zusätzliche Verzögerung des Ausgangs, siehe
  [Ausgänge synchronisieren (SYNC)](#ausgänge-synchronisieren-sync).
- **NET** (nur Busse mit VBAN-Sender): Klick schaltet das Senden an/aus, Rechtsklick öffnet die
  Netzwerkseite, siehe [Netzwerk](Netzwerk.md#net-knopf-im-bus).
- **M**: Ausgang stumm. Ausgänge haben kein Solo.
- **UPMIX**: Klick schaltet den Upmix an/aus (leuchtet amber, wenn an), Rechtsklick öffnet das
  [Upmix-Fenster](#upmix-fenster). Wirkt nur, wenn der Ausgang ein Surround-Format hat.
- Pegelanzeige: zeigt das fertige Signal nach dem Begrenzer, bei Surround einen schmalen Balken
  pro Kanal.

## Upmix-Fenster

![JAMMeeter](../../docs/screenshot-upmix.png)

Upmix verteilt Stereo (und Mono) auf alle Lautsprecher eines Surround-Ausgangs, z. B. Musik auf
eine 5.1-Anlage. Ohne Upmix spielt Stereo nur vorn links/rechts. Kanäle, die selbst schon ein
Surround-Format haben, werden nie hochgemischt.

Öffnen: Rechtsklick auf **UPMIX** im Ausgang. Schließen: × oder Esc.

- **FORMAT**: Kanalformat des Ausgangs, wie der Knopf im Kopf (Auto zeigt das erkannte Format
  daneben). Ist der Ausgang Stereo, weist das Fenster darauf hin, dass Upmix erst mit einem
  Surround-Format wirkt.
- **METHODE**:

  | Methode     | Center                              | Subwoofer (LFE) | Surround                                                 |
  | ----------- | ----------------------------------- | --------------- | -------------------------------------------------------- |
  | **Aus**     | –                                   | –               | –                                                        |
  | **Kopie**   | –                                   | –               | Kopie von links/rechts                                   |
  | **Einfach** | (L+R)/2                             | Tiefen von L+R  | Kopie von links/rechts                                   |
  | **PSD**     | Gemeinsames von L und R, bis C-BAND | Tiefen von L+R  | Unterschied L−R, gedämpft über 7 kHz, um DELAY verzögert |

  **PSD** (passive Surround-Dekodierung) legt Stimmen und alles, was links und rechts gleich ist,
  in die Mitte, und Raum, Hall und Effekte nach hinten – am natürlichsten für Filme und
  Konzertaufnahmen. **Einfach** und **Kopie** klingen voller, aber weniger räumlich. Die
  Methoden entsprechen PipeWires `simple` und `psd`. Umschalten knackt nicht.

- **Regler** (Doppelklick = Standard; nicht benutzte Regler der gewählten Methode sind grau):

  | Regler | Wirkung                               | Bereich     | Standard |
  | ------ | ------------------------------------- | ----------- | -------- |
  | CENTER | Pegel des Centers                     | −24 … +6 dB | −3 dB    |
  | C-BAND | obere Grenze des Centers (PSD)        | 1 … 20 kHz  | 12 kHz   |
  | SURR   | Pegel der Surround-Kanäle             | −24 … +6 dB | −3 dB    |
  | DELAY  | Verzögerung der Surround-Kanäle (PSD) | 0 … 50 ms   | 12 ms    |
  | LFE    | Pegel des Subwoofers                  | −24 … +6 dB | 0 dB     |
  | LFE-HZ | Grenzfrequenz des Subwoofers          | 40 … 300 Hz | 150 Hz   |

- **RESET**: alle Regler auf Standard; Methode und LFE-Option bleiben.
- **Lautsprecherbild**: jeder Lautsprecher des Formats mit seinem aktuellen Pegel – je heller,
  desto lauter (Farben wie in der Pegelanzeige). So sieht man sofort, ob z. B. Center und
  hintere Lautsprecher etwas bekommen.
- **LFE beim Heruntermischen einmischen (−10 dB)**: Hat eine Quelle einen Subwoofer-Kanal und
  der Ausgang keinen (5.1-Spiel auf Kopfhörer), wird dieser normalerweise weggelassen, wie es
  die Norm vorsieht. Mit dem Haken kommt er leiser auf vorn links/rechts.
- Upmix kann lauter wirken als Stereo; der Begrenzer (LIM) fängt Spitzen ab.
- Klick auf **UPMIX** im Ausgang schaltet zwischen „Aus“ und der zuletzt benutzten Methode
  (anfangs **Einfach**). Die zuletzt benutzte Methode merkt sich JAMMeeter nur bis zum
  Beenden; der gewählte Zustand selbst wird im Profil gespeichert.

## Tastenkürzel

| Taste             | Wirkung                                                           |
| ----------------- | ----------------------------------------------------------------- |
| Esc               | offenes EQ-, DYN-, FX-, Upmix- oder Einstellungsfenster schließen |
| Pfeil hoch/runter | Drehregler unter dem Mauszeiger verstellen                        |
| Umschalt + Pfeil  | dasselbe, sehr fein                                               |
