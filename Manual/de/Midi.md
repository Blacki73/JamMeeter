<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# MIDI-Steuerung

[English](../Midi.md) | **Deutsch**

Fader, Drehregler, Tasten und Pads eines MIDI-Controllers können das Mischpult bewegen.
Verknüpft wird im **Lernmodus**: in JAMMeeter ein Bedienelement anklicken, am Gerät ein
Bedienelement bewegen, fertig. Jedes Gerät, das Control Changes (CC) oder Noten sendet, funktioniert;
für bestimmte Modelle ist nichts voreingestellt.

## Voraussetzungen

- Der Controller ist eingesteckt und erscheint in PipeWire. Das erledigt WirePlumber von selbst:
  Alle USB-MIDI-Geräte hängen an einem Knoten namens **Midi-Bridge**.
  `pw-link -o | grep Midi-Bridge` zeigt sie, z. B.
  `Midi-Bridge:Oxygen Pro 49: USB MIDI (capture)`.
- MIDI ist eingeschaltet. Ab Werk ist es **aus**: unter ⚙ → **MIDI** einschalten (Schalter oben
  rechts); erst dann erscheint der Knopf **MIDI** in der Titelleiste. Der Schalter gilt für
  **alle Profile**.
- JAMMeeter verbindet jeden MIDI-Port jedes Geräts selbst, auch wenn ein Gerät später eingesteckt
  wird. Ausgenommen sind „Midi Through“ (ein Echo anderer Programme, kein Gerät) und die eigenen
  Ports von JAMMeeter.

Die Verknüpfungen gehören zum **Profil**: Ein anderes Profil kann denselben Controller anders
belegen. MIDI wirkt auch, wenn das Fenster im Infobereich versteckt ist.

## Lernen

1. **MIDI** in der Titelleiste anklicken (nur sichtbar, wenn MIDI an ist). Der Knopf leuchtet.
   Jedes lernbare Bedienelement bekommt einen Rahmen, und Klicks verändern keine Werte mehr.
2. Ein Bedienelement im Mischpult anklicken, z. B. einen Fader. Sein Rahmen blinkt.
3. Am Gerät einen Fader oder Regler bewegen oder eine Taste bzw. ein Pad drücken. Das Element
   bekommt eine **Marke** mit der Nachricht, z. B. **CC 7**, und hört auf zu blinken.
4. Weitere Elemente genauso lernen, dann wieder **MIDI** anklicken oder **Esc** drücken.

Außerdem im Lernmodus:

- **Blinkendes Element nochmal anklicken:** Warten abbrechen. **Esc** tut dasselbe; ein zweites
  Esc beendet den Lernmodus.
- **Rechtsklick** auf ein Element mit Marke: entfernt seine Verknüpfungen.
- **Maus über eine Marke:** Nachricht, Gerät und Art jeder Verknüpfung des Elements.
- Das Loslassen einer Taste oder eines Pads (Note Off) lernt nichts; ein Druck oder ein bewegter
  Regler schon.

Die Marke nennt die Nachricht: **CC 7** = Control Change 7, **N 36** = Note 36. Ein anderer Kanal
als 1 steht hinter einem Schrägstrich: **N 36/10** = Note 36 auf MIDI-Kanal 10 (dort senden viele
Pads). Auf kleinen Knöpfen füllt die Marke den Knopf und lässt Leerzeichen weg (**N36/10**);
**+1** heißt: noch eine Verknüpfung auf demselben Element.

- Ein Bedienelement am Gerät bewegt genau ein Element im Mischpult: Wird derselbe Regler erneut
  gelernt, wandert die Verknüpfung zum neuen Element.
- Ein Element im Mischpult kann mehrere Bedienelemente am Gerät haben (z. B. einen Fader und ein
  Pad).

## Was sich lernen lässt

| Wo | Element | Am Gerät |
|---|---|---|
| Eingangskanal | Fader | Fader oder Regler |
| | A1 … B… (Routing), **M**, **S**, **SYNC** | Taste oder Pad |
| | **EQ**, **DYN** (Gate und Kompressor zusammen), **FX** (eigene Plugins, an = nicht überbrückt) | Taste oder Pad |
| | **GATE**, **COMP**: Drehknopf und Beschriftung zusammen = Schwelle | Regler |
| Bus | Fader | Fader oder Regler |
| | **M** | Taste oder Pad |
| | **LIM**: Drehknopf und Beschriftung zusammen = Schwelle (Obergrenze) | Regler |
| | **DELAY** (A-Busse) | Regler |

Mit einer älteren Version angelernte Verknüpfungen zum Ein-/Ausschalten von GATE, COMP oder LIM
wirken weiter; neu anlernen lassen sie sich nicht mehr.

Noch nicht: die Regler in den Fenstern EQ, DYN, FX und Upmix, Parameter eigener Plugins,
Profilwechsel.

## Arten

Fader und Regler wirken immer **absolut**: Die Stellung am Gerät (0–127) wird zum Wert. Ein Fader
folgt derselben Kurve wie der Fader am Bildschirm: ganz unten aus, knapp darüber −72 dB, ganz oben
+12 dB.

Tasten haben eine Art, wählbar unter ⚙ → **MIDI**:

| Art | Verhalten |
|---|---|
| **Umschalten** (Standard) | Jeder Druck schaltet an oder aus: eine Note oder ein CC, der über die Mitte (64) steigt. |
| **Solange gedrückt** | An, solange gehalten: Note an/aus bzw. CC ab 64 / unter 64. |
| **Absolut** | Folgt einem CC: ab 64 an, darunter aus (eine Note: wie „Solange gedrückt“). Für Schalter, die ihre Stellung senden. |

## Soft Takeover

Fader ohne Motor stehen meist woanders als der Wert im Mischpult, z. B. nach einem Profilwechsel.
Mit **Soft Takeover** (ab Werk an) springt das Mischpult beim ersten Anfassen nicht auf die
Stellung am Gerät. Der Regler übernimmt erst, wenn der Fader oder Regler am Gerät den aktuellen
Wert erreicht oder überquert; bis dahin ändert sich nichts. Ausgeschaltet springt der Wert sofort.

## Die Seite MIDI (⚙)

- **Schalter oben rechts:** MIDI an oder aus (ab Werk aus). Aus hört JAMMeeter auf kein Gerät;
  die Verknüpfungen bleiben erhalten.
- **GERÄTE:** die verbundenen Geräteports. Ein Gerät mit mehreren Ports steht mehrmals da, z. B.
  das Oxygen Pro 49 als „USB MIDI“, „MIDI DIN“, „Mackie/HUI“ und „Editor“.
- **Soft Takeover:** siehe oben; pro Profil.
- **VERKNÜPFUNGEN DIESES PROFILS:** eine Zeile pro Verknüpfung: Nachricht, Element (Kanal- oder
  Busname · Element), Gerät, Art, **×** entfernt sie.
  - **Gerät:** Eine Verknüpfung reagiert nur auf das Gerät, an dem sie gelernt wurde. Mit
    **Jedes Gerät** löst dieselbe Nachricht jedes Geräts sie aus. „Gerät nicht verbunden“ heißt:
    Das Gerät ist ausgesteckt; die Verknüpfung bleibt und wirkt wieder, sobald es zurück ist.
  - **Art:** nur bei Tasten, siehe oben.
  - **ALLE ENTFERNEN** fragt noch einmal nach und entfernt dann alle Verknüpfungen des Profils.

Ein roter Punkt am Reiter zeigt eine MIDI-Meldung an (z. B. wenn der Eingang nicht starten
konnte).

## Tipps

- **Das Gerät erscheint nicht:** `pw-link -o` nach `Midi-Bridge` durchsehen. Fehlt es dort, sieht
  WirePlumber das Gerät nicht; neu einstecken oder WirePlumber neu starten
  (`systemctl --user restart wireplumber`).
- **Mehrere Ports:** Controller senden Fader und Regler oft auf einem Port und die DAW-Steuerung
  (Mackie/HUI) auf einem anderen. Von welchem Port ein Element kam, zeigt nach dem Lernen die
  Geräte-Spalte unter ⚙ → MIDI. Hat ein Controller einen DAW-Modus, senden seine Bedienelemente
  dort womöglich andere Nachrichten.
- **Endlos-Drehregler (Encoder),** die relative Schritte statt einer Stellung senden, funktionieren
  noch nicht richtig. Viele Controller lassen sich in ihren eigenen Einstellungen auf absolute
  Werte umstellen.
- **Keine Rückmeldung ans Gerät:** LEDs, Motorfader und Displays des Controllers folgen dem
  Mischpult nicht.
