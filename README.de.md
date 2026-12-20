<img src="Assets/TitlebarLogoText.svg" alt="JAM|Meeter" height="64">

# Just Another (vibecoded) Mixer | Meeter

[English](README.md) | **Deutsch**

Ein virtueller Audio-Mixer für Linux im Stil von VoiceMeeter, ganz in Rust, direkt auf **PipeWire**.

Mikrofone, Line-Eingänge und beliebige Programme laufen durch Kanäle mit Gate, Kompressor und EQ und
landen auf Ausgängen: auf echter Hardware (Lautsprecher, Kopfhörer) oder als **virtuelle Mikrofone**,
die Discord, OBS, ein Browser oder jedes Aufnahmeprogramm auswählen kann.

![JAMMeeter](docs/screenshot.png)

![Plugins](docs/screenshot-compact-view2.png)

> **Vibecoded – mit KI entwickelt:**
>
> - JAMMeeter entsteht größtenteils im Dialog mit einer KI (Claude Code von Anthropic). Schon das
>   Original LinuxMeeter wurde KI-gestützt geschrieben. Commits mit KI-Anteil tragen den Vermerk
>   `Co-Authored-By: Claude …`.
> - Der Code wird durch automatische Tests (auch mit echtem PipeWire-Audio) und durch Ausprobieren
>   geprüft, aber **nicht Zeile für Zeile von Fachleuten durchgesehen**. Jede Änderung steht mit
>   Anlass und Tests in [`docs/projektumwandlung-protokoll.txt`](docs/projektumwandlung-protokoll.txt).
> - Dreh Kopfhörer und Lautsprecher beim ersten Ausprobieren leise: Ein Fehler im Mixer kann laut
>   werden. Wie bei jeder GPL-Software gibt es keine Gewährleistung.
> - Das Projekt ist jung: Fehler bitte als Issue melden, am besten mit Diagnose-Log (siehe
>   [Fehler melden](#fehler-melden)).

## Funktionen

### Kurzübersicht

- Erweiterbare Eingangskanäle: Hardware-Eingänge und virtuelle Kanäle.
- Mehrkanal bis Surround 7.2, mit Upmix und Downmix.
- Eingebaute Effekte je Kanal: Gate, Kompressor, 15-Band-EQ.
- Plugins je Kanal, mit eingebauten Plugin-Hosts (einzeln einschaltbar):
  - LV2
  - CLAP, mit dem mitgelieferten Plugin JAM Voice Changer.
- Senden und Zurückholen zu externen Plugin-Hosts (z. B. Carla).
- FX-Presets: Plugin-Ketten speichern und in jeden Kanal laden.
- Effekt-Umschalter als eigenes Fenster: die FX-Presets aller Kanäle mit einem Klick umschalten.
- Erweiterbare Busse.
- Netzwerk-Audio (VBAN).
- MIDI-Steuerung mit Lernmodus.
- Schnelle Übernahme des Standard-Ausgangs.
- Mehrsprachig: Englisch, Deutsch, Französisch, Spanisch, Italienisch und Dänisch.
- Mixer-Profile: verschiedene Einstellungen speichern.
- Themes.

### Details

- **Eingangskanäle**
  - _Hardware_: echte Aufnahmegeräte (Mikrofon, Line-In, Audio-Interface, auch „Pro Audio“-Profile).
  - _Virtuell_: erscheinen im System als Ausgabegeräte, in die Programme spielen. Ab Werk gibt es
    System, Music und Chat. Programme und einzelne Streams (z. B. ein Browser-Tab) lassen sich per
    Ziehen einem Kanal zuweisen; JAMMeeter merkt sich die Zuordnung.
- **Eingebaute Effekte pro Kanal, ohne Plugins:** Gate (mit Range und Hold), Kompressor mit
  Kennlinien-Editor, 15-Band-EQ mit Live-Spektrum, ein Color-Pad für die Stimmfarbe und Presets.

  ![EQ](docs/screenshot-eq.png)

  ![Dynamik](docs/screenshot-dyn.png)

- **Eigene LV2- und CLAP-Plugins pro Kanal (FX)**, siehe [Plugins](Manual/de/Plugins.md):
  - Installierte LV2-Effekte (z. B. LSP, Calf) und CLAP-Effekte lassen sich vor dem Fader
    einhängen, umsortieren und einzeln umgehen; beide Formate funktionieren gleich, CLAP wird
    unter ⚙ → Plugins eingeschaltet.
  - Gate, Kompressor und EQ stehen in derselben Kette und lassen sich zwischen die Plugins
    schieben.
  - FX-Presets speichern die Plugin-Kette eines Kanals mit allen Einstellungen und laden sie in
    jeden Kanal jedes Profils. Der **Effekt-Umschalter** (eigenes Fenster, aus dem Menü des
    Infobereichs) zeigt alle Kanäle nebeneinander und schaltet ihre Presets mit einem Klick.
    <img src="docs/screenshot-effect-switcher.png" width="520">
  - Das Originalfenster eines Plugins lässt sich öffnen; seine Latenz wird ausgeglichen.
  - Nach einem Absturz startet JAMMeeter mit ausgeschalteten Plugins.
  - **JAM Voice Changer** (mitgeliefert, CLAP): verändert die Stimme im Mikrofonkanal, gewählt
    aus einer Liste mit 24 Stimmen: von Maus, Streifenhörnchen und Dunklem Lord über Großen
    Roboter, Sprachcomputer und Alien bis Walkie-Talkie, Polizeifunk, Megafon und alter
    Rundfunkansprache. Wird mit dem Profil und in FX-Presets gespeichert, siehe
    [Plugins](Manual/de/Plugins.md#jam-voice-changer).
  - **Externe Plugin-Hosts:** Ein externer Insert schickt den Kanal an ein anderes Programm
    (z. B. Carla, für VST2/VST3-, LADSPA- oder Windows-Plugins) und spielt dessen Rückweg;
    MESSEN ermittelt die Rundreise. Andere Programme können auch Ziel eines A-Busses und Quelle
    eines Hardware-Kanals sein (Aux-Weg).

  ![Plugins](docs/screenshot-plugins.png)

![Plugins](docs/screenshot-cardinal.png)

- **Busse:**
  - A1, A2 … gehen auf Hardware-Ausgänge, B1, B2 … sind virtuelle Mikrofone.
  - Vier Busse ab Werk, bis zu acht; jeder Bus hat einen Limiter.
  - Pro Kanal schalten A1 … B2 das Routing; dazu Mute, Solo und Pegelanzeige mit Peak-Hold und
    Clip-Anzeige.
- **Mehrkanal:** Kanäle und Busse von Mono bis 7.1, automatisch nach dem Gerät oder fest
  eingestellt, mit Downmix und Upmix (Stereo → Surround).
- **Netzwerk-Audio (VBAN):** Busse an andere Rechner senden (auch an Voicemeeter unter Windows) und
  Streams als Eingangskanal empfangen.
  ![Plugins](docs/screenshot-vban.png)

![Plugins](docs/screenshot-vban2.png)

- **MIDI-Steuerung:** Fader, Regler, Tasten und Pads beliebiger MIDI-Controller im Lernmodus
  verknüpfen: Element anklicken, am Gerät eines bewegen. Die Verknüpfungen gehören zum Profil; Soft
  Takeover verhindert springende Fader.

  ![MIDI-Lernmodus](docs/screenshot-midi-learn.png)

- **Standardausgang übernehmen:** Mit einem Klick (DEFAULT OUT) wird der System-Kanal zum
  Standardausgang, und der gesamte Desktop-Ton läuft durch den Mixer.
- **Sechs Sprachen:** Englisch, Deutsch, Französisch, Spanisch, Italienisch und Dänisch; die Oberfläche folgt der Systemsprache (ohne Übersetzung Englisch) und
  lässt sich unter ⚙ → Oberfläche von Hand umstellen.
- **Symbol im Infobereich:** wahlweise ein Symbol im Infobereich (KDE, Cinnamon, GNOME mit der
  AppIndicator-Erweiterung); Schließen kann das Fenster dorthin verstecken, der Ton läuft weiter.

  **Hinweis zu „In der Fensterliste verstecken“ in einer Wayland-Sitzung:** Das Verstecken aus der
  Fensterliste geht nur unter X11, mit dieser Option startet JAMMeeter deshalb über **XWayland**.
  Das hat zwei Folgen: Das Ändern der Fenstergröße ist spürbar weniger flüssig als nativ unter
  Wayland, dafür öffnet das Fenster zuverlässig wieder an seiner letzten Position. Ohne die Option
  läuft JAMMeeter nativ unter Wayland (flüssiger); die Position stellt dann nur ein Desktop wieder
  her, der Wayland-Fenstersitzungen kennt (`xdg-session-management`: KDE Plasma ab 6.7, unter
  6.4–6.6 nur mit `KWIN_WAYLAND_SUPPORT_XX_SESSION_MANAGER=1`; GNOME je nach Mutter-Version), sonst
  platziert der Desktop das Fenster selbst. Siehe [Titelleiste](Manual/de/Titelleiste.md#fensterposition).

- **Profile:** Alles wird unter `~/.config/jammeeter/` als TOML gespeichert und beim Start
  wiederhergestellt. Profile lassen sich anlegen, kopieren und im Betrieb umschalten.
- **Themes:** Sieben eingebaute Themes (u. a. Light und High Contrast) und eigene Themes als
  TOML-Datei, mit Farben und Formen bis hin zu Fader, Reglern, Pegelanzeige und Kanalbreite.
  Beispiele liegen in [`Manual/themes/`](Manual/themes):

![Plugins](docs/screenshot-themes.png)

| Voicemeeter Style (Benutzer-Theme)                          | Starship Console (eingebaut)                            |
| ----------------------------------------------------------- | ------------------------------------------------------- |
| ![Voicemeeter Style](docs/screenshot-theme-voicemeeter.png) | ![Starship Console](docs/screenshot-theme-starship.png) |

- **Sauber:** Alle Effekte laufen in einem einzigen PipeWire-Knoten. Nach dem Beenden bleibt kein
  virtuelles Gerät zurück.

## Voraussetzungen

- Linux mit **PipeWire ≥ 1.0** und **WirePlumber**. `pipewire-pulse` wird empfohlen, damit auch
  PulseAudio-Programme in die Kanäle spielen.
- **liblilv** (Host für die eigenen LV2-Plugins).
- Optional: `lsp-plugins-lv2` oder andere LV2-Effekte bzw. CLAP-Effekte für den FX-Knopf.
- Referenzplattform ist **Ubuntu 26.04 LTS** (PipeWire 1.6, WirePlumber 0.5).

## Installation

Fertige Pakete gibt es auf der [Release-Seite](https://github.com/Blacki73/JamMeeter/releases)
(gebaut auf Ubuntu 24.04). Du kannst sie auch aus dem Quellcode bauen (`make release`, siehe
[BUILD.md](BUILD.md)):

| Paket                                      | Für                                                                           |
| ------------------------------------------ | ----------------------------------------------------------------------------- |
| `jammeeter_<version>_amd64.deb`            | Ubuntu 24.04 LTS und neuer: `sudo apt install ./jammeeter_*.deb`              |
| `JAMMeeter-<version>-x86_64.AppImage`      | x86_64-Distributionen mit glibc ≥ 2.39                                        |
| `JAMMeeter-<version>-x86_64.flatpak`       | jede Distribution mit Flatpak: `flatpak install --user ./JAMMeeter-*.flatpak` |
| [`packaging/PKGBUILD`](packaging/PKGBUILD) | Arch / Manjaro: `makepkg -si` im Ordner `packaging/`                          |

Ohne Paket, direkt aus dem Quellcode:

```sh
git clone https://github.com/Blacki73/JamMeeter.git
cd JamMeeter
make install-app          # baut und installiert nach ~/.local (ohne root)
jammeeter
```

Die nötigen Build-Pakete (Rust, Clang, PipeWire-, lilv- und Wayland-Header) stehen in
[BUILD.md](BUILD.md). Das [`Containerfile`](Containerfile) bringt eine fertige Ubuntu-26.04-Umgebung
mit.

**Flatpak:** Plugins des Systems sind in der Sandbox nicht sichtbar; sie kommen als
Flathub-Erweiterungen, z. B. `flatpak install flathub org.freedesktop.LinuxAudio.Plugins.LSP//26.08`.
Die Profile liegen in `~/.var/app/io.github.Blacki73.JamMeeter/config/jammeeter`, getrennt von
einer nativen Installation. Mehr in [packaging/README.md](packaging/README.md#flatpak).

**Von LinuxMeeter umsteigen:** Beim ersten Start übernimmt JAMMeeter `~/.config/linuxmeeter`
(Profile, Themes, Fenster) und einen eingeschalteten Autostart-Eintrag.

## Bedienung

Das Handbuch liegt in [`Manual/de/`](Manual/de/README.md):

- [Titelleiste](Manual/de/Titelleiste.md): Profile, Fenstergröße, Einstellungen, Symbol im Infobereich.
- [Kanalbedienung](Manual/de/Kanalbedienung.md): Kanäle, Busse, Routing, EQ, Dynamik, Surround.
- [Plugins und Effektkette](Manual/de/Plugins.md): FX-Fenster, LV2/CLAP-Plugins, Reihenfolge der
  Kette, FX-Presets, externe Hosts (Senden und Zurückholen).
- [Netzwerk](Manual/de/Netzwerk.md): VBAN senden und empfangen.
- [MIDI-Steuerung](Manual/de/Midi.md): MIDI-Controller und Lernmodus.
- [Themes](Manual/de/Themes.md): Themes wählen und selbst schreiben.
- [Pegelanzeige](Manual/de/Pegelanzeige.md): Was die Pegelanzeige zeigt.

Das englische Handbuch liegt in [`Manual/`](Manual/README.md).

## Entwicklung

Alles läuft über das `Makefile` (`make` ohne Ziel listet alle Ziele):

```sh
make app          # GUI im Debug-Build gegen den laufenden PipeWire-Graphen
make test         # Unit-Tests, ohne Audiosystem
make test-audio   # Integrationstests gegen einen privaten Wegwerf-PipeWire-Daemon
make build        # Release-Binary nach target/release/gui2
make release      # .deb und AppImage nach dist/
```

Aufbau:

| Crate                | Aufgabe                                                        |
| -------------------- | -------------------------------------------------------------- |
| `crates/lm-protocol` | Gemeinsame Typen zwischen Engine und GUI                       |
| `crates/lm-engine`   | Der gesamte PipeWire-Code, läuft auch ohne GUI (`make graph`)  |
| `crates/lm-dsp`      | Eingebaute Effekte: Gate, Kompressor, EQ, Limiter, Up-/Downmix |
| `crates/lm-host`     | LV2- und CLAP-Host für eigene Plugins                          |
| `crates/gui2`        | Die Oberfläche mit [iced](https://iced.rs)                     |

Mehr Details: [BUILD.md](BUILD.md) und [CLAUDE.md](CLAUDE.md) (Architektur und Konventionen).

## Fehler melden

Bitte ein Issue auf <https://github.com/Blacki73/JamMeeter/issues> anlegen. Hilfreich sind:

- die Ausgabe von `jammeeter --verbose`;
- ein Diagnose-Log: `LM_DIAG=1 jammeeter` schreibt `jammeeter-diag-<Zeit>.log` ins aktuelle
  Verzeichnis (PipeWire- und WirePlumber-Zustand).

## Herkunft und Lizenz

JAMMeeter ist eine veränderte Weiterentwicklung von
[LinuxMeeter](https://github.com/dslapelis/linuxmeeter) von Daniel Slapelis. Teile der Engine und
des Protokolls stammen noch von dort. Seit 2026 wurde das Projekt auf eine native Rust-Oberfläche
und eingebaute Effekte umgebaut.

Lizenz: **GNU General Public License v3.0 oder später** ([LICENSE](LICENSE)).

- Die eingebaute Schrift Antonio steht unter der SIL Open Font License 1.1.
- Die Lizenzen aller eingebauten Rust-Pakete stehen in
  [`crates/gui2/assets/licenses/THIRD-PARTY-LICENSES.txt`](crates/gui2/assets/licenses/THIRD-PARTY-LICENSES.txt)
  und im Programm unter ⚙ → Lizenzen.

„VoiceMeeter“ ist eine Marke von VB-Audio Software. JAMMeeter steht in keiner Verbindung zu
VB-Audio.
