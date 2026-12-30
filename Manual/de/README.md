<img src="../../Assets/TitlebarLogoText.svg" alt="JAM|Meeter" height="64">

# Handbuch

[English](../README.md) | **Deutsch**

Bedienungsanleitung für den Mixer. Die Kapitel beschreiben jeweils einen Teil der Oberfläche.

JAMMeeter zeigt seine Oberfläche auf Englisch, Deutsch, Französisch, Spanisch, Italienisch oder Dänisch: Es folgt der Systemsprache, ohne
Übersetzung dafür gilt Englisch. Die Sprache lässt sich auch von Hand wählen (⚙ → **Oberfläche** →
**Sprache**, siehe [Titelleiste](Titelleiste.md)). Dieses Handbuch zitiert die deutschen
Beschriftungen.

JAMMeeter hieß bis Dezember 2026 LinuxMeeter. Beim ersten Start übernimmt es die bisherigen
Einstellungen (Profile, Themes, Fenster) aus `~/.config/linuxmeeter` nach `~/.config/jammeeter`
und ersetzt einen eingeschalteten Autostart-Eintrag. Das Programm heißt jetzt `jammeeter`.

JAMMeeter ist eine veränderte Weiterentwicklung von [LinuxMeeter](https://github.com/dslapelis/linuxmeeter)
von Daniel Slapelis und steht wie das Original unter der GNU GPL v3 (oder später). Herkunft und
Lizenzen stehen auch unter ⚙ → Über und ⚙ → Lizenzen.

JAMMeeter wird mit KI-Unterstützung entwickelt (Claude Code), wie schon LinuxMeeter. Der Code wird
durch automatische Tests und Ausprobieren geprüft, aber nicht Zeile für Zeile von Fachleuten
durchgesehen. Kopfhörer und Lautsprecher beim ersten Ausprobieren deshalb leise stellen; Fehler
bitte melden (siehe das README im Projekt).

Aus einem Terminal gestartet, zeigt `jammeeter` nur wenige Statuszeilen (Profil, Geräte,
Audio-Takt, Plugins, Netzwerk) sowie Warnungen und Fehler. `jammeeter --verbose` zeigt alles,
`jammeeter --debug` noch mehr; das hilft bei Fehlerberichten. `jammeeter --help` listet die
Optionen.

| Kapitel                             | Inhalt                                                                                                                                                                                                                                                         |
| ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Titelleiste](Titelleiste.md)       | Profile (umschalten, neu, kopieren, umbenennen, löschen), DEFAULT OUT, MIDI-Lernmodus, VBAN-Symbol, Ansichten (normal, kompakt, ultrakompakt), Fensterbreite und -höhe, Einstellungen (Audio, Oberfläche mit Sprache, Skalierung, Autostart und Symbol im Infobereich, MIDI, Themes, About, Lizenzen) |
| [Kanalbedienung](Kanalbedienung.md) | Eingangskanäle und Ausgänge: Kanäle und Busse hinzufügen/entfernen, Programme und einzelne Tabs Kanälen zuweisen, Fader, A1… B1…, M/S, EQ, DYN, GATE/COMP, Color-Pad, EQ- und DYN-Fenster, LIM, Kanalformat und Surround, Upmix                                |
| [Plugins und Effektkette](Plugins.md) | FX-Fenster: LV2- und CLAP-Plugins (interner Host), Reihenfolge der Kette mit GATE/COMP/EQ, Plugin-Fenster, Last und Absturzschutz, Latenz, Zustand der Plugins, FX-Presets, Effekt-Umschalter (eigenes Fenster aus dem Menü des Infobereichs), JAM Voice Changer (Stimmenverzerrer: Maus, Dunkler Lord, Radio …), was in Profilen und Presets gespeichert wird, externe Hosts wie Carla (externer Insert, Aux-Weg) |
| [Netzwerk](Netzwerk.md)             | Netzwerk-Audio (VBAN): Busse an andere Rechner senden, Streams empfangen und als Kanal nutzen, NET-Knopf, Firewall, Voicemeeter                                                                                                                                |
| [MIDI-Steuerung](Midi.md)           | Fader, Regler und Pads eines MIDI-Controllers verknüpfen (Lernmodus), Arten, Soft Takeover, Einstellungsseite MIDI, Geräte                                                                                                                                     |
| [Themes](Themes.md)                 | Farbschemata wählen, eigene Themes als Datei anlegen: Farben, Formen (Fader, Regler, Pegelanzeige, Kanalbreite), Beispiele, Fehler, alle Farbrollen                                                                                                            |
| [Pegelanzeige](Pegelanzeige.md)     | Was der Meter neben jedem Fader anzeigt, wie man ihn abliest, Darstellungsstile                                                                                                                                                                                |
