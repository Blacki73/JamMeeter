# Themes (Farbschemata)

Unter **⚙ → Themes** wählt man das Farbschema der ganzen App. Jede Kachel zeigt das Theme in
seinen eigenen Farben; ein Klick wechselt sofort. Die Wahl gilt für alle Profile und bleibt nach
einem Neustart erhalten (`~/.config/linuxmeeter/window.json`, Feld `theme`).

## Eingebaute Themes

| Theme | Kennung | Beschreibung |
|---|---|---|
| Dark Amber | `dark-amber` | Standard: dunkel, Akzent Bernstein, Bedienung blau |
| Dark Blue | `dark-blue` | dunkel, Akzent blau, Bedienung türkis |
| Graphite Green | `graphite-green` | neutrales Grau, Akzent grün, Bedienung sandfarben |
| Light | `light` | hell, für helle Umgebungen |
| High Contrast | `high-contrast` | Schwarz/Weiß mit kräftigen Rändern, für schlechte Sicht |
| Starship Console | `starship-console` | Raumschiff-Konsole: schwarzer Grund, farbige Rahmenbalken um Kanäle und Dialoge, Pillenknöpfe, Regler als Balken, schmale Schrift in Großbuchstaben |

Starship Console ändert neben den Farben auch die Formen: Der Kanalname steht im oberen
Rahmenbalken (Eingangskanäle orange, Busse lavendel), Knöpfe sind farbige Pillen mit dunkler
Schrift (aktiv hellblau), Regler zeigen ihren Wert als waagerechten Balken, Fader-Kappen sind
Pillen, alle Pegelanzeigen segmentiert. Größen und Anordnung bleiben wie in jedem Theme gleich;
Bedienung (Ziehen, Mausrad, Doppelklick) ist dieselbe.

Alle eingebauten Themes halten feste Kontrastregeln ein (Werte mindestens 7:1 zum Grund,
Beschriftungen 4,5:1).

## Eigene Themes

Eigene Themes sind TOML-Dateien in `~/.config/linuxmeeter/themes/`. Sie erscheinen im Reiter
unter **USER THEMES**. Am einfachsten geht es so:

1. Ein eingebautes Theme wählen, das dem Ziel nahekommt.
2. **EXPORT** drücken: Das gewählte Theme wird vollständig, mit einer Beschreibung jeder Farbe,
   als neue Datei in den Ordner geschrieben (z. B. `dark-blue-eigen.toml`).
3. **OPEN FOLDER** öffnet den Ordner im Dateimanager. Die Datei bearbeiten und speichern.
4. **RELOAD** liest die Dateien neu. Ist das eigene Theme gerade gewählt, ist die Änderung
   sofort sichtbar.

Die Dateien werden außerdem beim Start und beim Öffnen des Reiters gelesen.

### Dateiformat

```toml
name = "Mein Studio"      # Anzeigename; ohne: der Dateiname
base = "dark-blue"        # fehlende Farben kommen von hier; ohne: dark-amber
[colors]
accent    = "#FF6A00"
rack_bg   = "#101418"
scrim     = "#0A0B0DB3"   # #RRGGBB oder #RRGGBBAA (AA = Deckkraft)
```

Eine Datei muss nicht alle Farben enthalten: Was fehlt, kommt aus `base`. Die Formen (Rahmen,
Knöpfe, Regler, Schrift) übernimmt ein eigenes Theme immer von `base`; mit
`base = "starship-console"` entsteht also eine Konsole in eigenen Farben. So genügen für ein
neues Akzent-Theme zwei Zeilen.

### Fehler

Fehler stehen in der Kachel der Datei, mit Zeilennummer, und in der Konsole:

- **Unbekannte Farbrolle** (Tippfehler): Die Zeile wird übergangen, mit Vorschlag
  („meinten Sie "accent"?“).
- **Falsche Farbe** (nicht `#RRGGBB`/`#RRGGBBAA`): Die Rolle behält die Farbe aus `base`.
- **Unbekanntes `base`:** Es gilt Dark Amber.

Das Theme bleibt trotz dieser Fehler wählbar. Nur eine Datei mit TOML-Syntaxfehler
(z. B. fehlendes `]` oder `"`) ist „not readable“ und nicht wählbar. Fehlt das gewählte eigene
Theme beim Start oder ist es unlesbar, startet LinuxMeeter in Dark Amber.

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
- `control` – Akzent der Bedienung: Routing A1…B2, Regler, Color-Pad, Bus-Kürzel.
- `control_glow` – Gedämpfter Grund eines aktiven Control-Knopfs.
- `alert` – Warnung im Kanal (kein Link, Entfernen bestätigen).
- `ok` – Positiv / in Ordnung (Zusatz-Verzögerung > 0).

**Bedienelemente**

- `knob_body` – Reglerkörper.
- `knob_track` – Reglerbahn und -rand.
- `knob_accent` – Reglerbogen (aktiv).
- `knob_label` – Reglerbeschriftung, Skalenbeschriftung, Bogen bei Bypass.
- `knob_hover` – Hover-Grund der Reglerbeschriftung.
- `fader_slot` – Fader-Schlitz.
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
- `text_on_color` – Text auf `mute` / `solo`.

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
- `error` – Fehler.
- `danger` – Gefährliche Aktion, Plugin-Fehler.
- `warn` – Hinweis.
- `scrim` – Abdunklung hinter Dialogen.

**Meter und Grafik**

- `meter_low`
- `meter_mid`
- `meter_high`
- `meter_clip`
- `ink` – Grundfarbe für Raster, Ticks, Achsen, Peak-Hold (mit Alpha benutzt): weiß in dunklen Themes, schwarz in hellen.
- `graph_ref` – Vergleichskurve (Spektrum vor dem EQ, Eingangs-Histogramm).

**iced-eigene Widgets (Auswahllisten, Scrollbalken, Toggler)**

- `base_bg`
- `base_text`
- `base_success`
- `base_warning`
- `base_danger`
