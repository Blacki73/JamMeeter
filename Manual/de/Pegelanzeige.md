<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Pegelanzeige (Meter)

[English](../Meters.md) | **Deutsch**

Jeder Kanal (Strip) und jeder Ausgang (Bus) hat links neben dem Lautstärkeregler eine
Pegelanzeige. Sie zeigt, wie laut das Signal gerade ist und ob es übersteuert.

## Aufbau

```
   ┌──┬──┐  ◄── Clip-Anzeige (roter Streifen = es hat übersteuert)
   │  │  │
   │  │  │      Bereich über 0: bleibt immer leer
 0 ┼──┼──┼  ◄── 0 dBFS – lauter geht es digital nicht
   │──│  │  ◄── weiße Linie: Spitzenwert der letzten Sekunden (Peak-Hold)
   │▒▒│  │
   │▒▒│▒▒│  ◄── blasser Bereich: Spitzen (Peak)
   │▒▒│▒▒│
   │██│██│  ◄── leuchtender Bereich: Durchschnitt (RMS)
   │██│██│
   └──┴──┘
    L   R      linker und rechter Kanal
```

Die Anzeige besteht aus zwei schmalen LED-Ketten: links der linke, rechts der rechte
Stereokanal. Unbeleuchtete LEDs sind abgedunkelt sichtbar; ohne Signal leuchtet keine. Stil,
Breite und Farben der Anzeige legt das Theme fest (z. B. Balken, Farbverlauf, LEDs im Rahmen;
siehe [Themes](Themes.md#formen-abschnitt-shape)). Mono-Kanäle zeigen ebenfalls zwei (gleiche) Balken.

**Surround** (Kanalformat mit mehr als zwei Kanälen, siehe
[Kanalformat und Surround](Kanalbedienung.md#kanalformat-und-surround)): ein dünner Balken pro
Kanal, in der Reihenfolge des Formats, bei 5.1 also FL FR FC LFE RL RR. Die Anzeige wird dafür
etwas breiter; der Kanal selbst bleibt gleich breit. Clip-Streifen und Skala gelten für alle
Balken gemeinsam. Welcher Lautsprecher wie laut ist, zeigt bei Ausgängen auch das
Lautsprecherbild im [Upmix-Fenster](Kanalbedienung.md#upmix-fenster).

## Leuchtend und blass – zwei Messungen desselben Signals

Musik und Sprache schwanken sehr schnell: Ein Trommelschlag oder ein „P“ in der Sprache ist
für einen Augenblick sehr laut, dazwischen ist es leiser. Die Anzeige zeigt deshalb zwei Werte
übereinander.

| Bereich | Bedeutung | Wofür |
|---|---|---|
| **Leuchtend** | **Durchschnitt (RMS).** Wie laut das Signal im Mittel ist – entspricht ungefähr der empfundenen Lautstärke. Bewegt sich ruhig. | Lautstärke der Kanäle aufeinander abstimmen |
| **Blass** (darüber) | **Spitze (Peak).** Der lauteste einzelne Moment im selben kurzen Zeitabschnitt. Spitzen sind immer höher als der Durchschnitt. | Übersteuerung vermeiden |
| **Kleiner farbiger Strich** | Oberkante der Spitze | wie blasser Bereich |
| **Weiße Linie** | **Peak-Hold.** Die höchste Spitze bleibt 1,5 Sekunden stehen und sinkt dann langsam. | Sehen, wie hoch es zuletzt ausgeschlagen hat, auch wenn man kurz weggeschaut hat |

Vergleich: Bei einer Autofahrt wäre der leuchtende Balken die Durchschnittsgeschwindigkeit, der
blasse Bereich die Höchstgeschwindigkeit.

**Der Abstand zwischen leuchtend und blass** zeigt, wie stark das Signal schwankt:

- Sprache und Musik: etwa 10–20 dB – normal.
- Beide fast gleich hoch: das Signal ist stark verdichtet (z. B. Radio, Werbung) oder ein
  gleichmäßiger Ton.

## Farben

Die Farbe hängt nur von der Höhe ab, nicht von der Art der Messung. Leuchtender und blasser
Bereich verwenden dieselben Farben.

| Farbe | Pegel | Bedeutung |
|---|---|---|
| Grün | unter −18 dBFS | normaler Arbeitsbereich |
| Gelb | −18 bis −6 dBFS | laut |
| Rot | über −6 dBFS | sehr laut, nah an der Übersteuerung |

Das sind die Farben der eingebauten Themes (Starship Console: Lavendel, Orange, Rot); eigene Themes können andere wählen (siehe
[Darstellung je nach Theme](#darstellung-je-nach-theme)).

## Ablesen an der Skala

Die Zahlen zwischen Pegelanzeige und Regler gelten für **beide**: für die Stellung des Reglers
und für den Pegel. Ein Ausschlag bis zur Marke „20“ unterhalb der 0 bedeutet −20 dBFS.

- **0** ist die Obergrenze. Mehr als 0 dBFS gibt es digital nicht – darüber verzerrt das Signal.
- Der Bereich **über 0** (bis +12) gehört nur zum Regler: Damit kann man ein leises Signal
  anheben. Die Pegelanzeige bleibt dort immer leer.
- Die Skala ist nicht gleichmäßig: Der Bereich um 0 ist gedehnt, die leisen Bereiche (−30 bis
  −60) sind gestaucht. So lässt sich der wichtige Bereich genauer ablesen.

## Clip-Anzeige

Der kurze Streifen ganz oben wird **rot**, sobald eine Spitze −0,3 dBFS erreicht – also praktisch
die Obergrenze. Er bleibt rot, auch wenn das Signal danach wieder leiser ist, damit eine kurze
Übersteuerung nicht übersehen wird.

Bei den **Bussen** wird er erst **über 0 dBFS** rot: Ihre Anzeige misst hinter dem Limiter, und ein
Limiter auf 0 dB lässt Spitzen bis genau 0 dBFS durch, ohne dass etwas übersteuert.

- **Klick** auf die Pegelanzeige: setzt die Clip-Anzeige dieses Kanals zurück.
- **Alt + Klick**: setzt die Clip-Anzeigen aller Kanäle zurück.

## Wo gemessen wird

| Anzeige | gemessenes Signal |
|---|---|
| Eingangskanal (System, Music, Chat, Mikrofon …) | Ausgang des Kanals – nach Gate, Kompressor, EQ und Lautstärkeregler. Regler herunterziehen oder Stummschalten senkt also auch die Anzeige. |
| Ausgang (A1, A2, B1, B2 …) | Das fertige Signal nach dem Limiter – das, was am Gerät bzw. am virtuellen Mikrofon ankommt. |

## Darstellung je nach Theme

Wie die Anzeige aussieht, legt das Theme fest (Feld `meter_style`, siehe
[Themes](Themes.md#formen-abschnitt-shape)). Die Bedeutung ist bei allen Stilen dieselbe:

| Stil | Aussehen |
|---|---|
| LED-Kette | kleine Segmente, unbeleuchtete abgedunkelt sichtbar (Standard der eingebauten Themes außer Starship Console) |
| LEDs im Rahmen | größere LEDs in einer dunklen, gerundeten Wanne (z. B. Voicemeeter Style) |
| Runde LEDs | runde Punkte so breit wie der Balken, mit kleinen Fugen (z. B. Midnight Studio, Tube Amp) |
| Balken | durchgehender Balken; Hardware-Eingänge zeigen auch dann LEDs |
| Verlauf | Balken mit weichem Übergang von Grün über Gelb nach Rot, in den drei Meterfarben des Themes (z. B. Arctic Light, Neon Night) |
| Linie | nur eine leuchtende Linie in Pegelhöhe |
| Blöcke | große Blöcke mit schmalen Fugen, die Kette oben und unten rund (Starship Console) |

Auch die Breite der Anzeige (`meter_width`) und die Farben der drei Pegelbereiche und der
Clip-Anzeige (`meter_low`, `meter_mid`, `meter_high`, `meter_clip`), den Hintergrund (`meter_bg`)
und wie kräftig der blasse Spitzenbereich ist (seine Deckkraft oder eigene Farben, siehe
[Themes](Themes.md#formen-abschnitt-shape)) kann ein Theme ändern. Die Grenzen −18 und −6 dBFS
bleiben immer gleich.

Was hell gezeichnet wird, schaltet `meter_mode` um:

- **`"rms"`** (Standard): Der helle Balken ist der Mittelwert (RMS), der blasse Bereich darüber
  reicht bis zur Spitze, der dünne Strich ist die gehaltene Spitze.
- **`"peak"`:** Der helle Balken ist der Spitzenpegel, der Mittelwert eine 2 Pixel hohe Linie (Farbe
  `meter_rms_line`), die gehaltene Spitze bleibt ein dünner Strich (Farbe `meter_hold`).

```toml
[shape]
meter_mode = "peak"
[colors]
meter_rms_line = "#00E0FF"
meter_hold     = "#FFFFFF"
```

## Praxis

- **Kanäle angleichen:** Regler so stellen, dass die *leuchtenden* Bereiche der Kanäle so hoch
  stehen, wie man sie im Verhältnis zueinander hören möchte.
- **Übersteuerung vermeiden:** Die *blassen* Spitzen sollten unter der 0 bleiben, idealerweise mit
  etwas Abstand (gelber Bereich ist in Ordnung). Geht die Clip-Anzeige an, den Regler des Kanals
  etwas zurücknehmen.
- **Kein Ausschlag**, obwohl etwas abgespielt wird: Prüfen, ob der Kanal stummgeschaltet ist (M)
  und ob das Programm wirklich auf diesen Kanal ausgibt.

## Technische Details

| Wert | Einstellung |
|---|---|
| Aktualisierung | 30-mal pro Sekunde |
| Spitze (Peak) | steigt sofort, fällt mit 40 dB/s |
| Durchschnitt (RMS) | Leistung über etwa 120 ms gemittelt, fällt nach Stille mit etwa 36 dB/s |
| Peak-Hold | 1,5 s halten, danach Abfall mit 12 dB/s |
| Clip-Schwelle | −0,3 dBFS (Busse: über 0 dBFS), bleibt bis zum Zurücksetzen |
| Anzeigebereich | −60 bis 0 dBFS |

*dBFS* (Dezibel bezogen auf Vollaussteuerung): 0 dBFS ist der größte Wert, den ein digitales
Signal annehmen kann; alle Pegel darunter sind negativ.
