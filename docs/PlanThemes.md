# Plan: Themes (Farbschemata, später Gestaltung)

Stand: 2026-12-05. Phase 1 bis 5 erledigt (Ergebnisse unten).

## Ziel

- Im Einstellungsdialog (⚙) ein neuer Reiter **Themes**: mehrere Farbschemata zur Auswahl,
  Umschalten **sofort und ohne Neustart**.
- Später sollen Themes auch die **Gestaltung** ändern können (Eckenradien, Rahmen, Stil von
  Knöpfen, Fadern und Reglern). Der Aufbau ist von Anfang an darauf ausgelegt.

## Entscheidungen (Nutzer, 2026-12-04)

- **T1 – Themes zum Start:** Dark Amber (das heutige Aussehen, Standard), Dark Blue, Graphite
  Green, Light, High Contrast.
- **T2 – Speicherort:** global in `window.json` (gilt für alle Profile).
- **T3 – Eigene Themes:** gleich mit, als TOML-Dateien in `~/.config/jammeeter/themes/`.
- **T4 – Auswahl:** Vorschaukacheln; ein Klick wählt und wirkt sofort.

## Bestand (gui2, gezählt 2026-12-04)

- **12 Komponenten mit eigenem `mod palette`:** audio_settings, bus_strip, dynpanel, eqpanel,
  fxpanel, input_strip, network_settings, profile_menu, settings_dialog, strip_header, top_bar,
  upmixpanel.
  - Fast überall dieselben Werte (die früheren `tokens.css`): BG_0–BG_4, BORDER_1, TEXT_1–3,
    ACCENT #FFB020, ACCENT_GLOW, ERROR, WARN.
- **Rund 80 Farbwerte direkt im Code:**
  - Meter: Grün #2BD96A, Gelb, Rot, Clip, Peak-Hold, Raster als Weiß mit Alpha.
  - Regler (`knob.rs`), Fader, Skala, Color-Pad, dB-Anzeige, Mute/Solo, Routing-Knöpfe,
    Fensterknöpfe, Top-Bar, Strip-Rack, Geräteauswahl;
  - Kurven und Histogramme im EQ- und DYN-Fenster.
- **Zwei Akzente:**
  - **Amber** #FFB020: aktive Funktion, Fokus, Hauptknöpfe.
  - **Blau** #71B8FF: Routing A1…B2, Regler, Color-Pad, Bus-ID.
  - In den Themes bleiben das zwei getrennte Rollen.
- **Fast gleiche Grautöne:** z. B. #1E2026 neben #24272C, #262932 neben #30343A. Sie stammen aus
  zwei Quellen des alten Frontends.
- **iced-eigene Widgets** (Auswahllisten, Scrollbalken, Toggler, Texteingaben) nehmen ihre Farben
  aus `App::theme()`. Heute ist das `Theme::Dark` mit Amber als `primary`.
- **Weiß mit Alpha** für Raster, Ticks und leere Meterflächen funktioniert nur auf dunklem Grund.
  Light braucht dafür eine eigene Farbe („ink“): weiß in dunklen Themes, schwarz in hellen.

## Aufbau

### Farbsatz (`crates/gui2/src/theme/`)

- `tokens.rs`: `struct Tokens` mit benannten Rollen. `Copy`, nur `Color` und später `f32`.
  Vorläufige Liste:

  | Gruppe | Rollen |
  |---|---|
  | Flächen | `bg_0` (tiefster Grund, Meter-Rinne) … `bg_4` (Hover), `scrim` (Abdunklung hinter Dialogen) |
  | Ränder | `border`, `border_strong`, `divider` |
  | Text | `text_1` (Werte), `text_2` (Beschriftung), `text_3` (Hinweis), `text_disabled`, `text_on_accent` |
  | Akzente | `accent` (Amber-Rolle), `accent_glow`, `control` (Blau-Rolle: Routing, Regler, Pad), `control_glow` |
  | Zustände | `mute`, `solo`, `error`, `warn`, `ok` (z. B. positive Verzögerung, „sending“) |
  | Meter | `meter_low` (grün), `meter_mid` (gelb), `meter_high` (rot), `meter_clip`, `meter_hold`, `meter_trough` |
  | Grafik | `ink` (Basis für Raster, Ticks, Achsen; mit Alpha benutzt), `curve_pre`, `curve_post`, `curve_fill`, `hist_in`, `hist_out` |
  | Fader/Regler | `fader_cap`, `knob_body`, `knob_track`, `knob_pointer` |

  Die endgültige Liste ergibt sich beim Umstellen; jede neue Rolle braucht in allen Themes einen
  Wert.
- `presets.rs`: die fünf eingebauten Themes als `const Tokens`.
  - `DARK_AMBER` übernimmt die heutigen Werte. Fast gleiche Grautöne werden auf eine Rolle
    zusammengelegt. Ziel: kein sichtbarer Unterschied, geprüft per Bildvergleich (Phase 1).
- **Aktuelles Theme:** `theme::tokens() -> Tokens`, ein globaler Wert hinter einem `RwLock`.
  - Gesetzt wird er nur in `App::update` (Auswahl, Start).
  - Gelesen wird er in `view` und den Style-Closures, alles auf dem GUI-Thread.
  - Bewusst ein globaler Wert: Die Farben stecken in hunderten Style-Funktionen ohne Zugriff auf
    `App`; ein Parameter durch alle `view`-Funktionen wäre ein Umbau ohne Nutzen.
- `App::theme()` baut iced's `Theme::custom` aus den Tokens: `background`, `text`, `primary`,
  `success`, `danger`. Damit folgen auch die iced-eigenen Widgets.
- **Canvas-Caches** (Meter, Kurven): Ein Generationszähler im Theme leert gespeicherte Caches
  beim Wechsel.
- **Gestaltung später** (Phase 5): `Tokens` bekommt `radius_small`, `radius_panel`,
  `border_width`, `knob_style` …; die Komponenten lesen sie wie die Farben.

### Speichern

- `window.json` (`services/window_prefs.rs`) bekommt `theme: String`.
  - Werte: die ID eines eingebauten Themes (`dark-amber`, `dark-blue`, `graphite-green`,
    `light`, `high-contrast`) oder `user:<Dateiname>`.
  - Unbekannt oder Datei fehlt → Dark Amber, mit einer Warnung auf der Konsole.
- Das Theme wird **vor dem ersten Frame** gesetzt (in `main`, wie die Startgröße). So blitzt beim
  Start kein falsches Theme auf.

### Eigene Themes (T3)

- Dateien `~/.config/jammeeter/themes/*.toml`:

  ```toml
  name = "Mein Studio"
  base = "dark-blue"        # fehlende Rollen von hier; Standard dark-amber
  [colors]
  accent  = "#FF6A00"
  bg_2    = "#101418"
  meter_low = "#3BE08A80"   # #RRGGBB oder #RRGGBBAA
  ```

- Gelesen werden die Dateien beim Start und wenn der Reiter geöffnet wird; dazu gibt es einen
  Knopf **RELOAD**.
- **Fehler** (unbekannte Rolle, falsche Farbe, Syntax) stehen in der Kachel der Datei mit
  Zeilennummer. Das Theme bleibt wählbar, soweit es lesbar ist.
- Knopf **EXPORT**: schreibt das gewählte Theme vollständig als Vorlage in den Ordner, als
  Ausgangspunkt für eigene Themes.
- Knopf **OPEN FOLDER** (`xdg-open`).

### Reiter „Themes“ (T4)

- Ein dritter Tab im Einstellungsdialog nach Audio und Network.
- Ein Raster von Kacheln, etwa 150 × 96 px. Jede Kachel ist eine kleine Vorschau in den Farben
  ihres Themes:
  - Hintergrund und Panel;
  - ein Mini-Kanal mit Meter (grün/gelb/rot) und Fader;
  - je ein Knopf in Akzent und in Control-Farbe;
  - darunter der Name.
- Die aktive Kachel hat einen Rahmen. Ein Klick setzt das Theme sofort und speichert
  `window.json`.
- Unter den Kacheln der eingebauten Themes folgt der Abschnitt **USER THEMES** mit den Dateien,
  RELOAD, EXPORT und OPEN FOLDER.

## Phasen

### Phase 1 – Farbsatz einführen, Dark Amber unverändert

- `theme/tokens.rs`, `theme/presets.rs` mit `DARK_AMBER`, `theme::tokens()`.
- Alle 12 `palette`-Module und die rund 80 direkt eingesetzten Farben umstellen. Die
  `palette`-Module verschwinden.
- `App::theme()` aus den Tokens bauen.
- **Bildvergleich:** Screenshots vorher/nachher unter Xvfb. Hauptfenster, Kompaktansicht,
  EQ, DYN, FX, Upmix, Einstellungen (alle Tabs), Profilmenü, Geräteauswahl, Tooltips.
  - Mit ImageMagick `compare`: Abweichungen nur dort, wo fast gleiche Grautöne zusammengelegt
    wurden. Die Unterschiede werden im Ergebnis aufgezählt.
- `CLAUDE.md`, Abschnitt Conventions: „Farben nur über `theme::tokens()`, keine neuen
  Farbwerte in Komponenten“.

#### Ergebnisse Phase 1 (2026-12-04)

- **Farbsatz und aktives Theme:**
  - `theme/tokens.rs`: 60 Rollen, erzeugt per Makro samt `Tokens::NAMES`, `get`, `get_mut` (für
    Phase 4); dazu `hex`/`hexa` als `const fn`, `alpha()` und `DARK_AMBER`.
  - `theme/mod.rs`: `t()` liefert `&'static Tokens` aus einem `RwLock`; dazu `set`,
    `generation` und `mixer_theme`.
- **Umgestellt:** alle 12 `palette`-Module und die direkt eingesetzten Farben in fader, scale,
  knob, meter, color_pad, db_readout, mute_solo_buttons, window_controls, strip_rack,
  strip_header, device_select und der Abdunklung in app.rs.
  - Im Code steht außer in `tokens.rs` kein Farbwert mehr; `t()` wird an rund 390 Stellen
    aufgerufen.
- **Abweichend vom Plan:** Die Grautöne bilden zwei echte Familien, nicht bloß Dubletten.
  - Hauptfenster: #24272C/#30343A/#3A3E45, Text #E5E7EB/#B0B5BE/#7D8490.
  - Dialoge: #1E2026/#262932/#34373F, Text #E8EAED/#9BA1AB/#5C616B.
  - Zwischen den Familien liegen 6–9 Stufen; das wäre sichtbar gewesen. Beide Familien sind
    deshalb eigene Rollen (`surface*`, `text_*` gegenüber `panel_*`).
- **Zusammengelegte Fast-Dubletten** (höchstens 11 von 255 Stufen):
  - Text: #E6E8ED, #E1E1E6 und #DCDCE0 (dB-Anzeige) → `text_1` #E5E7EB;
  - #B0B5BF → `text_2`; #7D858F → `text_3`; #70B8FF → `control` #71B8FF;
  - #30363D (Fader) → `surface_hover` #30343A; #3B4047 (Color-Pad-Rand) → `border` #3A3E45;
  - #919199 (Regler bei Bypass) → `knob_label` #91949B;
  - #1A0506/#1A1002 (Text auf M/S) → `text_on_color` #1A0804;
  - #2BD96B → `meter_low` #2BD96A; #9CA1AB (Spektrum vorher) → `graph_ref` #9EA6B2.
- **Bildvergleich:** 11 Ansichten unter Xvfb, ohne Ton (Meter stehen).
  - Ansichten: Hauptfenster, Kompaktansicht, EQ, DYN, FX, Upmix, Einstellungen Audio und
    Network, Profilmenü, Geräteauswahl, Tooltip.
  - Zwei Läufe des alten Binaries sind pixelgleich.
  - Alt gegen neu: Bei 5 % Toleranz gibt es keine Abweichung, bei 3 % nur im Hauptfenster
    259 Pixel (dB-Anzeige, Fader).
- **Tests:** gui2 58, darunter neu: alle Rollen über ihren Namen erreichbar, `hex` exakt.

### Phase 2 – Die vier weiteren Themes

- `DARK_BLUE`: Dark Amber mit blauem Akzent. Die Control-Rolle wird dafür Türkis, damit sich die
  beiden Akzente weiter unterscheiden.
- `GRAPHITE_GREEN`: neutrales Grau, etwas heller, grüner Akzent. Der Meter bleibt unterscheidbar
  (grün → gelb → rot), sein Grün ist dafür etwas kühler als der Akzent.
- `LIGHT`:
  - helle Flächen, dunkle Schrift, `ink` schwarz;
  - Meter-Rinne hell, Meterfarben dunkler gesättigt;
  - Kurven in EQ und DYN in kräftigeren Tönen.
- `HIGH_CONTRAST`: Schwarz/Weiß, Akzent Gelb, Control Cyan, Ränder kräftig.
- **Tests (`make test`):**
  - Kontrast nach WCAG für jedes Theme: `text_1` auf `bg_2` ≥ 7:1, `text_2` ≥ 4,5:1,
    `text_3` ≥ 3:1, Akzent auf `bg_2` ≥ 3:1.
  - Bei HIGH_CONTRAST gilt für `text_1` und `text_2` ≥ 7:1.
  - Kein Theme lässt eine Rolle leer (ein voll transparenter Wert ist nur bei Hintergrund-Rollen
    erlaubt).
- Screenshots aller Themes in Hauptfenster, EQ und DYN.

#### Ergebnisse Phase 2 (2026-12-04)

- **`theme/presets.rs`:**
  - `BUILTIN` mit Kennung, Name und Tokens; dazu `by_id`.
  - Die Themes DARK_BLUE, GRAPHITE_GREEN, LIGHT und HIGH_CONTRAST. DARK_AMBER bleibt in
    `tokens.rs`.
- **Kontrastregeln** (Test `every_theme_keeps_its_contrasts`):
  - Werte-Text ≥ 7:1, Beschriftung ≥ 4,5:1, Akzente, Fehler, Meterfarben und Reglerbogen ≥ 3:1.
  - **Hinweistext ≥ 2,5:1 statt der geplanten 3:1:** Dark Amber liegt bei `panel_text_3` selbst
    bei 2,85:1 und soll unverändert bleiben.
  - High Contrast zusätzlich: Text ≥ 7:1, Hinweise ≥ 4,5:1.
  - Weitere Tests: Nur `accent_glow` und `scrim` dürfen durchscheinen; Kennungen sind eindeutig;
    Dark Amber steht an erster Stelle.
- **Neue Rollen `field_off_bg` / `field_off_text`** (Gerätefeld eines virtuellen Kanals):
  - Bisher war das iced's „secondary“-Stil im deaktivierten Zustand: Text halbtransparent, in
    High Contrast unlesbar.
  - Jetzt ein eigener Stil. Dark Amber behält die bisherigen Farben (Text #38393D auf #53555B).
  - Bildvergleich Dark Amber gegen vorher: weiter keine Abweichung über 5 %.
- **`LM_THEME=<id>`** wählt das Theme beim Start (für Tests und Screenshots, bis Phase 3 die
  Auswahl bringt).
- **Screenshots** aller 11 Ansichten in jedem Theme (Xvfb) angesehen:
  - Light: Raster und Ticks dunkel, Meter- und Akzentfarben dunkler; die Abdunklung hinter
    Dialogen ist leichter.
  - High Contrast: kräftige weiße Ränder, gelber Akzent, Bedienung Cyan.
  - Gefunden und behoben: nur das Gerätefeld (siehe oben).

### Phase 3 – Reiter „Themes“ und Speichern

- `SettingsTab::Themes`, `components/theme_settings.rs` mit den Kacheln.
- `window_prefs`: Feld `theme`; Setzen vor dem ersten Frame.
- Beim Wechsel: Tokens setzen, Canvas-Caches leeren, `window.json` speichern.
- Tests:
  - `window.json` alt ohne `theme` → Dark Amber;
  - unbekannte ID → Dark Amber;
  - Rundlauf.
- Xvfb: Umschalten live, Neustart behält das Theme.

#### Ergebnisse Phase 3 (2026-12-04)

- **Reiter „Themes“** (`SettingsTab::Themes`, `components/theme_settings.rs`):
  - fünf Kacheln, je drei pro Zeile;
  - jede zeigt Grund, einen Kanal mit Meter, Fader, A1 und M sowie ein Dialogfeld mit Akzent,
    alles in den Farben ihres eigenen Themes;
  - das aktive Theme trägt einen Akzentrahmen und ✓.
- **Wechsel:** `theme::select(id)` setzt Tokens und Kennung (unbekannt → Dark Amber) und
  speichert sofort in `window.json`.
- **Start:** `apply_startup` setzt das gespeicherte Theme vor dem ersten Frame, damit nichts
  aufblitzt; `LM_THEME` übersteuert ohne zu speichern.
- **Canvas-Caches:** Das Color-Pad legt seinen Cache in jedem `view` neu an, ein Leeren beim
  Wechsel ist also unnötig. Der geplante Generationszähler entfällt.
- **Tests:**
  - altes `window.json` ohne `theme` → Dark Amber;
  - Rundlauf;
  - `select` mit unbekannter Kennung → Dark Amber.
- **Xvfb:** Light gewählt → sofort umgeschaltet; nach Neustart weiter Light.
- **Bildvergleich Dark Amber:** einzige Abweichung ist der neue Reiter in der Seitenleiste.

### Phase 4 – Eigene Themes (T3)

- Parser (`theme/user.rs`, `toml`): `base`, `[colors]`, `#RRGGBB` und `#RRGGBBAA`,
  Fehlermeldungen mit Zeile.
- Ordner lesen beim Start und bei RELOAD; EXPORT, OPEN FOLDER.
- Tests:
  - Parser: Teilmenge plus `base`, Tippfehler in einer Rolle meldet die Rolle, Farbe ungültig,
    `base` unbekannt;
  - EXPORT → Import ergibt dasselbe Theme.
- Handbuch: Kapitel „Themes“ mit dem Dateiformat und der Liste aller Rollen.

#### Ergebnisse Phase 4 (2026-12-04)

- **`theme/user.rs`:**
  - `parse` (toml): `name`, `base`, `[colors]`.
  - Fehler mit Zeilennummer: Syntax, unbekannte Rolle mit Vorschlag (Editierdistanz ≤ 2),
    falsche Farbe, unbekanntes `base`, fremde Einträge.
  - Was lesbar ist, gilt; nur ein Syntaxfehler macht die Datei unbrauchbar.
  - Außerdem `scan` (sortiert nach Dateiname), `export` (alle Rollen, Beschreibung als
    Kommentar aus `Tokens::DOCS`) und `free_path`.
- **Kennung `user:<Dateiname>`.** `theme::select` kennt eingebaute und eigene Themes.
- **Lesen:** beim Start, beim Öffnen des Reiters und mit RELOAD. Ein aktives eigenes Theme
  übernimmt dabei sofort den neuen Stand der Datei.
- **Speicher:** Jedes Lesen legt die Farbsätze neu und dauerhaft an (`Box::leak`, wenige KiB),
  damit `t()` ein `&'static Tokens` bleibt.
- **Reiter:**
  - Abschnitt USER THEMES mit RELOAD, EXPORT und OPEN FOLDER (`xdg-open`) und dem Ordnerpfad;
  - Kacheln wie bei den eingebauten Themes;
  - höchstens 3 Fehler pro Kachel, rot;
  - nicht lesbare Dateien nicht wählbar;
  - Rückmeldung zu EXPORT.
- **Bewusst ohne Kontrastprüfung** für eigene Themes.
- **Tests (8):**
  - Teilmenge auf `base`, leere Datei;
  - Tippfehler mit Zeile und Vorschlag;
  - falsche Farben, falsches `base`, fremde Einträge;
  - Syntaxfehler;
  - EXPORT → `parse` ergibt jedes eingebaute Theme exakt;
  - Farben lesen und schreiben;
  - `scan` und `free_path`.
- **Xvfb** mit drei Dateien (gültig, mit Fehlern, kaputt):
  - Kacheln und Fehler werden richtig angezeigt;
  - Purple Night gewählt;
  - EXPORT schreibt `purple-night-eigen.toml`;
  - nach dem Neustart weiter Purple Night.
- **Handbuch:** neues Kapitel `Manual/de/Themes.md` mit Format, Fehlern und allen Rollen.

### Phase 5 – Gestaltung (Formen, Schrift) und das Theme „Starship Console“

Stand: geplant am 2026-12-04.

Anlass (Nutzer): „Planen wir Phase 5. das aktuelle erscheinungsbild soll dabei als Standard
erhalten bleiben. Für den anfang erstelle ein Theme im LCARS (Star Treck) stiel.“

Entscheidungen des Nutzers (2026-12-04):
- **Name neutral:** „Starship Console“, Kennung `starship-console`. „LCARS“ ist eine Marke von
  CBS/Paramount; der Name erscheint deshalb weder in App, Paket noch Handbuch.
- **Umfang voll:**
  - Knöpfe pillenförmig und gefüllt;
  - „Ellbogen“-Rahmen um Kanäle und Dialoge;
  - Regler als Balken;
  - segmentierte Meter;
  - schmale Schrift in Großbuchstaben.
- **Schrift wird mitgeliefert:** eine freie, schmale Schrift (Kandidat: Antonio, SIL OFL 1.1).

#### Leitlinien

- **Standard unverändert:** Die Formwerte von Dark Amber (und der anderen vier Themes) sind
  genau die heutigen. Der Bildvergleich (`shots.sh`, 11 Ansichten) muss nach jedem Schritt
  ohne Abweichung bleiben, wie in Phase 1.
- **Nur Aussehen, keine Geometrie:**
  - Kanalbreite (120 px), Höhen, `strip_rack::window_size`, Mindestgröße und Kompakt-Höhen
    bleiben in jedem Theme gleich.
  - Rahmen, Ellbogen und Pillen zeichnen sich in den vorhandenen Innenabstand
    (`STRIP_PADDING` 8 px) und die vorhandenen Flächen.
  - Damit gilt alles, was Fenstergröße und Layout heute berechnen, unverändert.
- **Farben und Formen getrennt:** `Tokens` bleibt der Farbsatz, neu ist `Shapes` (`theme/shapes.rs`).
  - Ein Theme besteht aus beidem: `Builtin { id, name, tokens, shapes }`.
  - Gelesen wird über `s()`, wie `t()`.
  - Eigene Themes bekommen einen Abschnitt `[shape]`; ohne ihn gelten die Formen der Basis.

#### `Shapes` (Entwurf)

| Feld | Bedeutung | Standard (heute) | Starship Console |
|---|---|---|---|
| `radius_small` | Knöpfe, Felder, Routing | 2 | 0 (Pillen über `pill`) |
| `radius_mid` | Kanalkopf-Felder, Kacheln, Tooltips | 3 | 0 |
| `radius_large` | Kanal-, Bus- und Dialogkasten | 4 | (Ellbogen) |
| `pill` | Knöpfe voll gerundet (Radius = halbe Höhe) | false | true |
| `border_width` | Ränder von Knöpfen, Feldern, Kästen | 1 | 0 |
| `button` | `Outline` (Rand + getönter Grund, heute) / `Filled` (Farbfläche, dunkler Text) | Outline | Filled |
| `frame` | `Box` / `Elbow` (Farbbalken links + oben mit gerundeter Ecke, Titel im Balken) | Box | Elbow |
| `knob` | `Arc` (heute) / `Bar` (waagerechter Balken mit Wert) | Arc | Bar |
| `fader_cap` | `Classic` (heute) / `Pill` | Classic | Pill |
| `meter` | `Continuous` / `Segmented` (`meter::view` kann das schon) | Continuous | Segmented |
| `font` | `System` / `Condensed` (mitgeliefert) | System | Condensed |
| `uppercase` | Beschriftungen in Großbuchstaben | false | true |
| `header` | Dialogtitel: `Line` (heute) / `Bar` (Farbbalken mit Endkappe) | Line | Bar |

Feste Zwischenwerte wie 1,5 oder 5 px werden einer dieser Rollen zugeordnet, ohne dass sich
das heutige Bild ändert. Wo das nicht geht, bekommt die Stelle eine eigene Rolle, statt dass
gerundet wird.

#### Farben von Starship Console

Schwarzer Grund und flache Farbflächen ohne Ränder. Text auf Farbflächen ist schwarz, Text auf
Schwarz pfirsich oder orange. Entwurf, gegen die Kontrastregeln aus Phase 2 zu prüfen:

- Grund `#000000`;
- Orange `#FF9900` (`accent`, Kanalrahmen);
- Pfirsich `#FFCC99` (`text_1`);
- Lavendel `#CC99CC` (Busse, `control`);
- Blauviolett `#9999FF`;
- Hellblau `#99CCFF`;
- Rot `#CC6666` (`mute`);
- Gelb `#FFCC66` (`solo`).

Die Farbrollen zeigen, wofür jede Farbe gilt: Eingangskanäle orange, Busse lavendel, Dialoge
blauviolett.

#### Schritte

1. **5a – `Shapes` einführen, Standard = heute:**
   - `theme/shapes.rs` mit `Shapes`, `SHAPES_DEFAULT`, `s()`; `Builtin` bekommt `shapes`.
   - Alle festen Radien und Randstärken (rund 70 Stellen in 19 Dateien) gehen über `s()`; dazu
     die Pfade in den Canvas-Komponenten (fader, knob, meter, color_pad, eq/dyn).
   - Rein mechanisch. Erfolgskriterium: Der Bildvergleich bleibt bei 0 Abweichungen, und
     Tests prüfen, dass alle fünf vorhandenen Themes `SHAPES_DEFAULT` nutzen.
2. **5b – Schrift:**
   - Die Schrift kommt als Datei nach `crates/gui2/assets/fonts/` (mit `OFL.txt`) und wird per
     `include_bytes!` und `iced::application(..).font(..)` geladen.
   - `s().font` wählt sie für Beschriftungen; Zahlen (`db_readout`, Skala, Reglerwerte) bleiben
     monospace.
   - `uppercase` wird an einer Stelle angewendet (Helfer `label(&str)`), nicht in jeder
     Komponente.
   - Prüfen: Lange Namen (Geräte, Kanäle, Plugins) schneiden weiter sauber ab;
     `wide_menu::width_for` bleibt passend, denn schmale Schrift braucht weniger Platz.
   - Packaging: Lizenzdatei in .deb und AppImage, Eintrag in `packaging/README.md`.
3. **5c – Varianten der Bedienelemente** (jede einzeln, jeweils Bildvergleich Standard = 0):
   - Knöpfe `Filled` und `pill`: Routing A1…B2, M/S, SYNC, EQ/DYN/FX, UPMIX/NET, Top-Bar,
     Dialogknöpfe.
   - Regler `Bar`: dieselbe Fläche und Interaktion (Ziehen, Rad, Doppelklick); nur
     `knob.rs::draw` verzweigt.
   - Fader-Kappe `Pill`; Meter `Segmented` (vorhanden, nur verdrahten).
   - Dialogtitel `Bar`: EQ, DYN, FX, Upmix, Einstellungen, Profilmenü.
4. **5d – Ellbogen-Rahmen:**
   - Kanal- und Buskasten als `stack![Canvas-Rahmen, Inhalt]`. Der Canvas zeichnet den linken
     Balken (≤ 8 px, im Innenabstand) und den oberen Balken mit der gerundeten Außenecke.
   - Der Kanalname steht schwarz im oberen Balken; × und Formatfeld bleiben, wo sie sind.
   - Dialoge erhalten denselben Rahmen um ihren Kopf.
   - Drop-Ziel und Offline werden durch Farbe bzw. Abdunklung des Rahmens dargestellt statt
     über den Rand.
5. **5e – Theme „Starship Console“:**
   - `presets::STARSHIP_CONSOLE` (Farben + Formen), Eintrag in `BUILTIN`.
   - Die Kontrasttests aus Phase 2 gelten auch hier.
   - Kachel im Reiter: Die Vorschau zeigt auch die Formen (Pillen, Ellbogen, Balkenregler);
     `theme_settings::preview` liest `shapes`.
   - Screenshots aller 11 Ansichten.
6. **5f – Eigene Themes und Doku:**
   - `[shape]` in TOML (`parse`/`export`), Fehler wie bei Farben (unbekanntes Feld, falscher
     Wert mit erlaubten Werten).
   - Tests: EXPORT-Rundlauf mit Formen.
   - `Manual/de/Themes.md`: Formfelder.
   - CLAUDE.md: Regel „Radien/Ränder nur über `s()`“, analog zu den Farben.

#### Ergebnisse 5a (2026-12-04)

- **`theme/shapes.rs`:** `Shapes` mit `radius_small` (2), `radius_mid` (3), `radius_large` (4),
  `radius_dialog` (6) und `border` (1); dazu `SHAPES_DEFAULT`.
  - Die Stilfelder (`button`, `frame` …) kommen erst mit ihren Schritten, ohne vorab totes
    Feld.
- **Weitere Anpassungen:**
  - `theme::s()` liest den aktiven Formsatz, `set(tokens, shapes)` setzt beide.
  - `Builtin.shapes`; eigene Themes erben die Formen ihrer Basis (`UserTheme.shapes`).
- **Umgestellt:** 85 Stellen in 19 Komponenten, darunter die Canvas-Pfade von Reglerbeschriftung
  und Upmix-Lautsprecher.
- **Bewusst noch fest:**
  - Slider-Schienen (1,5) und -Griffe, die Fader-Bahn (halbe Breite) und der doppelte Rand des
    Drop-Ziels: Sie bekommen in 5c/5d eigene Varianten.
  - Die Logo-Marke (1) und die Kacheln im Reiter Themes: Die zeigen ab 5e die Formen ihres
    eigenen Themes.
- **Bildvergleich gegen `c222ec0`:** alle 11 Ansichten pixelgenau gleich (AE 0, ohne Toleranz).
- **Test:** `classic_themes_keep_the_default_shapes`.

#### Ergebnisse 5b (2026-12-04)

- **Schrift:**
  - Antonio als variable Schrift (Gewicht 100–700, 74 KB) in `crates/gui2/assets/fonts/`,
    mit `Antonio-OFL.txt` und README (Quelle, Lizenz).
  - Eingebunden per `include_bytes!` (`theme::FONT_BYTES`) und `iced::application(..).font(..)`.
  - cosmic-text 0.15 setzt die `wght`-Achse selbst; statische Schnitte sind deshalb unnötig.
- **`Shapes`:** neue Felder `font` (`FontStyle::System` / `Condensed`) und `uppercase`; der
  Standard ist `System` ohne Großschreibung.
- **`theme::text`** ersetzt `iced::widget::text` überall (178 Aufrufe):
  - Setzt die Schrift nur bei `Condensed`; im Standard wird gar keine Schrift gesetzt.
  - Reine Symbole (×, +, ↕, ⚙, ●, –) bleiben in der Systemschrift. In Antonio waren sie im
    Probelauf winzig.
- **`theme::label`** für feste Beschriftungen (113 Literale) setzt bei `uppercase` alles groß.
  Namen von Kanälen, Geräten und Plugins, Pfade und Meldungen bleiben unverändert.
- **Auswahllisten, Eingabefelder, Checkboxen** (22) und **Canvas-Texte** (Reglerbeschriftung,
  EQ-/DYN-Achsen, Upmix-Lautsprecher) bekommen `font_or_default()`.
  - Zahlen (dB-Anzeige, Skala, Reglerwerte) bleiben monospace.
- **Packaging:** `stage.sh` installiert `share/doc/jammeeter/fonts/Antonio-OFL.txt` für .deb,
  AppImage, PKGBUILD und `install-app`. `uninstall-app` entfernt den ganzen doc-Ordner.
- **Probelauf:** Der Standard wurde vorübergehend auf Condensed und Großbuchstaben gestellt,
  dann wurden Screenshots aller Ansichten gemacht.
  - Alles passt, nichts läuft über.
  - **Für 5e:** Texte mit 9–10 px wirken in Antonio klein. Das Theme braucht dafür
    voraussichtlich einen Größenfaktor für die Schrift (nur Schriftgröße, keine Layoutmaße).
- **Bildvergleich gegen `c222ec0`:** alle 11 Ansichten pixelgenau gleich.
- **Tests:** Symbolregel; die eingebaute Schrift heißt „Antonio“.

#### Ergebnisse 5c (2026-12-05)

- **`Shapes`** bekommt neue Felder, alle mit dem heutigen Aussehen als Standard:
  - `button` (`Outline` / `Filled`), `pill`;
  - `knob` (`Arc` / `Bar`), `fader_cap` (`Classic` / `Pill`);
  - `meter_segmented`, `header` (`Line` / `Bar`).
  Der Plan hatte `meter` als Aufzählung; ein `bool` genügt, Hardware-Kanäle sind ohnehin
  segmentiert.
- **Knöpfe** (`theme/style.rs`): Die Hülle `filled(stil)` legt sich um den vorhandenen Stil;
  die Logik der Komponente (aktiv, Hover, M rot, S gelb) bleibt.
  - `Filled`: Die Randfarbe des Outline-Stils wird zur Füllung, ohne Rand. Der Text nimmt die
    kontrastreichere von `text_on_color` und `text_1`; Hover hellt auf, Disabled dimmt.
  - Ein Theme färbt inaktive Knöpfe also über `border` / `panel_border` / `button_border`.
  - `filled_block` ohne Pille ist für die dreizeiligen EQ-Bandkacheln, die als Pille zu Ovalen
    wurden.
  - Umwickelt sind 38 Stellen: Routing, M/S, SYNC, EQ/DYN/FX, UPMIX/NET, DEFAULT OUT/AUTOSTART,
    Profilchip, Dialogknöpfe, Einstellungen.
  - Nicht umwickelt: Symbolknöpfe (×, +, ↕, ⚙, Fensterknöpfe), Reiter, Listenzeilen, Kacheln,
    Felder.
- **Regler `Bar`:** waagerechte Pille in der Reglerfläche, gefüllt bis zum Wert, bipolar ab der
  Mitte. Bedienung und Beschriftung bleiben.
- **Fader `Pill`:** Kappe als Pille in `control`, Griffmarkierung in `text_on_color`.
- **Meter:** `meter_segmented` segmentiert auch Busse und virtuelle Kanäle.
- **Dialogtitel `Bar`:** `style::title` für EQ, DYNAMICS, EFFECTS, UPMIX und SETTINGS, Text
  dunkel im Akzentbalken mit linker Rundung.
- **Bewusst noch nicht:** Slider-Griffe (EQ-Preamp, FX-Parameter); sie folgen in 5e, falls das
  Theme es braucht.
- **Probelauf** mit allen Varianten an: Hauptfenster und Dialoge stimmig, nichts verschoben.
- **Bildvergleich Standard gegen `c222ec0`:** alle 11 Ansichten pixelgenau gleich.
- **Tests:** Standard lässt Stile unverändert; Filled (Füllung, Text, Pille, Hover, Block).

#### Ergebnisse 5d (2026-12-05)

- **`components/elbow.rs`:** ein Canvas-Umriss wie ein eckiges „[“.
  - Er hat oben, links und unten einen Balken mit gerundeten Außenecken und Innenkehlen
    (4 px).
  - `Shapes.frame` schaltet ihn (`Box` heute / `Elbow`).
- **Kanäle und Busse:** `elbow::strip` legt den Rahmen per `Stack::push_under` *unter* den
  Inhalt.
  - Balken: oben 26 px (Innenabstand 8 + Namenszeile 16 + 2), links und unten 6 px, alles im
    vorhandenen Innenabstand. Der äußere Container verliert seinen Innenabstand, der innere
    trägt ihn: gleiche Größen.
  - Im Kanalkopf werden Name, Bus-Kürzel und × in `text_on_color` gesetzt.
  - Drop-Ziel: Der Rahmen wird heller (statt 2 px Rand); offline wird er gedämpft wie der
    Grund.
  - Der Name passt in 120 px, der Rückfall aus dem Risiko unten war nicht nötig.
- **Dialoge** (EQ, DYN, FX, Upmix, Einstellungen): `elbow::dialog` legt einen dünnen Rahmen
  (6 px) *über* den Inhalt, in dessen Innenabstand (12 px).
  - Geprüft: Ein Canvas meldet keine Mausinteraktion, die Ebene darunter bleibt bedienbar
    (`Stack::update` gibt den Cursor dann weiter).
  - In den Einstellungen liegt der linke Balken über der Seitenleiste.
- **Neue Farbrollen** `frame_input`, `frame_bus`, `frame_dialog`. In den klassischen Themes
  sind sie gleich `accent` / `control` / `accent`; sie werden dort nicht benutzt.
- **Nebenbei behoben:**
  - Der Kanalkasten hatte noch eine feste Randstärke 1 (in 5a übersehen, weil abhängig vom
    Drop-Ziel), jetzt `s().border`.
  - `filled` nimmt die Randfarbe auch bei Randstärke 0. Vorher fiel der Knopf auf den dunklen
    Grund zurück; im Probelauf ohne Ränder war das sichtbar.
- **Probelauf** mit Ellbogen, allen Varianten und Randstärke 0: Hauptfenster, EQ und
  Einstellungen stimmig.
- **Bildvergleich Standard gegen `c222ec0`:** alle 11 Ansichten pixelgenau gleich.

#### Ergebnisse 5e (2026-12-05)

- **Theme Starship Console** (`presets::STARSHIP_CONSOLE` + `STARSHIP_SHAPES`, Kennung
  `starship-console`), als sechstes in `BUILTIN`.
  - Grund `#000000`, Text pfirsich `#FFCC99`, Akzent orange `#FF9900`, Bedienung hellblau
    `#99CCFF`.
  - Rahmen: Eingangskanäle orange, Busse lavendel `#CC99CC`, Dialoge blauviolett `#9999FF`.
  - Inaktive Knöpfe gedämpftes Lavendel `#7E6E9E` mit schwarzem Text (4,6:1).
  - Formen: alles gefüllt, Pillen, Ellbogen, Balkenregler, Pillen-Fader, segmentierte Meter,
    Titelbalken, Antonio in Großbuchstaben, Radien und Ränder 0.
- **Kontrast:** neue Regel für Themes mit gefüllten Knöpfen oder Ellbogen. `text_on_color` muss
  auf `control`, `border`, `panel_border`, `button_border`, `accent` und `frame_*` ≥ 4,5:1
  haben; Starship Console liegt bei 4,6–12,4:1.
- **Behoben:** Gefüllte Knöpfe mit eigener Textfarbe (Titelleiste, Dialogknöpfe, EQ-Bänder)
  übersteuerten die automatisch gewählte Schrift; DEFAULT OUT war orange auf Lavendel. Jetzt
  nutzen sie `.color_maybe(style::label_color(c))`: im Outline-Stil die gewünschte Farbe, bei
  Filled keine.
- **Vorschaukacheln** zeigen jetzt auch die Formen: Pillen, gefüllte Knöpfe, Ellbogen-Kopf mit
  Namen, Titelbalken, segmentiertes Meter und die Schrift des Themes.
- **Export:** Der Kommentar nennt `starship-console` als Basis. Eigene Themes erben die Formen
  der Basis (`[shape]` folgt in 5f).
- **Größenfaktor für die Schrift: bewusst nicht eingebaut.**
  - In den Screenshots ist Antonio auch bei 8–10 px lesbar (große Versalhöhe).
  - Ein Faktor hätte die Zeilenhöhen und damit das Layout verändert.
  - Bei Bedarf käme er später, mit fester Zeilenhöhe.
- **Screenshots aller 11 Ansichten** in Starship Console plus der Reiter Themes: alles
  bedienbar, nichts verschoben.
- **Bildvergleich Standard gegen `c222ec0`:** alle 11 Ansichten pixelgenau gleich.

#### Ergebnisse 5f (2026-12-05)

- **`[shape]` in eigenen Themes** (`theme/user.rs`):
  - Alle 14 Felder von `Shapes`, beschrieben in `SHAPE_FIELDS` (Name, Bedeutung). Diese Tabelle
    dient für EXPORT, Fehlermeldungen und das Handbuch.
  - Radien 0–40 px, Randstärke 0–4 px. Stile als Text, Groß-/Kleinschreibung egal; Schalter als
    `true`/`false`.
  - Ohne `[shape]` gelten die Formen von `base`.
- **Fehler mit Zeile:**
  - unbekanntes Feld mit Vorschlag;
  - falscher Wert mit den erlaubten Werten;
  - Zahl außerhalb des Bereichs.
  Der Wert aus `base` bleibt.
- **EXPORT** schreibt `[shape]` vollständig, jedes Feld mit Bedeutung als Kommentar.
  `UserTheme.shapes` wird wie die Farben dauerhaft angelegt.
- **Tests (3 neu):**
  - Formen aus `base` und `[shape]`;
  - Fehlermeldungen;
  - alle Felder im Export.
  Der EXPORT-Rundlauf prüft jetzt auch die Formen aller sechs eingebauten Themes.
- **Xvfb:** eigenes Theme „Light Console“ (Basis light, eigene Rahmenfarben, Ellbogen, gefüllte
  Pillen, Balkenregler, ohne Ränder) wird beim Start geladen und richtig dargestellt.
  - Beobachtung: Der Name im Rahmenbalken steht immer in `text_on_color`. Bei hellen Themes mit
    dunklen Balken ist das kontrastarm; das Handbuch weist darauf hin.
- **Handbuch:** `[shape]` mit Beispiel, Feldtabelle und Hinweisen zu Filled und Elbow.

#### Risiken

- **Ellbogen in 120 px:** Der Platz ist knapp. Liegt der Kanalname im Balken, wird er kürzer
  abgeschnitten; das klärt der erste Screenshot von 5d. Rückfall: nur oberer Balken, ohne den
  linken.
- **Gefüllte Knöpfe:** Aktiv und inaktiv dürfen nicht nur über die Farbe unterscheidbar sein.
  Inaktiv wird deshalb gedämpft (Alpha) dargestellt, aktiv kräftig; das wird im Screenshot
  geprüft.
- **Schrift:** Eine eingebaute Schrift lädt iced für alle Texte. Nur Texte, die sie ausdrücklich
  wählen, benutzen sie; der Bildvergleich deckt versehentliche Wechsel auf.
- **Umfang:** 5a ist mechanisch, aber groß. 5c und 5d berühren die meistbenutzten Komponenten.
  Deshalb wird nach jedem Schritt der Bildvergleich gegen den Standard gefahren und ein Commit
  pro Schritt angeboten.

## Risiken

- **Umfang Phase 1:** Etwa 24 Dateien werden mechanisch umgestellt. Fehler zeigen sich nur
  optisch; dagegen hilft der Bildvergleich.
- **Light:** Stellen, die von dunklem Grund ausgehen (Weiß mit Alpha, Schatten, Glow), fallen erst
  beim Ansehen auf. Deshalb Screenshots aller Fenster in Light.
- **Plugin-Fenster** (LV2-UIs) und die Fensterrahmen des Desktops folgen dem Theme nicht. Das ist
  so gewollt und steht im Handbuch.
- **Leistung:** `theme::tokens()` wird in jedem Style-Aufruf gelesen. Ein `RwLock`-Lesezugriff
  plus Kopie von rund 50 Farben ist im Vergleich zum Zeichnen vernachlässigbar. Die Annahme wird
  in Phase 1 mit einem Durchlauf ohne Verzögerung bei 30 Hz Metern geprüft.
