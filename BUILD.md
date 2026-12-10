# JAMMeeter bauen, testen und ausführen

Einstiegspunkt ist immer das `Makefile`; `make` ohne Ziel listet alle Ziele.
Referenzplattform ist **Ubuntu 26.04 LTS** (PipeWire 1.6, WirePlumber 0.5).

## 1. Umgebung

### Variante A: Container (empfohlen)

Das `Containerfile` enthält alles für Bauen, Tests und Paketbau.

```sh
podman build -t jammeeter-dev -f Containerfile .
podman run --rm -it -v "$PWD":/workspace:Z jammeeter-dev
```

Im Container kann die App gebaut und getestet werden. Zum Bedienen der GUI
mit echtem Ton gehört sie aufs eigene System (Variante B).

### Variante B: direkt auf Ubuntu 26.04

```sh
sudo apt install build-essential pkg-config clang libclang-dev \
    libpipewire-0.3-dev libspa-0.2-dev libasound2-dev liblilv-dev \
    libxkbcommon-dev libwayland-dev libfontconfig1-dev \
    pipewire wireplumber pipewire-pulse pulseaudio-utils
curl -sSf https://sh.rustup.rs | sh     # Rust (stable)
```

Andere Distributionen: dieselben Pakete unter ihren Namen. `liblilv-dev` ist
Pflicht: Die App lädt damit die eigenen LV2-Plugins pro Kanal (FX-Knopf,
crates/lm-host). `pkg-config lilv-0` muss funktionieren (Arch: `lilv`,
Fedora/openSUSE: `lilv-devel`). Gate, Kompressor, EQ und Limiter sind
eingebaut und brauchen keine Plugins. `lsp-plugins-lv2` ist optional für die App
(fertige Effekte zum Einfügen), aber nötig für die Tests von lm-host und die
Plugin-Audiotests (`make test-audio`).

## 2. Debug-Ausführung

```sh
make app                          # GUI (Debug-Build) gegen den laufenden PipeWire-Graphen
                                  # Konsole: nur Statuszeilen, Warnungen, Fehler
make app ARGS=--verbose           # alle Infos auf der Konsole (wie `jammeeter -v`)
make app ARGS=--debug             # zusätzlich Debug-Ausgaben von JAMMeeter
make app LOG=debug                # beliebiger RUST_LOG-Filter (übersteuert ARGS)
make app LOG=lm_engine=debug      # nur die Engine ausführlich
make app LM_DIAG=1                # plus Diagnose-Log
```

`LM_DIAG=1` schreibt zusätzlich `jammeeter-diag-<UTC>.log` ins aktuelle
Verzeichnis. Die Datei enthält Engine-Logs und System-Schnappschüsse: pactl,
pw-dump, pw-top, wpctl und das WirePlumber-Journal. Die Schnappschüsse kommen
nach 5 s, nach 20 s und danach jede Minute. Diese Datei bitte an Fehlerberichte
anhängen.

`lm-engine`, `pipewire` und `libspa` werden auch im Debug-Profil optimiert
gebaut. Sonst reißt der Ton ab.

### Ohne GUI (Engine-REPL mit echtem Audio)

```sh
make graph    # die echte Engine ohne Fenster: state, route 1 a1 0, gain 1 -6, mute 1 1, meters 1, q
```

`make graph` lädt und speichert das zuletzt benutzte Profil wie die App.

### Werkzeuge zum Nachsehen

```sh
pw-dump | grep '"lm\.'          # nach dem Beenden müssen 0 lm.*-Knoten übrig sein
pw-link -l                      # Verbindungen
pw-top                          # Last, Quantum, Xruns
pw-record --target lm.bus.b1 out.wav
```

## 3. Tests

| Befehl | Was | Braucht |
|---|---|---|
| `make test` | Unit-Tests aller Crates | `lsp-plugins-lv2` nur für die Tests von lm-host |
| `make test-audio` | Integrationstests mit echtem PipeWire, den eingebauten Effekten und einem LSP-EQ als eigenem Plugin | `pipewire`, `lsp-plugins-lv2` installiert |
| `make test-all` | beides | |
| `make check` | `cargo check` über alles | |
| `make clippy` | Lints | |
| `make fmt-check` / `make fmt` | Formatierung prüfen / anwenden | |

`make test-audio` startet über `scripts/with-test-daemon.sh` einen
**privaten** PipeWire-Daemon mit:

- eigenem Socket im Temp-Verzeichnis,
- einem Null-Sink,
- keinem Session-Manager,
- umgeleitetem `XDG_CONFIG_HOME`.

Die laufende Audiositzung und die Profile unter `~/.config/jammeeter` bleiben
dadurch unberührt. Die Tests messen echte Pegel, zum Beispiel: 0,5-Sinus = −6,02 dBFS,
−12 dB Gain = 12 dB weniger. Sie laufen nacheinander (`--test-threads=1`).

Einzelne Tests oder Gruppen:

```sh
# nur die Einzelnode-Engine (mixer_*)
./scripts/with-test-daemon.sh cargo test -p lm-engine --test audio -- --ignored --test-threads=1 mixer

# ein Unit-Test
cargo test -p lm-protocol eq_defaults
```

Ein bloßes `cargo test -- --ignored` bricht absichtlich sofort ab: ohne den
privaten Daemon würden die Tests Geräte in der eigenen Audiositzung anlegen.

Manuell bleibt alles, was Ohren und echte Hardware braucht: Klangqualität,
Geräteerkennung und das Zusammenspiel mit WirePlumber.

## 4. Release-Build

```sh
make build        # optimiertes Binary: target/release/gui2
make run          # dieses Binary starten (LOG=…, ARGS=… wie bei make app)
```

### Pakete

```sh
make release                    # Build + alle Pakete nach dist/
make release PACKAGES=deb       # nur bestimmte Formate (deb, appimage)
make deb                        # Kurzform
make appimage                   # Kurzform
make flatpak                    # Flatpak-Bundle (eigener Bau, siehe unten)
make release VERSION=0.2.0 MAINTAINER="Name <mail@example.org>"
```

| Ergebnis | Läuft auf |
|---|---|
| `dist/jammeeter_<ver>_amd64.deb` | Ubuntu 24.04 LTS und neuer: `sudo apt install ./dist/jammeeter_*.deb` |
| `dist/JAMMeeter-<ver>-x86_64.AppImage` | x86_64-Distributionen mit glibc ≥ 2.39 |
| `dist/JAMMeeter-<ver>-x86_64.flatpak` | jede Distribution mit Flatpak (Runtime von Flathub) |
| `packaging/PKGBUILD` | Arch/Manjaro (`makepkg -si` im Verzeichnis `packaging/`) |

Die glibc und die Bibliotheksnamen des Bausystems landen in den Paketen. Release-Pakete
deshalb im Container auf Ubuntu 24.04 bauen (glibc 2.39, PipeWire 1.0.5). Dann laufen sie auf
24.04 und neuer, und das .deb lässt sich auf 24.04 und 26.04 installieren:

```sh
podman build --build-arg UBUNTU=24.04 -t jammeeter-release -f Containerfile .
podman run --rm -v "$PWD":/workspace:Z jammeeter-release make release
```

Ohne `--build-arg` baut das Image auf 26.04; die Pakete brauchen dann glibc ≥ 2.43.

GitHub baut die Release-Pakete genauso (`.github/workflows/release.yml`):

- **Tag `v<version>`:** Die Version muss gleich der in `crates/gui2/Cargo.toml` sein. Der
  Workflow führt `make test` und `make release` im 24.04-Image aus, prüft, dass das Programm
  höchstens glibc 2.39 braucht, baut parallel das Flatpak und legt ein GitHub-Release mit
  .deb, AppImage und Flatpak an.
- **Von Hand** (Actions → Release → Run workflow): baut nur und hängt die Pakete als Artefakt
  an den Lauf.

Ohne die Variablen gilt:

- **Version:** steht in `crates/gui2/Cargo.toml`.
- **Maintainer im .deb:** Blacki73 mit der GitHub-No-Reply-Adresse.

Das Flatpak baut `make flatpak` (`packaging/build-flatpak.sh`) mit `flatpak-builder` auf dem
Freedesktop-SDK 26.08 aus dem Quellcode, nicht im Ubuntu-Image. Nötig sind nur `flatpak` und
`flatpak-builder`; SDK und Erweiterungen (etwa 3 GB) kommen beim ersten Bau von Flathub. Details,
Sandbox-Rechte und Unterschiede zu den nativen Paketen: `packaging/README.md`.

Beim ersten AppImage-Bau werden `appimagetool` und die Runtime nach
`~/.cache/jammeeter-packaging` geladen und per SHA-256 geprüft. Mehr dazu
und wie ein weiteres Paketformat dazukommt: `packaging/README.md`.

### Ohne Paket installieren

```sh
make install-app                         # nach ~/.local (ohne root)
sudo make install-app PREFIX=/usr/local  # systemweit
make uninstall-app                       # mit demselben PREFIX
```

Installiert werden:

- `jammeeter` (das Programm),
- der Desktop-Eintrag,
- die Icons,
- die Lizenz.

## 5. Aufräumen

```sh
make clean        # entfernt target/ und dist/
```
