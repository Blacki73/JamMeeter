# Titelleiste

Von links nach rechts: Name, **Profil**, **DEFAULT OUT**, **AUTOSTART**, **↔** (Fensterbreite),
**⚙** (Audio-Einstellungen) und die Fensterknöpfe.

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

## Fensterbreite (↔)

- **↔ leuchtet (an, Standard):** Die Fensterbreite passt sich automatisch an, sobald Kanäle
  dazukommen oder wegfallen, sodass alle Regler sichtbar sind.
- **↔ grau (aus):** Das Fenster behält die Breite, die man selbst gezogen hat, auch nach einem
  Neustart. Reicht sie nicht für alle Kanäle, lässt sich der Mixer waagerecht scrollen.
- Beim Wiedereinschalten springt das Fenster sofort auf die passende Breite.

Die Einstellung gilt für die App, nicht pro Profil (`~/.config/linuxmeeter/window.json`).

## Fensterhöhe

Das Fenster startet 670 Pixel hoch. Höher gezogen bekommen nur die Fader mehr Platz; die
Höhe bleibt bis zum Beenden erhalten.
