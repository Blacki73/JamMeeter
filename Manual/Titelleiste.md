# Titelleiste

Von links nach rechts: Name, **Profil**, **DEFAULT OUT**, **AUTOSTART**, **↕** (Kompaktansicht),
**↔** (Fensterbreite), **⚙** (Einstellungen mit den Seiten Audio, Netzwerk-Audio – siehe [Netzwerk](Netzwerk.md) –, Themes, About und Lizenzen) und
die Fensterknöpfe.

## Profile

Ein Profil speichert alle Mixer-Einstellungen:

- die Kanäle (Hardware und virtuell) mit Namen, Geräten, Fadern, Stumm, Ausgängen A1–B2,
  SYNC;
- EQ, Gate, Kompressor, Color-Pad und die eigenen Plugins (FX) mit ihren Werten;
- die Ausgänge mit ihren Geräten, Fadern, Limitern und Verzögerungen;
- DEFAULT OUT und welches Programm in welchem Kanal spielt.

Änderungen werden laufend im aktiven Profil gespeichert; es gibt keinen Speichern-Knopf.

Ein Klick auf den Profilnamen öffnet die Liste:

| Aktion | So geht es |
|---|---|
| Umschalten | auf einen Namen klicken. Der Mixer wird nach dem Profil neu aufgebaut. |
| Neues Profil | **+ Neues Profil (Grundkonfiguration)**, Namen eingeben, Enter oder OK. Das neue Profil sieht aus wie beim allerersten Start (Mic, System, Music, Chat; A1/A2 auf den erkannten Ausgängen) und wird sofort aktiv. |
| Kopieren | **KOPIEREN** neben einem Profil, Namen eingeben. Die Kopie wird aktiv. Das aktive Profil wird so kopiert, wie es gerade eingestellt ist. |
| Umbenennen | **UMBENENNEN**, neuen Namen eingeben. |
| Löschen | **×**, dann **Löschen** bestätigen. Wird das aktive Profil gelöscht, schaltet LinuxMeeter auf das erste andere um. Das letzte Profil lässt sich nicht löschen. |

- Esc oder ein Klick neben die Liste schließt sie.
- Namen: 1–40 Zeichen, ohne `/` und `\`, nicht mit einem Punkt am Anfang, nicht doppelt.
  Sonst erscheint eine rote Meldung in der Liste.
- Beim Umschalten laufen Programme weiter, wenn es ihren Kanal im neuen Profil unter gleicher
  Nummer und gleichem Namen gibt. Sonst landen sie kurz auf einem anderen Gerät und werden dann,
  wie beim Start, in den Kanal verschoben, den das neue Profil für sie kennt.
- Offene EQ-, DYN- und FX-Fenster schließen sich beim Umschalten.
- Beim nächsten Start ist das zuletzt aktive Profil wieder da.

Gespeichert sind die Profile unter `~/.config/linuxmeeter/profiles/<Name>.toml`.

## Kompaktansicht (↕)

- **↕ leuchtet (an):** Unter jedem Fader und seiner dB-Anzeige wird alles ausgeblendet:
  - in den Eingangskanälen EQ/DYN/FX, GATE/COMP, das Color-Pad und die Programmliste,
  - in den Bussen die Latenzzeile, LIM/DELAY und M.

  Sichtbar bleiben Kopf (Name, Gerät), Pegel, Fader und die Knöpfe daneben (A1–B2, M/S, SYNC).
  Das Fenster wird um diesen Teil (270 Pixel) niedriger; die Fader der Eingangskanäle bleiben
  so lang wie vorher.
- **↕ grau (aus, Standard):** normale Ansicht; das Fenster wird wieder um denselben Betrag höher.
- Die Breite ändert sich nicht. Eine selbst gezogene Höhe bleibt relativ erhalten (kompakt
  270 Pixel niedriger). Kompakt darf das Fenster bis 330 statt 600 Pixel niedrig werden.
- Offene Fenster (EQ, DYN, FX) bleiben offen. Öffnen lassen sie sich in der Kompaktansicht nicht,
  weil ihre Knöpfe ausgeblendet sind.

Die Einstellung gilt für die App, nicht pro Profil, und bleibt nach einem Neustart erhalten
(`~/.config/linuxmeeter/window.json`).

## Fensterbreite (↔)

- **↔ leuchtet (an, Standard):** Die Fensterbreite passt sich automatisch an, sobald Kanäle
  dazukommen oder wegfallen, sodass alle Regler sichtbar sind.
- **↔ grau (aus):** Das Fenster behält die Breite, die man selbst gezogen hat, auch nach einem
  Neustart. Reicht sie nicht für alle Kanäle, lässt sich der Mixer waagerecht scrollen.
- Beim Wiedereinschalten springt das Fenster sofort auf die passende Breite.

Die Einstellung gilt für die App, nicht pro Profil (`~/.config/linuxmeeter/window.json`).

## Fensterhöhe

Das Fenster startet 670 Pixel hoch (in der Kompaktansicht 400). Höher gezogen bekommen nur die Fader mehr Platz; die
Höhe bleibt bis zum Beenden erhalten.

## Themes (Farbschemata)

Unter **⚙ → Themes** zeigt jede Kachel ein Farbschema in seinen eigenen Farben. Ein Klick
wechselt sofort, ohne Neustart:

- **Dark Amber** – Standard, das gewohnte Aussehen.
- **Dark Blue** – dunkel, blauer Akzent, Bedienung türkis.
- **Graphite Green** – neutrales Grau, grüner Akzent.
- **Light** – hell, für helle Umgebungen.
- **High Contrast** – Schwarz/Weiß mit kräftigen Rändern, für schlechte Sicht.
- **Starship Console** – Raumschiff-Konsole mit farbigen Rahmenbalken, Pillenknöpfen und
  schmaler Schrift.

Das Theme gilt für die App, nicht pro Profil, und bleibt nach einem Neustart erhalten
(`~/.config/linuxmeeter/window.json`, Feld `theme`). Eigene Themes als Datei: siehe
[Themes](Themes.md).

## About und Lizenzen

**⚙ → About** zeigt Version, Projektseite und Lizenz von LinuxMeeter (GNU GPL v3 oder später);
**GPL ÖFFNEN** öffnet den Lizenztext.

**⚙ → Lizenzen** listet alles, was LinuxMeeter von anderen enthält oder benutzt:

- die mitgelieferte Schrift Antonio (SIL Open Font License 1.1),
- den LV2-Host lilv mit serd, sord, sratom und zix (ISC; im AppImage enthalten),
- PipeWire, WirePlumber und die Grafikbibliotheken (vom System, nicht mitgeliefert),
- alle eingebauten Rust-Pakete mit Version und Lizenz.

**ÖFFNEN** bzw. **ALLE LIZENZTEXTE ÖFFNEN** legen den Text unter `~/.cache/linuxmeeter/` ab und
öffnen ihn im Standardprogramm für Textdateien. Dieselben Texte liegen nach der Installation unter
`/usr/share/doc/linuxmeeter/` (`copyright`, `THIRD-PARTY-LICENSES.txt`, `fonts/Antonio-OFL.txt`).
