<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Titelleiste

[English](../TitleBar.md) | **Deutsch**

Von links nach rechts: das Logo (**JAM|Meeter**, in der Farbe `logo` des Themes), **Profil**, **DEFAULT OUT**, rechts **MIDI** (nur bei eingeschaltetem MIDI), **⇄ VBAN** (nur bei eingeschaltetem
Netzwerk-Audio), **↓** (Ansicht: normal, kompakt, ultrakompakt),
**↔** (Fensterbreite), **⚙** (Einstellungen, siehe [unten](#einstellungen-)) und die Fensterknöpfe.

## Profile

Ein Profil speichert alle Mixer-Einstellungen:

- die Kanäle (Hardware und virtuell) mit Namen, Geräten, Fadern, Stumm, Ausgängen A1–B2,
  SYNC;
- EQ, Gate, Kompressor, Color-Pad und die eigenen Plugins (FX) mit ihren Werten;
- die Ausgänge mit ihren Geräten, Fadern, Limitern und Verzögerungen;
- DEFAULT OUT und welches Programm in welchem Kanal spielt.

Änderungen werden laufend im aktiven Profil gespeichert; es gibt keinen Speichern-Knopf.

Ein Klick auf den Profilnamen öffnet die Liste (ein langer Name wird auf dem Knopf abgeschnitten):

| Aktion | So geht es |
|---|---|
| Umschalten | auf einen Namen klicken. Der Mixer wird nach dem Profil neu aufgebaut. |
| Neues Profil | **+ Neues Profil (Grundkonfiguration)**, Namen eingeben, Enter oder OK. Das neue Profil sieht aus wie beim allerersten Start (Mic, System, Music, Chat; A1/A2 auf den erkannten Ausgängen) und wird sofort aktiv. |
| Kopieren | **KOPIEREN** neben einem Profil, Namen eingeben. Die Kopie wird aktiv. Das aktive Profil wird so kopiert, wie es gerade eingestellt ist. |
| Umbenennen | **UMBENENNEN**, neuen Namen eingeben. |
| Löschen | **×**, dann **Löschen** bestätigen. Wird das aktive Profil gelöscht, schaltet JAMMeeter auf das erste andere um. Das letzte Profil lässt sich nicht löschen. |

- Esc oder ein Klick neben die Liste schließt sie.
- Namen: 1–40 Zeichen, ohne `/` und `\`, nicht mit einem Punkt am Anfang, nicht doppelt.
  Sonst erscheint eine rote Meldung in der Liste.
- Beim Umschalten laufen Programme weiter, wenn es ihren Kanal im neuen Profil unter gleicher
  Nummer und gleichem Namen gibt. Sonst landen sie kurz auf einem anderen Gerät und werden dann,
  wie beim Start, in den Kanal verschoben, den das neue Profil für sie kennt.
- Offene EQ-, DYN- und FX-Fenster schließen sich beim Umschalten.
- Beim nächsten Start ist das zuletzt aktive Profil wieder da.

Gespeichert sind die Profile unter `~/.config/jammeeter/profiles/<Name>.toml`.

## DEFAULT OUT

- **Leuchtet (an):** Der erste virtuelle Kanal (ab Werk „System“) wird zur **Standardausgabe des
  Systems**. Alle Programme ohne eigene Geräteauswahl spielen dann in den Mixer, der ganze
  Desktop-Ton läuft also durch JAMMeeter. Programme, die du einem Kanal zugeordnet hast (siehe
  [Kanalbedienung](Kanalbedienung.md)), landen auf diesem Kanal, auch die schon laufenden.
- **Aus:** Die vorherige Standardausgabe (z. B. die Lautsprecher) wird wiederhergestellt. Kannte
  JAMMeeter keine, wählt das System selbst ein Gerät. Alle Programme, die in einen virtuellen Kanal
  spielen, wechseln mit dorthin zurück. Deine Kanalzuordnungen bleiben im Profil, gelten aber nur
  bei eingeschaltetem DEFAULT OUT; bis dahin gilt die Zuordnung des Systems.
- Die Einstellung gehört zum Profil und wird beim Start wieder angewendet.
- Wird der erste virtuelle Kanal entfernt, übernimmt der nächste; ohne virtuellen Kanal gilt
  wieder die vorherige Standardausgabe.
- **Beenden** bei eingeschaltetem DEFAULT OUT gibt vorher alles zurück wie das Ausschalten: Die
  vorherige Standardausgabe wird wiederhergestellt, alle Programme wechseln zu ihr zurück. DEFAULT
  OUT selbst bleibt an, der nächste Start übernimmt den Ton wieder.

## MIDI-Lernmodus (MIDI)

Der Knopf erscheint nur, wenn MIDI eingeschaltet ist (⚙ → MIDI).

- **Klick:** Lernmodus an oder aus. Solange er an ist, leuchtet der Knopf, jedes lernbare
  Bedienelement hat einen Rahmen, und Klicks verändern keine Werte: Ein Klick wählt das Element zum
  Verknüpfen, ein Rechtsklick entfernt seine Verknüpfung. Auch **Esc** beendet den Lernmodus.
- **Maus darüber:** eine kurze Erklärung. Mehr dazu in [MIDI-Steuerung](Midi.md).

## Netzwerk-Audio (⇄ VBAN)

Das Symbol erscheint nur, wenn Netzwerk-Audio eingeschaltet ist (⚙ → Netzwerk (VBAN)).

- **Farbe:** in der Akzentfarbe aktiver Schalter (wie DEFAULT OUT an), sobald mindestens ein
  Sender oder Empfänger läuft; grau, wenn keiner läuft.
- **Maus darüber:** kurze Liste aller Sender (Bus → Adresse:Port, Streamname, Format), aller
  Empfänger (Port, Puffer, ob Formatwechsel abgefangen werden) und der ankommenden Streams mit
  dem Kanal, der sie benutzt. „(aus)“ = abgeschaltet, „(läuft nicht)“ = an, aber nicht aktiv
  (z. B. ohne Adresse).
- **Klick:** öffnet die Einstellungen auf der Seite Netzwerk (VBAN). Mehr dazu in
  [Netzwerk](Netzwerk.md).

## Ansicht (↓): normal, kompakt, ultrakompakt

Jeder Klick schaltet zur nächsten Ansicht: normal → kompakt → ultrakompakt → normal.

- **↓ grau: normal** (Standard).
- **↓ leuchtet: kompakt.** Unter jedem Fader und seiner dB-Anzeige wird alles ausgeblendet:
  - in den Eingangskanälen EQ/DYN/FX, GATE/COMP, das Color-Pad und die Programmliste,
  - in den Bussen die Latenzzeile, LIM/DELAY und M.

  Sichtbar bleiben Kopf (Name, Gerät), Pegel, Fader und die Knöpfe daneben (A1–B2, M/S, SYNC).
  Das Fenster wird um diesen Teil (270 Pixel) niedriger; die Fader der Eingangskanäle bleiben
  so lang wie vorher.
- **⇊ leuchtet: ultrakompakt.** Nur Kanalname, Pegel und Fader bleiben: auch die Geräte-/
  Formatzeile im Kopf, die Knöpfe neben dem Fader (A1–B2, M/S, SYNC) und die dB-Anzeige fallen
  weg. Das Fenster wird um weitere 58 Pixel niedriger, egal wie viele Busse es gibt. Kanäle und
  Busse werden schmaler (84 bzw. 94 Pixel: nur Pegel, Skala und Fader; ein Theme kann andere
  Breiten setzen, siehe [Themes](Themes.md#ansichten-shapecompact-und-shapeultra)).
- Zurück auf normal wird das Fenster wieder um denselben Betrag höher.
- Mit eingeschaltetem ↔ folgt die Breite den Kanalbreiten der Ansicht, sonst bleibt sie. Eine
  selbst gezogene Höhe bleibt relativ erhalten. Kompakt darf
  das Fenster bis 330 Pixel niedrig werden, ultrakompakt bis 272 (normal: 600).
- Offene Fenster (EQ, DYN, FX) bleiben offen. Öffnen lassen sie sich in den kompakten Ansichten
  nicht, weil ihre Knöpfe ausgeblendet sind.
- Maus über dem Knopf: die aktuelle Ansicht und was der nächste Klick tut.

Die Einstellung gilt für die App, nicht pro Profil, und bleibt nach einem Neustart erhalten
(`~/.config/jammeeter/window.json`).

## Fensterbreite (↔)

- **↔ leuchtet (an, Standard):** Die Fensterbreite passt sich automatisch an, sobald Kanäle
  dazukommen oder wegfallen, sodass alle Regler sichtbar sind.
- **↔ grau (aus):** Das Fenster behält die Breite, die man selbst gezogen hat, auch nach einem
  Neustart. Reicht sie nicht für alle Kanäle, lässt sich der Mixer waagerecht scrollen.
- **Breite selbst ziehen schaltet ↔ aus:** Zieht man bei leuchtendem ↔ die Fensterbreite am Rand
  größer oder kleiner, geht ↔ von selbst aus, und die gezogene Breite bleibt (auch nach einem
  Neustart). Maximieren und Wiederherstellen zählen nicht als Ziehen; die Höhe allein ändern auch
  nicht.
- Beim Wiedereinschalten springt das Fenster sofort auf die passende Breite.

Die Einstellung gilt für die App, nicht pro Profil (`~/.config/jammeeter/window.json`).

## Fensterhöhe

Das Fenster startet 670 Pixel hoch (kompakt 400, ultrakompakt 342). Höher gezogen bekommen nur die Fader mehr Platz; die
Höhe bleibt bis zum Beenden erhalten.

## Fensterposition

Das Fenster merkt sich, wo es war: Nach dem Beenden und nach dem Verstecken im Infobereich öffnet es
wieder an derselben Stelle. Ist diese Stelle nicht mehr sichtbar – ein Bildschirm wurde abgesteckt
oder seine Auflösung ist kleiner geworden –, erscheint das Fenster an einer vergleichbaren Stelle
eines vorhandenen Bildschirms (z. B. bleibt oben rechts oben rechts) und liegt ganz darauf. Ein
absichtlich teilweise außerhalb gelassenes Fenster bleibt so, solange die Bildschirme dieselben sind.

Das geht unter X11 und unter XWayland. Gespeichert in `window.json` (`position`).

In einer reinen Wayland-Sitzung dürfen Programme ihre Fenster nicht selbst platzieren. Dort stellt
der Desktop Lage und Größe wieder her, wenn er Wayland-Fenstersitzungen kennt
(`xdg-session-management`): KDE Plasma ab 6.7; Plasma 6.4–6.6 nur mit der Vorabfassung des
Protokolls, die KWin nur anbietet, wenn die Sitzung `KWIN_WAYLAND_SUPPORT_XX_SESSION_MANAGER=1`
setzt (z. B. eine Datei `~/.config/plasma-workspace/env/xx-session.sh` mit `export …=1`, danach neu
anmelden); GNOME mit einem Mutter, der es anbietet. JAMMeeter speichert nur die Sitzungs-ID, die der Desktop vergibt
(`window.json`, `wayland_session`). Desktops ohne diese Unterstützung (ältere Plasma/GNOME …)
platzieren das Fenster wie bisher selbst. Cinnamon läuft normalerweise unter X11, dort gilt die
Position oben. Der allererste Start nach der Umstellung geht auf, wo der Desktop will;
ab dann bleibt der Platz erhalten.

## Einstellungen (⚙)

⚙ öffnet die Einstellungen: links die Seiten, rechts der Inhalt (bei Bedarf scrollbar). Esc oder **X**
schließt sie.

| Seite | Inhalt |
|---|---|
| **Audio** | Takt und Puffer von PipeWire, siehe unten |
| **Oberfläche** | Sprache, Skalierung, Symbol im Infobereich, Fensterliste, Schließen, siehe unten |
| **Netzwerk (VBAN)** | Netzwerk-Audio, siehe [Netzwerk](Netzwerk.md) |
| **MIDI** | MIDI-Controller, siehe [MIDI-Steuerung](Midi.md) |
| **Plugins** | Welche Plugin-Formate (LV2, CLAP) geladen werden, siehe unten |
| **Themes** | Farbschema und Formen, siehe unten und [Themes](Themes.md) |
| **Über** | Version, Projektseite, Herkunft, Lizenz |
| **Lizenzen** | Lizenzen aller enthaltenen Teile |

### Oberfläche

| Einstellung | Bedeutung |
|---|---|
| Sprache | **Systemsprache** (Standard; die Liste zeigt, welche das ist), **English**, **Deutsch**, **Français**, **Español**, **Italiano** oder **Dansk**. Die Systemsprache kommt aus `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` oder `LANG`; gibt es dafür keine Übersetzung, erscheint JAMMeeter auf Englisch. Wirkt sofort, auch im Menü des Symbols; gespeichert in `window.json`. Bereits angezeigte Meldungen behalten ihre Sprache. |
| Skalierung | Größe des ganzen Fensters relativ zur Systemeinstellung: **100 %** (Standard) = so, wie das System skaliert, 75 % bis 200 % kleiner oder größer. Die Zeile darunter zeigt die Skalierung des Systems und das Ergebnis (z. B. System 130 % × 125 % = 162 %). Wirkt sofort; das Fenster behält seinen Inhalt und ändert seine Größe; gespeichert in `window.json` (`ui_scale`). |
| JAMMeeter beim Anmelden starten (Autostart) | JAMMeeter startet bei der Anmeldung am Desktop von selbst. Dafür legt es `~/.config/autostart/jammeeter.desktop` an, mit dem Pfad des gerade laufenden Programms; beim AppImage mit dem Pfad der `.AppImage`-Datei. Ohne Häkchen wird die Datei gelöscht. Beim automatischen Start (Option `--minimized` im Eintrag) bleibt das Fenster im Infobereich, wenn dort das Symbol eingeschaltet ist; sonst öffnet es minimiert. Gibt es das Programm aus dem Eintrag nicht mehr (z. B. weil das AppImage verschoben wurde), berichtigt JAMMeeter den Eintrag beim nächsten Start von Hand. Bei mehreren Ausgaben (Paket und AppImage) das Häkchen in der Ausgabe, die starten soll, einmal entfernen und wieder setzen. |
| Symbol im Infobereich (Tray) anzeigen | JAMMeeter-Symbol im Infobereich der Kontrollleiste. **Klick** zeigt oder versteckt das Fenster, **Rechtsklick** öffnet ein Menü mit „Fenster anzeigen/verstecken“, **Effekt-Umschalter** (siehe [Plugins → Effekt-Umschalter](Plugins.md#effekt-umschalter)) und **Beenden**. |
| Symbol | Aussehen des Symbols: **Farbig** (das Instrument-Symbol in Orange), **Einfarbig hell (für dunkle Leisten)** oder **Einfarbig dunkel (für helle Leisten)**. Die einfarbigen Varianten zeigen dasselbe Symbol in einer hellen oder dunklen Farbe, wie die übrigen Symbole im Infobereich. Wirkt sofort. |
| In der Fensterliste (Taskleiste) verstecken | Das offene Fenster erscheint nicht in der Taskleiste und nicht bei Alt+Tab; erreichbar über das Symbol. Nur mit Symbol wählbar. |
| Schließen versteckt das Fenster im Infobereich, statt zu beenden | X, Alt+F4 und „Schließen“ der Taskleiste verstecken das Fenster nur; Ton und Routing laufen weiter. Beenden über das Menü des Symbols. Nur mit Symbol wählbar. |

- Unter dem Haken steht, ob das Symbol angemeldet ist.
- **KDE Plasma und Cinnamon** zeigen das Symbol ab Werk.
- **GNOME** braucht die Erweiterung „AppIndicator and KStatusNotifierItem Support“; bei Ubuntu ist
  sie vorinstalliert und an. Fehlt sie, steht dort eine rote Meldung.
- Solange kein Symbol angemeldet ist, versteckt JAMMeeter das Fenster nie: Schließen beendet dann
  wie gewohnt, und auch der Autostart öffnet das Fenster. So kann JAMMeeter nie unerreichbar im
  Hintergrund laufen.
- **Wayland:** Wayland kennt das Verstecken aus der Fensterliste nicht. Ist die Option an, startet
  JAMMeeter deshalb über XWayland; nach dem Einschalten also einmal neu starten (die Seite weist
  darauf hin). Bei gebrochener Skalierung (z. B. 125 %) kann das Fenster unter XWayland etwas
  unscharf sein.
- Gespeichert wird das für den Benutzer (`~/.config/jammeeter/window.json`), nicht im Profil.

### Plugins

Ein Schalter je Plugin-Format. Effekte aller eingeschalteten Formate erscheinen gemeinsam im
FX-Fenster eines Kanals ([Plugins](Plugins.md#fx-fenster)); in der
Bedienung gibt es keinen Unterschied zwischen ihnen.

| Format | Ab Werk | Wo JAMMeeter sucht |
|---|---|---|
| **LV2** | an | in den üblichen LV2-Ordnern (`LV2_PATH`, `~/.lv2`, `/usr/lib/lv2` …) |
| **CLAP** | aus | `CLAP_PATH`, `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap` (mit Unterordnern) |

- Ein ausgeschaltetes Format wird **gar nicht geladen**. Seine Plugins bleiben in den Profilen,
  markiert mit „(CLAP aus)“ bzw. „(LV2 aus)“, und leiten den Ton unverändert durch, bis es wieder
  eingeschaltet ist. Ausschalten gibt den Arbeitsspeicher des Formats wieder frei.
- Der Scan läuft in einem eigenen Hilfsprozess (JAMMeeter startet sich dafür noch einmal selbst).
  Was die Plugins beim Scannen belegen, verschwindet mit diesem Prozess; Speicher im Mischpult
  brauchen nur die Plugins, die in einem Kanal stecken.
- Unter einem eingeschalteten Format steht, wie viele Plugins gefunden wurden und wie viele davon
  in einen Kanal passen. **NEU SCANNEN** liest die Ordner des Formats erneut ein, z. B. nach dem
  Installieren eines Plugins.
- CLAP-Plugins verraten erst nach dem Laden, was sie können; der erste CLAP-Scan lädt darum jedes
  einmal. JAMMeeter merkt sich das Ergebnis (`~/.config/jammeeter/plugin-cache/`) und lädt danach
  nur neue oder geänderte Dateien. Stürzt der Scan an einem Plugin ab, endet nur der Hilfsprozess;
  das Plugin wird übersprungen, der Scan läuft mit den übrigen weiter, und es wird hier aufgeführt; **NEU SCANNEN** versucht es erneut (ebenso eine
  neuere Version der Datei).
- Die Schalter gelten je Benutzer (`~/.config/jammeeter/config.toml`), nicht je Profil.

### Audio

Oben steht, womit PipeWire gerade arbeitet:

- **Verarbeitungsrate** (Abtastrate, z. B. 48 kHz), **Puffergröße** (Puffer in Frames) und
  **Pufferdauer** (dieselbe Puffergröße in Millisekunden). Ein kleinerer Puffer heißt weniger
  Verzögerung, aber mehr Last und eher Aussetzer.
- Wie viele echte Audiogeräte erkannt sind.
- **AUDIODIENSTE:** ob die Dienste PipeWire und WirePlumber laufen (über `systemctl --user`;
  ohne systemd steht dort „unbekannt“).
- **AKTUALISIEREN** liest alles neu.

Unter **PIPEWIRE-VORGABEN FÜR DIE SITZUNG** lassen sich Abtastrate und Puffergröße für die **ganze
Audiositzung** festlegen, nicht nur für JAMMeeter:

- **Abtastrate:** „PipeWire folgen“ (PipeWire entscheidet) oder eine der Raten, die PipeWire
  erlaubt.
- **Puffergröße:** „PipeWire folgen“ oder 32 bis 8192 Frames.
- **ANWENDEN** setzt die Werte sofort (PipeWire-Einstellungen `clock.force-rate` und
  `clock.force-quantum`). Sie gelten, bis PipeWire neu startet oder man sie zurücksetzt.
- **PIPEWIRE FOLGEN** hebt beide Vorgaben wieder auf.
- **Diese Vorgaben beim Start von JAMMeeter setzen:** JAMMeeter setzt die Werte bei jedem Start
  erneut (gespeichert in `~/.config/jammeeter/audio-settings.json`).

Braucht das Werkzeug `pw-metadata` (Paket von PipeWire). Fehlt es, steht eine Fehlermeldung unter
den Knöpfen.

## Themes (Farbschemata)

Unter **⚙ → Themes** zeigt jede Kachel ein Farbschema in seinen eigenen Farben. Ein Klick
wechselt sofort, ohne Neustart:

- **Dark Amber** – Standard, das gewohnte Aussehen.
- **Dark Blue** – dunkel, blauer Akzent, Bedienung türkis.
- **Graphite Green** – neutrales Grau, grüner Akzent.
- **Light** – hell, für helle Umgebungen.
- **High Contrast** – Schwarz/Weiß mit kräftigen Rändern, für schlechte Sicht.
- **Starship Console** – Raumschiff-Konsole auf dunkelgrauem Grund mit farbigen Rahmenbalken,
  Pillenknöpfen, Pegeln als Blockkette, Reitern als Farbblöcken und schmaler Schrift.

Darunter stehen unter **EIGENE THEMES** die eigenen Themes aus `~/.config/jammeeter/themes/`, mit
den Knöpfen **EXPORTIEREN**, **ORDNER ÖFFNEN** und **NEU LADEN** (siehe [Themes](Themes.md)). Ein Theme
kann neben Farben auch Formen festlegen: Fader, Drehregler, Pegelanzeige, Knöpfe, Rahmen und die
Breite der Kanäle. Ändert sich die Breite, passt sich das Fenster an (außer ↔ ist aus).

Das Theme gilt für die App, nicht pro Profil, und bleibt nach einem Neustart erhalten
(`~/.config/jammeeter/window.json`, Feld `theme`).

## Über und Lizenzen

**⚙ → Über** zeigt Version, Projektseite (<https://github.com/Blacki73/JamMeeter>) und Lizenz
von JAMMeeter (GNU GPL v3 oder später), die Herkunft aus LinuxMeeter und den Hinweis auf die
KI-gestützte Entwicklung. **GPL ÖFFNEN** öffnet den Lizenztext.

**⚙ → Lizenzen** listet alles, was JAMMeeter von anderen enthält oder benutzt:

- die mitgelieferte Schrift Antonio (SIL Open Font License 1.1),
- den LV2-Host lilv mit serd, sord, sratom und zix (ISC; im AppImage enthalten),
- PipeWire, WirePlumber und die Grafikbibliotheken (vom System, nicht mitgeliefert),
- alle eingebauten Rust-Pakete mit Version und Lizenz.

**ÖFFNEN** bzw. **ALLE LIZENZTEXTE ÖFFNEN** legen den Text unter `~/.cache/jammeeter/` ab und
öffnen ihn im Standardprogramm für Textdateien. Dieselben Texte liegen nach der Installation unter
`/usr/share/doc/jammeeter/` (`copyright`, `THIRD-PARTY-LICENSES.txt`, `fonts/Antonio-OFL.txt`).
