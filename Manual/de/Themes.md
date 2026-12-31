<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Themes (Farbschemata)

[English](../Themes.md) | **Deutsch**

Unter **⚙ → Themes** wählt man das Farbschema der ganzen App. Jede Kachel zeigt das Theme in
seinen eigenen Farben; ein Klick wechselt sofort. Die Wahl gilt für alle Profile und bleibt nach
einem Neustart erhalten (`~/.config/jammeeter/window.json`, Feld `theme`).

## Eingebaute Themes

| Theme            | Kennung            | Beschreibung                                                                                                                                                                                                          |
| ---------------- | ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Dark Amber       | `dark-amber`       | Standard: dunkel, Akzent Bernstein, Bedienung blau                                                                                                                                                                    |
| Dark Blue        | `dark-blue`        | dunkel, Akzent blau, Bedienung türkis                                                                                                                                                                                 |
| Graphite Green   | `graphite-green`   | neutrales Grau, Akzent grün, Bedienung sandfarben                                                                                                                                                                     |
| Light            | `light`            | hell, für helle Umgebungen                                                                                                                                                                                            |
| High Contrast    | `high-contrast`    | Schwarz/Weiß mit kräftigen Rändern, für schlechte Sicht                                                                                                                                                               |
| Starship Console | `starship-console` | Raumschiff-Konsole: dunkelgrauer Grund, farbige Rahmenbalken um Kanäle und Dialoge, Pillenknöpfe, Regler als Balken, Pegel als Blockkette, Reiter der Einstellungen als Farbblöcke, schmale Schrift in Großbuchstaben |
| Studio           | `studio`           | helles Studiopult: cremefarbene Flächen, plastische Kuppel-Regler, Fader-Kappen mit Griffrillen, leuchtende Pillenknöpfe (Routing grün, Akzent orange), Pegel in dunkler Rinne                                        |

## Ebenfalls enthaltene Benutzer Themes

| Theme           | Id              | Preview                                                                                            |
| --------------- | --------------- | -------------------------------------------------------------------------------------------------- |
| Arctic Light    | arctic-light    | <img src="../docs/themes/arctic-light-main.png" alt="JAM\|Meeter Arctic Light" height="240">       |
| LED             | led             | <img src="../docs/themes/led-dark-main.png" alt="JAM\|Meeter LED" height="240">                    |
| LED2            | led2            | <img src="../docs/themes/led2-dark-main.png" alt="JAM\|Meeter LED" height="240">                   |
| LED3            | led3            | <img src="../docs/themes/led3-dark-main.png" alt="JAM\|Meeter LED" height="240">                   |
| Studio          | studio          | <img src="../docs/themes/studio-main.png" alt="JAM\|Meeter Studio" height="240">                   |
| Midnight Studio | midnight-studio | <img src="../docs/themes/midnight-studio-main.png" alt="JAM\|Meeter Midnight Studio" height="240"> |
| Vintage Console | vintage-console | <img src="../docs/themes/vintage-console-main.png" alt="JAM\|Meeter Vintage Console" height="240"> |
| Neon Night      | neon-night      | <img src="../docs/themes/neon-night-main.png" alt="JAM\|Meeter Neon Night" height="240">           |
| Voicemeeter     | led3            | <img src="../docs/themes/voice-meeter-main.png" alt="JAM\|Meeter Studio" height="240">             |

Starship Console ändert neben den Farben auch die Formen: Der Kanalname steht im oberen
Rahmenbalken (Eingangskanäle orange, Busse lavendel), Knöpfe sind farbige Pillen mit dunkler
Schrift (aktiv hellblau), Regler zeigen ihren Wert als waagerechten Balken. Der Fader ist eine
breite Bahn, oben und unten rund, bis zum eingestellten Wert hellblau gefüllt; die obere Rundung
der Füllung ist der Knopf. Die Pegel sind eine Kette großer Blöcke mit schmalen Fugen, oben und unten rund
abgeschlossen, in Lavendel, Orange und Rot. In den Einstellungen sind die Reiter links
Farbblöcke mit dunkler Schrift (Lavendel, der gewählte rosa). Größen und Anordnung bleiben die des Standard-Themes;
Bedienung (Ziehen, Mausrad, Doppelklick) ist dieselbe.

Studio zeigt die plastischen Stile: Regler sind cremefarbene Kuppeln mit Licht von oben links und
einer Kerbe als Zeiger (orange, grau bei ausgeschalteter Funktion), der Fader ist eine schmale
dunkle Rinne in einem versunkenen Rahmen mit plastischer Kappe und Griffrillen, Knöpfe sind weiße Pillen, die eingeschaltet in
ihrer Farbe leuchten (Routing grün, M rot, S gelb, Dialogknöpfe orange). Dieselben Stile gehen in
jedem Theme über `[shape]` (`knob = "dome"`, `fader_cap = "grip"`, `button = "glow"`, `fader_well = true`), auch in
dunklen.

Alle eingebauten Themes halten feste Kontrastregeln ein (Werte mindestens 7:1 zum Grund,
Beschriftungen 4,5:1).

## Eigene Themes

Eigene Themes sind TOML-Dateien in `~/.config/jammeeter/themes/`. Sie erscheinen im Reiter
unter **EIGENE THEMES**. Am einfachsten geht es so:

1. Ein eingebautes Theme wählen, das dem Ziel nahekommt.
2. **EXPORTIEREN** drücken: Das gewählte Theme wird vollständig, mit einer Beschreibung jeder Farbe,
   als neue Datei in den Ordner geschrieben (z. B. `dark-blue-eigen.toml`).
3. **ORDNER ÖFFNEN** öffnet den Ordner im Dateimanager. Die Datei bearbeiten und speichern.
4. **NEU LADEN** liest die Dateien neu. Ist das eigene Theme gerade gewählt, ist die Änderung
   sofort sichtbar.

Die Dateien werden außerdem beim Start und beim Öffnen des Reiters gelesen.

### Beispiele

[`themes/voicemeeter-style.toml`](../themes/voicemeeter-style.toml) ist ein vollständiges eigenes
Theme in der Farbstimmung von Voicemeeter Banana: Schieferblau, Knöpfe mit Rand (aktiv mintgrün,
inaktiv grau), mintgrüne Fader-Bahn mit rundem Knopf, Reglerringe, segmentierte grüne Meter, Akzent cyan. Es
nutzt `[colors]` für alle Rollen und `[shape]` für runde Fader-Knöpfe, Ring-Regler, Dreiecke vor
A1 … B2, LEDs im Rahmen, breitere Meter und Kanäle und eckige Kanten. Die Anordnung folgt Voicemeeter
Potato: Farbfeld und Regler oben, Pegel, Fader und Knöpfe unten (`strip_sections`, `bus_sections`),
Kanäle ohne Abstand (`*_spacing = 0`) und die Beschriftungen „Mute“ und „solo“
(`[buttons_control.replace]`).

[`themes/starship-console.toml`](../themes/starship-console.toml) ist das eingebaute Theme
Starship Console als vollständige eigene Datei („Starship Console (eigen)“), mit allen Farben
und Formen, jedes Feld kommentiert. Sie ist ein Ausgangspunkt für eigene Konsolen-Varianten.

Vier weitere zeigen andere Darstellungen der Pegelanzeige (`meter_style`, siehe
[Pegelanzeige](Pegelanzeige.md#darstellung-je-nach-theme)):

| Datei                                                           | Name            | Aussehen                                                                                          | Pegelanzeige                                      |
| --------------------------------------------------------------- | --------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| [`themes/midnight-studio.toml`](../themes/midnight-studio.toml) | Midnight Studio | Nachtblau, kühles Blau als Bedienfarbe, Ring-Regler, Fader-Knopf als Pille                        | runde LEDs (`led_round`)                          |
| [`themes/tube-amp.toml`](../themes/tube-amp.toml)               | Tube Amp        | warmes Braun wie ein Röhrenverstärker, Bernstein als Bedienfarbe, cremefarbene Schrift            | runde LEDs (`led_round`)                          |
| [`themes/arctic-light.toml`](../themes/arctic-light.toml)       | Arctic Light    | hell und kühl, Eisblau als Bedienfarbe, dunkle Meter-Rinne                                        | Farbverlauf Grün → Gelb → Rot (`gradient`)        |
| [`themes/neon-night.toml`](../themes/neon-night.toml)           | Neon Night      | Synthwave-Violett, Magenta als Bedienfarbe, Akzent Cyan, Pillenknöpfe, Fader bis zum Wert gefüllt | Farbverlauf Cyan → Violett → Magenta (`gradient`) |

[`themes/vintage-console.toml`](../themes/vintage-console.toml) (Vintage Console) zeigt Grafiken
(`[images]`, siehe unten): dunkles Holzbraun mit Chrom-Reglern und Chrom-Fader-Kappen als
SVG-Dateien in [`themes/vintage-console/`](../themes/vintage-console/), leuchtende orange Knöpfe.
[`themes/vintage-console-full.toml`](../themes/vintage-console-full.toml) („Vintage Console (all
options)“) ist dasselbe Theme mit **allen Optionen**, die eine Theme-Datei kennt, jede mit kurzer
Beschreibung (englisch): Die Zeilen, die Vintage Console setzt, sind aktiv, alle anderen sind
auskommentiert und zeigen den Wert, der ohne sie gilt. Das `#` vor einer Zeile entfernen, um eine
Option auszuprobieren; eine gute Vorlage für ein eigenes Theme.

[`themes/led.toml`](../themes/led.toml) (LED) besteht aus SVG-Grafiken in
[`themes/led/`](../themes/led/): Regler mit blauem LED-Ring, eine blaue Fader-Kappe und
Knopfgrafiken, deren Beschriftung in der SVG steht (`id="label"`, siehe „Knöpfe“ unten), mit eigener
Schrift daneben (Ubuntu Sans Bold, Ubuntu Font Licence 1.0, `led/UFL-1.0.txt`).

**Alle liegen schon im Theme-Ordner:** JAMMeeter legt sie beim ersten Start nach
`~/.config/jammeeter/themes/`, sie erscheinen also gleich unter **EIGENE THEMES**; Beispiele, die
eine spätere Version mitbringt, kommen beim nächsten Start dazu, und ein Beispiel, das du nicht
verändert hast, wird durch seine neue Fassung ersetzt. Eine bearbeitete Datei wird nie
überschrieben, eine gelöschte kommt nicht von selbst wieder (die Liste samt Prüfsumme jeder Datei
steht in der versteckten Datei `.bundled` im Ordner). **BEISPIELE** neben NEU LADEN holt gelöschte
Beispiele zurück (und bringt unveränderte auf den neuen Stand); bearbeitete bleiben unangetastet.

### Dateiformat

```toml
name = "Mein Studio"      # Anzeigename; ohne: der Dateiname
base = "dark-blue"        # fehlende Farben kommen von hier; ohne: dark-amber
[colors]
accent    = "#FF6A00"
rack_bg   = "#101418"
scrim     = "#0A0B0DB3"   # #RRGGBB oder #RRGGBBAA (AA = Deckkraft)
```

Eine Datei muss nicht alle Farben enthalten: Was fehlt, kommt aus `base`. So genügen für ein
neues Akzent-Theme zwei Zeilen. Auch die Formen (Rahmen, Knöpfe, Regler, Schrift) kommen aus
`base`; mit `base = "starship-console"` entsteht also eine Konsole in eigenen Farben.

### Formen: Abschnitt `[shape]`

Einzelne Formen lassen sich unabhängig von `base` festlegen, z. B. ein helles Theme mit Rahmenbalken
und Pillenknöpfen:

```toml
name = "Light Console"
base = "light"
[colors]
frame_input = "#1A63C4"
frame_bus   = "#A85F00"
[shape]
frame  = "elbow"
button = "filled"
pill   = true
knob   = "bar"
border = 0
```

| Feld                  | Bedeutung                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `radius_small`        | Knöpfe, Felder, Routing (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `radius_mid`          | Felder im Kanalkopf, Tooltips, Reiter (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `radius_large`        | Kanal- und Buskasten, Profilmenü (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `radius_dialog`       | Dialoge (px, 0–40)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `border`              | Randstärke (px, 0–4)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `button`              | "outline" (Rand), "filled" (Farbfläche, Randfarbe wird Füllung) oder "glow" (plastisch: Verlauf von hell nach dunkel und kleiner Schatten; eingeschaltet in seiner Farbe gefüllt und farbig leuchtend)                                                                                                                                                                                                                                                                                                                |
| `pill`                | Knöpfe voll gerundet (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `knob`                | Regler: "arc" (Bogen), "bar" (Balken), "ring" (voller Ring mit Punkt; farbig, sobald verstellt) oder "dome" (plastische Kuppel in `knob_body` mit Kerbe in `knob_accent`)                                                                                                                                                                                                                                                                                                                                             |
| `fader_cap`           | Fader: "classic", "pill", "round" (breite Bahn, runder Knopf mit dB-Wert) oder "track" (breite Bahn, oben und unten rund, von unten bis zum Wert in `control` gefüllt; die obere Rundung der Füllung ist der Knopf) oder "grip" (schmale Rinne in `fader_slot`, plastische Kappe in `fader_cap` mit Griffrillen)                                                                                                                                                                                                      |
| `meter_style`         | Pegelanzeige: "bar" (durchgehender Balken; Hardware-Eingänge zeigen trotzdem LEDs), "led" (LED-Kette, Standard), "led_framed" (größere LEDs in dunklem, gerundetem Rahmen), "led_round" (LEDs mit runden Ecken), "gradient" (Balken mit weichem Farbverlauf), "line" (nur eine leuchtende Linie am Pegel), "blocks" (große Blöcke mit schmalen Fugen, Kette oben und unten rund, ohne Wanne). Das ältere Feld `meter_segmented` (true = "led", false = "bar") wird weiter gelesen                                     |
| `meter_mode` | was die Pegelanzeige hell zeigt: "rms" (Standard: Mittelwert als Balken, blass bis zur Spitze) oder "peak" (Spitze als Balken, Mittelwert als Linie in `meter_rms_line`); siehe [Pegelanzeige](Pegelanzeige.md#darstellung-je-nach-theme) |
| `meter_peak`          | der blasse Bereich zwischen Durchschnitt (RMS) und Spitze: "opacity" (Bereichsfarbe mit `meter_peak_opacity`, Standard) oder "colors" (eigene Farben `meter_peak_low` … `meter_peak_clip`)                                                                                                                                                                                                                                                                                                                            |
| `meter_peak_opacity`  | Deckkraft dieses Bereichs bei `meter_peak = "opacity"` (0.05–1, Standard 0.35; Light: 0.6)                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `meter_unlit_opacity` | Deckkraft nicht leuchtender LEDs, in der Bereichsfarbe (0–1, Standard 0.16)                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `meter_width`         | Breite einer Stereo-Pegelanzeige (px, 6–30, Standard 10)                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `header`              | Dialogtitel: "line" (Text) oder "bar" (Farbbalken)                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `frame`               | Rahmen: "box" (Kasten) oder "elbow" (Farbbalken, Name im Balken)                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `group_frame` | Rahmen um die Kanalgruppen: "none" (Standard) oder "elbow", siehe unten |
| `bus_frame_split` | A- und B-Busse in getrennten Gruppenrahmen (true/false) |
| `hardware_frame_left` | linker Balken des Hardware-Gruppenrahmens (true/false; false: nur oben und unten) |
| `virtual_frame_left` | linker Balken des virtuellen Gruppenrahmens (true/false) |
| `bus_frame_left` | linker Balken des Bus-Gruppenrahmens (getrennt: der A-Busse; true/false) |
| `bus_b_frame_left` | linker Balken des getrennten B-Gruppenrahmens (true/false) |
| `font`                | Schrift: "system" oder "condensed" (schmal, mitgeliefert)                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `uppercase`           | feste Beschriftungen in Großbuchstaben (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `route_arrow`         | Dreieck ▶ vor den Routing-Knöpfen A1 … B2 (true/false)                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `fader_scale`         | dB-Skala neben dem Fader (true/false). `false`: keine Skala, der Fader wird um ihre Breite breiter; die Kanalbreite bleibt                                                                                                                                                                                                                                                                                                                                                                                            |
| `fader_well`          | versunkener Rahmen um den Fader (true/false): eine Mulde über die ganze Faderbreite, dunkler als der Kanal, Schatten an Ober- und linker Kante, Lichtkante unten und rechts; der Fader liegt darin, die Skala rückt mit. Geht mit jedem `fader_cap` und mit einer Kappen-Grafik. Mit Mulde, `grip` oder Kappen-Grafik sind Bus-Fader so breit gezeichnet wie die der Eingangskanäle                                                                                                                                   |
| `fader_well_width`    | Breite des versunkenen Rahmens in px: 0 = so breit wie der Fader der Eingangskanäle (24 px; Standard), sonst 12–60. Breiter als der Fader: Die Fader-Fläche wächst mit, die Knöpfe daneben werden schmaler (`strip_width` gleicht das aus)                                                                                                                                                                                                                                                                            |
| `fader_cap_width`     | Breite der Fader-Kappe in px bei `classic`, `pill`, `grip` und Kappen-Grafik: 0 = Standard des Stils, sonst 6–60; nie breiter als der Platz. Mit `fader_well` darf die Kappe breiter sein als die Mulde: Sie ragt dann zu beiden Seiten heraus (wie ein Pultfader im schmalen Schlitz), die Fader-Fläche wächst mit                                                                                                                                                                                                   |
| `fader_travel_inset`  | Abstand der äußersten Wertmarken (Kappenmitte bei Maximum und Minimum) zu den Enden von Bahn bzw. Mulde in px: `"auto"` (Standard) = wie bisher, die Kappe bleibt ganz in der Bahn, ihre Mitte erreicht bei einer hohen Kappe die äußersten Marken also nicht; 0–60 = die Kappenmitte steht immer auf dem Wert und darf über die Enden von Bahn und Mulde hinausragen. Die Marken rücken dann um die halbe Kappenhöhe nach innen, Bahn/Mulde enden so viele px dahinter. Gedacht für Kappengrafiken und `fader_well`. |
| `knob_size`           | Durchmesser der Drehregler GATE, COMP, LIM und DELAY in px, 20–48 (Standard 28). Bogen, Körper, Zeiger und `[images]`-Grafiken wachsen mit; die Kanäle bleiben so breit, die Fader werden etwas kürzer.                                                                                                                                                                                                                                                                                                               |
| `fader_readout`       | dB-Wert unter dem Fader (true/false). `false` lässt die Zeile leer, passend zu `fader_cap = "round"`, das den Wert im Knopf zeigt                                                                                                                                                                                                                                                                                                                                                                                     |
| `strip_width`         | Breite eines Eingangskanals (px, 60–200, Standard 120); das Fenster passt sich an                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `bus_width`           | Breite eines Busses (px, 60–200, Standard 120)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `tabs`                | Reiter der Einstellungen: "list" (Liste, Standard) oder "blocks" (Farbblöcke über die ganze Breite, Farben `tab_block` und `tab_block_active`, Schrift `text_on_color`)                                                                                                                                                                                                                                                                                                                                               |

Größen ändern nur die dafür vorgesehenen Felder: `strip_width` und `bus_width` (das Fenster wird
beim Wählen des Themes entsprechend breiter oder schmaler, außer ↔ ist aus), `meter_width` und
`fader_scale = false` (Fader statt Skala). Alle anderen Formen ändern weder Größe noch Anordnung.

### Abstände zwischen Gruppen und Kanälen

Ebenfalls unter `[shape]`, in px von 0 bis 60; 0 lässt die Kanäle direkt aneinanderstoßen:

| Feld                       | Abstand                                         | Standard |
|----------------------------|-------------------------------------------------|----------|
| `hardware_spacing`         | nach den Hardware-Kanälen                       | 16       |
| `hardware_channel_spacing` | zwischen Hardware-Kanälen                       | 8        |
| `virtual_spacing`          | nach den virtuellen Kanälen                     | 16       |
| `virtual_channel_spacing`  | zwischen virtuellen Kanälen                     | 8        |
| `bus_spacing`              | nach den Bussen (rechter Fensterrand)           | 16       |
| `bus_a_spacing`            | zwischen A-Bussen                               | 8        |
| `bus_b_spacing`            | zwischen B-Bussen                               | 8        |
| `bus_ab_spacing`           | zwischen dem letzten A- und dem ersten B-Bus    | 8        |

Die Fensterbreite folgt ihnen (außer ↔ ist aus).

### Reihenfolge der Teile eines Kanals

`strip_sections` und `bus_sections` unter `[shape]` legen die Reihenfolge von oben nach unten fest:

| Teil des Kanals | Name in `strip_sections` | Teil des Busses | Name in `bus_sections` |
|---|---|---|---|
| Name, Gerät und Format | `header` | Name, Gerät und Format | `header` |
| Pegel, Fader, Knöpfe daneben, dB-Wert | `fader` | Pegel, Fader, dB-Wert | `fader` |
| EQ, DYN, FX | `functions` | Latenzzeile, LIM, DELAY | `knobs` |
| GATE, COMP | `knobs` | UPMIX, M, NET | `buttons` |
| Farbfeld | `color` | | |
| Programmliste | `apps` | | |

Nicht genannte Teile folgen in dieser Reihenfolge, so geht kein Teil verloren. Der Fader-Teil nimmt
die übrige Höhe; die Linie darunter wandert mit. Die kompakten Ansichten blenden dieselben Teile aus,
wo immer sie stehen.

```toml
[shape]
strip_sections = ["header", "color", "knobs", "functions", "fader"]
bus_sections   = ["header", "buttons", "knobs", "fader"]
```

### Ansichten: `[shape.compact]` und `[shape.ultra]`

Die beiden kompakten Ansichten (↓ in der Titelleiste) können eigene Formen haben: Jedes Feld aus
`[shape]`, das unter `[shape.compact]` oder `[shape.ultra]` steht, gilt nur in dieser Ansicht, alles
andere kommt aus `[shape]`. Ohne `[shape.ultra]` ist die ultrakompakte Ansicht schmal: Kanäle 84 px,
Busse 94 px (Pegel, Skala und Fader; mit breiter `fader_well` breiter). Schmaler schneidet den Fader
ab.

```toml
[shape]
strip_width = 150
[shape.compact]
strip_width = 120
[shape.ultra]
strip_width = 84
bus_width   = 94
virtual_channel_spacing = 2
```

Die Farben der Pegelbereiche stehen unter `[colors]`: `meter_low` (bis −18 dB), `meter_mid` (bis
−6 dB), `meter_high` (bis 0 dBFS) und `meter_clip` (Übersteuerung und Clip-Anzeige). Sie gelten
für jeden Stil; `gradient` blendet weich zwischen ihnen über. `meter_bg` ist der Hintergrund der
Anzeige.

Der blasse Bereich über dem Durchschnitt (Spitze) wird auf eine von zwei Arten gezeichnet,
umgeschaltet mit `meter_peak` unter `[shape]`:

- **`"opacity"`** (Standard): die Bereichsfarbe, durchsichtig gemacht mit `meter_peak_opacity`. Auf
  hellem Grund wirkt ein kleiner Wert blass; Light nutzt deshalb 0.6.
- **`"colors"`:** feste Farben aus `[colors]`: `meter_peak_low`, `meter_peak_mid`,
  `meter_peak_high`, `meter_peak_clip`.

```toml
[shape]
meter_peak = "colors"

[colors]
meter_bg        = "#D0D6DE"
meter_peak_low  = "#6CC48C"
meter_peak_mid  = "#D9B64C"
meter_peak_high = "#E5807A"
meter_peak_clip = "#E5606E"
```

Ändert eine Theme-Datei `panel_deep` oder eine Bereichsfarbe, setzt aber `meter_bg` oder die
`meter_peak_*`-Farben nicht, folgen diese: `meter_bg` übernimmt `panel_deep`, jede Spitzenfarbe ist
ihre Bereichsfarbe zu 35 % auf `meter_bg`.

Hinweise zum Zusammenspiel mit den Farben:

- **`button = "filled"`:** Die Randfarbe eines Knopfs wird zu seiner Füllung, inaktive Knöpfe
  also in `border` (Hauptfenster), `panel_border` (Dialoge) und `button_border` (M/S), aktive in
  `control` bzw. `accent`. Die Schrift wählt JAMMeeter selbst: `text_on_color` oder `text_1`,
  je nachdem, was besser lesbar ist. Die Schriftrollen aktiver Knöpfe (`control_text`, `accent_text`,
  `mute_text`, `solo_text`) gelten deshalb bei `button = "outline"` (und für Dialogknöpfe, die nicht
  gefüllt werden).
- **`button = "glow"`:** Ein Knopf gilt als eingeschaltet, wenn seine Randfarbe bunt ist
  (`control`, `accent`, `mute`, `solo` …); dann wird er in dieser Farbe gefüllt und leuchtet, die
  Schrift wählt JAMMeeter wie bei "filled". Graue Ränder bleiben unbeleuchtete Knöpfe auf ihrem
  eigenen Grund. Licht und Schatten entstehen durch Mischen der Theme-Farben mit Weiß und
  Schwarz, passen also zu hellen und dunklen Themes.
- **`frame = "elbow"`:** Die Rahmen nehmen `frame_input`, `frame_bus` und `frame_dialog`. Der
  Kanalname im Balken steht in `text_on_color`; die Farben sollten also dazu passen (dunkler
  Text auf hellen Balken oder umgekehrt).
- **`tabs = "blocks"`:** Die Reiter nehmen `tab_block`, der gewählte `tab_block_active`; die
  Schrift darauf steht in `text_on_color`.
- **`group_frame = "elbow"`:** ein Rahmen um jede Kanalgruppe wie der Ellbogen-Rahmen der Kanäle:
  oben ein Balken mit Gruppenname und „+“-Knöpfen, links und unten ein Balken, in
  `frame_hardware`, `frame_virtual`, `frame_bus_a` (alle Busse, oder die A-Busse bei
  `bus_frame_split = true`) und `frame_bus_b`. `hardware_frame_left`, `virtual_frame_left`,
  `bus_frame_left` und `bus_b_frame_left = false` lassen den linken Balken weg (nur oben und unten).
  Mit `bus_frame_split = true`, `bus_ab_spacing = 0` und `bus_b_frame_left = false` setzt der
  B-Rahmen den A-Rahmen nahtlos fort; mit linkem Balken und Abstand stehen beide getrennt. Das
  Fenster wird 22 px höher, damit die Fader ihre Länge behalten. Starship Console nutzt das.

```toml
[shape]
group_frame      = "elbow"
bus_frame_split  = true
bus_ab_spacing   = 0
bus_b_frame_left = false
```

### Grafiken: Abschnitt `[images]`

Regler und Fader-Kappen können eigene Bilder (SVG) sein. Die Pfade gelten relativ zur
Theme-Datei; ein Eintrag ersetzt den gezeichneten Teil, egal was `[shape]` sagt:

```toml
[images]
knob_back     = "mein-theme/knob-back.svg"      # steht still unter dem Regler (Skala, Schatten, Rand)
knob_back_lit = "mein-theme/knob-back-lit.svg"  # leuchtende Fassung von knob_back, bis zum Wert (LED-Kranz)
knob          = "mein-theme/knob.svg"           # wird mit dem Wert gedreht
fader_cap     = "mein-theme/fader-cap.svg"      # die Fader-Kappe
```

| Feld            | Gezeichnet                                                                                                                                                                                                                                                                                                                                                                                                          |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `knob`          | quadratisch, 28 × 28 px auf dem Bildschirm (`knob_size`); um seine Mitte gedreht: mit dem Zeiger nach oben gezeichnet = Mitte des Bereichs, der Bereich reicht von −135° bis +135°. Abgeblendet, wenn der Effekt aus ist.                                                                                                                                                                                           |
| `knob_back`     | quadratisch wie `knob`, darunter, nicht gedreht. Licht und Schatten gehören hierher, dann bleiben sie stehen, während der Regler dreht.                                                                                                                                                                                                                                                                             |
| `knob_back_lit` | die leuchtende Fassung von `knob_back`: gleiche Größe und Lage, z. B. mit eingeschalteten LEDs eines Kranzes. Gezeigt wird sie nur im Kreisausschnitt vom Anfang des Bereichs (−135°) bis zum aktuellen Wert, über `knob_back`; Regler, die von der Mitte aus laufen (±-Werte), leuchten von oben aus. Abgeblendet, solange der Effekt aus ist, wie der Regler. Braucht eine `viewBox` (oder `width` und `height`). |
| `fader_cap`     | so breit wie der Fader (höchstens 34 px), die Höhe nach dem Seitenverhältnis des SVG (8–60 px); seine Mitte steht auf dem Wert. Die Rinne wird wie bei `grip` gezeichnet, in `fader_slot`.                                                                                                                                                                                                                          |

Größer zeichnen (z. B. 100 × 100) – sie werden scharf verkleinert. Eine fehlende oder unlesbare
Datei wird unter **EIGENE THEMES** mit ihrer Zeile gemeldet, dann bleibt die gezeichnete Form. Die
Farben der Bilder sind ihre eigenen: Sie folgen nicht `[colors]`. Das Beispiel-Theme **Vintage
Console** zeigt einen LED-Kranz mit `knob_back` und `knob_back_lit` (und `knob_size = 45`);
`knob-back-lit-blue.svg` in seinem Ordner ist derselbe Kranz in Blau, für `knob_back_lit` statt des
orangen. EXPORT schreibt die
`[images]`-Einträge des aktiven Themes (ohne sie auskommentierte Beispiele); die SVG-Dateien
selbst bleiben, wo sie sind.

### Knöpfe: Abschnitte `[buttons_target]`, `[buttons_control]` und `[buttons_function]`

Die Knöpfe der Kanäle sind in drei Gruppen eingeteilt, jede mit eigenem Abschnitt:

| Abschnitt            | Knöpfe                                                                |
| -------------------- | --------------------------------------------------------------------- |
| `[buttons_target]`   | die Routing-Knöpfe A1 … B… neben dem Fader                            |
| `[buttons_control]`  | M, S und SYNC neben dem Fader; UPMIX, NET und M unter den Bus-Reglern |
| `[buttons_function]` | EQ, DYN und FX über den Reglern                                       |

Alles ist freiwillig; ohne Eintrag sieht der Knopf aus wie in `base`:

```toml
[buttons_target]
align          = "left"                  # Text: "left", "center" (Standard), "right"
font_size      = 11                      # px, 6–20
text_active    = "#FFFFFF"               # Schriftfarbe eingeschaltet
text_inactive  = "#9A9A9A"               # Schriftfarbe ausgeschaltet
text_hover     = "#FFD060"               # Schriftfarbe ausgeschaltet unter der Maus
image_active   = "mein-theme/route-an.svg"     # Grafik eingeschaltet
image_inactive = "mein-theme/route-aus.svg"    # Grafik ausgeschaltet
image_hover    = "mein-theme/route-hover.svg"  # Grafik ausgeschaltet unter der Maus
height         = "auto"                  # "auto" oder px 10–80
text_area      = [4, 2, 32, 16]          # Lage des Texts, in Koordinaten der Grafik
width          = 40                      # Knopfbreite in px, 10–200
position       = "right"                 # "left", "center" (Standard), "right"
spacing        = 2                       # Abstand zwischen den Knöpfen in px, 0–20

[buttons_target.replace]                 # andere Beschriftungen
"A{n}" = "> Out{n}"                      # alle A-Busse: A1 → "> Out1", A2 → "> Out2" …
A2 = "Kopfhörer"                         # ein genauer Eintrag geht vor dem Muster
B2 = ""                                  # "" = kein Text
```

- Die Grafiken (SVG, relativ zur Theme-Datei) werden auf die Größe des Knopfs gestreckt; der Text
  liegt darüber. Mit Grafik zeichnet der Knopf keinen eigenen Grund, Rand oder Schatten.
- Fehlt eine Variante, gilt eine andere: `image_hover` → `image_inactive`; gibt es nur eine von
  `image_active` und `image_inactive`, gilt sie für beide Zustände.
- Ein eingeschalteter Knopf behält unter der Maus Schriftfarbe und Grafik von „eingeschaltet“.
- **Text in der Grafik:** Hat eine Grafik ein Element mit `id="label"` (meist ein `<text>`), wird
  die Beschriftung des Knopfs dort hineingeschrieben, z. B.
  `<text id="label" x="20" y="14" text-anchor="middle" font-size="9" fill="#EEE">A1</text>`.
  Schrift, Größe, Farbe und Lage bestimmt dann die SVG; `align`, `font_size` und `text_*` gelten
  nur für Knöpfe ohne eine solche Grafik. Schriften: alle auf dem System installierten, die
  mitgelieferte `Antonio` (die schmale Theme-Schrift) und jede Schriftdatei (`.ttf`, `.otf`, `.ttc`)
  im selben Ordner wie die Knopfgrafiken, z. B. `mein-theme/MeineSchrift.ttf` →
  `font-family="Meine Schrift"` (der Familienname, der in der Datei steht). Der Text wird beim
  Laden in Umrisse gewandelt, die Schrift muss also nicht installiert sein. Allgemeine Namen
  (`sans-serif`, `serif`, `monospace`) werden zu einer installierten Schrift. Bei einer
  weitergegebenen Schrift auf deren Lizenz achten.
- `height`: `"auto"` macht den Knopf so hoch wie seine Grafik bei der Breite des Knopfs (die
  Grafik behält ihr Seitenverhältnis; gemessen an `image_inactive`), eine Zahl setzt die Höhe in
  px. Ohne den Eintrag behalten die Knöpfe ihre normale Höhe (22 px, EQ/DYN/FX 19 px).
- `width`: die Breite des Knopfs in px. Ohne den Eintrag nimmt ein Knopf seinen ganzen Platz ein:
  die Knopfspalte neben dem Fader oder seinen Anteil an einer Reihe (EQ/DYN/FX, UPMIX/NET/M). Ist
  der Platz schmaler, wird der Knopf schmaler. `position` legt einen schmaleren Knopf in seinen
  Platz: `"left"`, `"center"` (Standard) oder `"right"` (`align` legt den Text im Knopf). Mit
  `height = "auto"` richtet sich die Höhe nach dieser Breite.
- `spacing`: der Abstand zwischen benachbarten Knöpfen der Gruppe in px (0 = aneinander): zwischen
  den Routing-Knöpfen (Standard 4), zwischen M und S und zwischen UPMIX, NET und M eines Busses (4),
  zwischen EQ, DYN und FX (8). Die größeren Abstände zwischen den Gruppen in der Knopfspalte
  bleiben.
- `text_area = [x, y, Breite, Höhe]`: der Teil der Grafik, in den die Beschriftung gesetzt wird, in
  den Koordinaten der Grafik (ihrer `viewBox`); er skaliert mit. Ohne ihn gilt der ganze Knopf.
- `[buttons_….replace]`: ersetzt Beschriftungen, Schlüssel = die normale Beschriftung (`A1` …
  `B8`, `M`, `S`, `SYNC`, `UPMIX`, `NET`, `EQ`, `DYN`, `FX`), Wert = der neue Text, `""` blendet ihn
  aus. Der neue Text erscheint genau wie geschrieben, auch in Themes mit Großbuchstaben.
  - Ein Schlüssel mit `{n}` ist ein Muster für jede Nummer: `"A{n}"` passt auf A1, A2 … A8 (nicht
    auf A oder AX), `{n}` im Wert ist die Nummer: `"B{n}" = "Mic {n}"`. Schlüssel mit geschweiften
    Klammern brauchen in TOML Anführungszeichen.
  - `{text}` in einem Wert ist die ursprüngliche Beschriftung: `"B{n}" = "▶ {text}"` → „▶ B1“.
  - Ein genauer Schlüssel (`A2`) geht vor einem Muster.
- EXPORT schreibt die drei Abschnitte mit (nicht gesetzte Felder als auskommentierte Beispiele).

### Fehler

Fehler stehen in der Kachel der Datei, mit Zeilennummer, und in der Konsole:

- **Unbekannte Farbrolle** (Tippfehler): Die Zeile wird übergangen, mit Vorschlag
  („meinten Sie "accent"?“).
- **Falsche Farbe** (nicht `#RRGGBB`/`#RRGGBBAA`): Die Rolle behält die Farbe aus `base`.
- **Unbekanntes `base`:** Es gilt Dark Amber.
- **Falsches Formfeld** (Tippfehler, falscher Wert, Zahl außerhalb des Bereichs): Die Meldung
  nennt die erlaubten Werte; es gilt der Wert aus `base`.

Das Theme bleibt trotz dieser Fehler wählbar. Nur eine Datei mit TOML-Syntaxfehler
(z. B. fehlendes `]` oder `"`) ist „nicht lesbar“ und nicht wählbar. Fehlt das gewählte eigene
Theme beim Start oder ist es unlesbar, startet JAMMeeter in Dark Amber.

Eigene Themes werden nicht auf Kontrast geprüft.

### Alle Farbrollen

Zwei Flächen-Familien: das **Hauptfenster** (Kanäle, Busse, Titelleiste; Akzent `control`) und
die **Dialoge** (EQ, DYN, FX, Upmix, Einstellungen, Profilmenü; Akzent `accent`). Eine exportierte
Datei enthält alle Rollen mit ihren aktuellen Werten.

**Hauptfenster**

- `rack_bg` – Grund des Fensters und der Top-Bar.
- `strip_bg` – Grund eines Kanals / Busses.
- `surface` – Felder, Knöpfe, Tooltips im Hauptfenster.
- `surface_hover` – Hover / gedrückt im Hauptfenster.
- `border` – Ränder im Hauptfenster.
- `border_soft` – Zarter Rand (Tooltips der Gruppenköpfe).
- `text_1` – Werte, Namen.
- `text_2` – Beschriftungen.
- `text_3` – Nebensächliches.
- `text_dim` – Gedämpft (fehlendes Gerät, Hinweise im Kanalkopf).
- `text_disabled` – Nicht verfügbar.
- `field_off_bg` – Festes, nicht wählbares Feld (Gerät eines virtuellen Kanals): Grund, Text.
- `field_off_text`
- `control` – Akzent der Bedienung: Routing A1…B2, Regler, Color-Pad, Bus-Kürzel, Füllung des Faders bei `fader_cap = "track"`.
- `control_glow` – Gedämpfter Grund eines aktiven Control-Knopfs.
- `control_text` – Schrift eines aktiven Control-Knopfs (Routing A1 …, EQ/DYN/FX, Knöpfe der Titelleiste).
- `alert` – Warnung im Kanal (kein Link, Entfernen bestätigen).
- `ok` – Positiv / in Ordnung (Zusatz-Verzögerung > 0).
- `logo` – Logo und Schriftzug (Titelleiste, About); Markenfarbe Orange.

**Bedienelemente**

- `knob_body` – Reglerkörper.
- `knob_track` – Reglerbahn und -rand.
- `knob_accent` – Reglerbogen (aktiv); bei `knob = "dome"` die Kerbe.
- `knob_label` – Reglerbeschriftung, Skalenbeschriftung, Bogen bei Bypass.
- `knob_hover` – Hover-Grund der Reglerbeschriftung.
- `fader_slot` – Fader-Schlitz (bei `fader_cap = "track"` die ungefüllte Bahn).
- `fader_cap` – Fader-Kappe.
- `fader_border` – Fader-Rand.
- `scale_zero` – Skala: 0-dB-Beschriftung.
- `scale_tick` – Skala: Striche.
- `pad_bg` – Grund des Color-Pads.
- `button_bg` – M/S-Knopf aus: Grund, Text, Rand.
- `button_text`
- `button_border`
- `mute` – M an.
- `solo` – S an.
- `mute_text`, `solo_text` – Schrift auf aktivem M / S.
- `text_on_color` – Text auf Farbflächen (Ellbogen-Rahmen, Reiter als Blöcke, gefüllte Knöpfe).

**Dialoge**

- `panel_deep` – Tiefster Grund (Grafiken, Meter-Rinne).
- `panel_side` – Seitenleiste (Einstellungen).
- `panel_bg` – Grund der Dialoge.
- `panel_surface` – Felder und Knöpfe in Dialogen.
- `panel_hover` – Hover in Dialogen.
- `panel_border` – Ränder in Dialogen.
- `panel_text_1`
- `panel_text_2`
- `panel_text_3`
- `accent` – Hauptakzent: aktive Funktion, Fokus, Hauptknöpfe.
- `accent_glow` – Gedämpfter Grund eines aktiven Akzent-Knopfs.
- `accent_text` – Schrift eines aktiven Akzent-Knopfs (SYNC, UPMIX, Schalter in den Dialogen, gewählter
  Reiter der Einstellungen).
- `error` – Fehler.
- `danger` – Gefährliche Aktion, Plugin-Fehler.
- `warn` – Hinweis.
- `scrim` – Abdunklung hinter Dialogen.
- `frame_input`, `frame_bus`, `frame_dialog` – Rahmenbalken (`frame = "elbow"`) der
  Eingangskanäle, Busse und Dialoge; Text darauf in `text_on_color`.
- `frame_hardware`, `frame_virtual`, `frame_bus_a`, `frame_bus_b` – Gruppenrahmen
  (`group_frame = "elbow"`) um die Hardware-Kanäle, die virtuellen Kanäle, die Busse (mit
  `bus_frame_split`: die A-Busse) und die B-Busse; Text darauf in `text_on_color`. Setzt eine
  Theme-Datei sie nicht, folgen sie `frame_input` und `frame_bus`.
- `strip_frame_hardware`, `strip_frame_virtual`, `strip_frame_bus_a`, `strip_frame_bus_b` – der
  Ellbogen-Rahmen jedes Kanals nach Art (Hardware, virtuell, A-Bus, B-Bus); setzt eine Theme-Datei
  sie nicht: `frame_input` bzw. `frame_bus`.
- `tab_block`, `tab_block_active` – Reiter der Einstellungen als Farbblöcke (`tabs = "blocks"`),
  der gewählte; Text darauf in `text_on_color`.

**Meter und Grafik**

- `meter_low`
- `meter_mid`
- `meter_high`
- `meter_clip`
- `meter_bg` – Hintergrund der Pegelanzeigen.
- `meter_peak_low`, `meter_peak_mid`, `meter_peak_high`, `meter_peak_clip` – der Bereich zwischen
  Durchschnitt und Spitze bei `meter_peak = "colors"`.
- `meter_hold`, `meter_rms_line` – Pegelanzeige: Strich der gehaltenen Spitze und die RMS-Linie
  bei `meter_mode = "peak"`. Setzt eine Theme-Datei sie nicht: `meter_hold` = `ink` zu 85 % auf
  `meter_bg`.
- `ink` – Grundfarbe für Raster, Ticks, Achsen, Peak-Hold (mit Alpha benutzt): weiß in dunklen Themes, schwarz in hellen.
- `graph_ref` – Vergleichskurve (Spektrum vor dem EQ, Eingangs-Histogramm).

**iced-eigene Widgets (Auswahllisten, Scrollbalken, Toggler)**

- `base_bg`
- `base_text`
- `base_success`
- `base_warning`
- `base_danger`
