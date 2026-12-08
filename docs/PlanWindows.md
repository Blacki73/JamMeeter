# Plan: JAMMeeter als portable Windows-App

> **Status 2026-12-07: ZURÜCKGESTELLT.** Der Windows-Build wird vorerst nicht umgesetzt. Die
> Treiberfrage (siehe Abschnitt „Eigener Treiber — offene Entscheidung“) wird geklärt, wenn der
> Nutzer das Thema wieder anspricht.

> **Status 2026-12-08: Abgelehnt.** Der Windows-Build wird nicht umgesetzt. Die
> Treiberfrage (siehe Abschnitt „Eigener Treiber — unzurreichende Bedingungen“)

## Kontext

JAMMeeter ist heute reines Linux: Die ganze Audio-Engine (`crates/lm-engine`) baut auf PipeWire auf
(`pw_filter`-Knoten `lm.engine`, Null-Sinks als virtuelle Geräte, LinkManager, VBAN über
PipeWire-Module, MIDI über `lm.midi`), gui2 nutzt Linux-Dienste (ksni-Tray über D-Bus, X11-Taskbar
und -Fensterposition, `sigwait`, `.desktop`-Autostart, pactl/pw-dump in `diag.rs`), lm-host braucht
lilv und X11. Ziel ist eine **Windows-Version als Portable App** (ZIP, `jammeeter.exe`, keine
Installation, kein Treiber, Einstellungen neben der exe), die dieselbe GUI, dieselben Effekte und
dieselben Profile nutzt.

Entscheidungen (mit dir geklärt):

- **Kein Treiber.** Virtuelle Eingangsstreifen über WASAPI _Process Loopback_ (Ton einzelner Apps
  abgreifen, ab Win10 2004 / Build 19041). B-Busse spielen auf ein vom Nutzer installiertes
  virtuelles Kabel (VB-CABLE u. ä.), sonst sind sie ausgeblendet mit Hinweis.
- **Plugins:** in Windows v1 weg (lm-host per Feature aus), aber hinter einer Grenze, an die später
  ein **CLAP/VST3-Host** andocken kann.
- **Build:** GitHub-Runner `windows-latest` (MSVC) für Release; lokal nur `make check-windows`
  (Cross-Check mit mingw im Container).

Schon portabel, unverändert wiederverwendet: `lm-protocol`, `lm-dsp`, `lm-i18n`, der Mixkern
`mixer/dsp.rs` (`MixCore::process(rate, n, &[StripIn], &mut [BusOut])`, PipeWire-frei — nur
`mixer/node.rs::on_process` füllt die Slices aus `pw_filter_get_dsp_buffer`), `mixer/fx.rs`,
`mixer/inserts.rs` (`Mailbox`), `meter.rs`, `mixer/spectrum.rs`, `persist.rs` (bis auf den Pfad),
`midi/map.rs` + `midi/parse.rs`, `sync_delays_all` und fast die ganze gui2.

## Phase 0 — Engine aufteilen (unter Linux, keine Verhaltensänderung)

Heute ist `engine.rs` (3717 Zeilen) ein `struct Engine`, das Zustand (`app`, `dirty`, `seq`,
`meters_on`, `mixer.controls`, Analyzer, MIDI-Mapper, Plugins) und PipeWire (`context`, `core`,
`model`, `links`, `metadata`, `bus_ports`, `stream_nodes`, `net_modules`, `midi_node`) mischt.
Ziel: `Engine<B: AudioBackend> { core: Core, backend: B }`.

Schritte, **jeder ein eigener Commit mit `make test`, `make test-audio`, `make clippy` grün**:

1. **Abhängigkeiten gaten.** `pipewire`, `libspa`, `ksni`, `x11rb`, `libc` (lm-engine, gui2,
   lm-host) unter `[target.'cfg(target_os = "linux")'.dependencies]`; `make check-windows`
   (`cargo check --target x86_64-pc-windows-gnu`, mingw-w64 ins `Containerfile`) zeigt ab jetzt,
   was noch fehlt.
2. **`CommandSender`.** `EngineHandle.cmd_tx` ist heute `pipewire::channel::Sender`; neuer Typ in
   `lm-engine` (Linux: wrappt den PipeWire-Sender; Windows: `std::sync::mpsc` + Win32-Event zum
   Aufwecken). `crates/gui2/src/engine.rs` nutzt nur noch ihn → `pipewire` fliegt aus gui2.
3. **Reine Logik herausziehen** (Funktionen verschieben, Signaturen nehmen `&AppState`/
   `&MixControls` statt `&self`):
   - `core/controls.rs`: `mixer_sync`, `apply_gate/comp/eq/limiter/upmix`, `mixer_strip_fx`,
     `bus_index`, `meter_frame`, `dynamics_frame`, `spectrum_frame`, `apply_analyzer`.
   - `core/latency.rs`: `sync_delays_all`, `compute_sync_delays` (Gerätelatenz kommt als
     `HashMap<BusId, f32>` vom Backend statt aus `reported_bus_latency_ms`), samt Tests.
   - `core/profiles.rs`: `adopt_profile`, `factory_profile`, `free_profile_name`, die
     `cmd_*_profile`-Zustandsteile, `save_now`.
   - `core/midi.rs`: `apply_midi`, `midi_current`, `cmd_midi` (Mapper ist schon neutral).
4. **`AppState.capabilities`** (neu in `lm-protocol`, `#[serde(default)]` = alles an):
   `virtual_devices`, `default_output`, `app_capture` (`Streams` | `Process`), `plugins`,
   `audio_settings_page`. gui2 blendet danach aus (FX, Default-Ausgang, B-Bus-Hinweis …).
5. **`trait AudioBackend`** einführen, Linux implementiert ihn mit dem bisherigen Code:
   ```rust
   trait AudioBackend {
       fn capabilities(&self) -> Capabilities;
       fn devices(&self) -> Vec<DeviceInfo>;
       fn graph_rate(&self) -> u32;
       /// Strips/Busse/Layouts haben sich geändert (heute mixer_install_node / set_layout).
       fn install(&mut self, app: &AppState, controls: Arc<MixControls>);
       fn relink_strip(&mut self, s: &StripState);   // mixer_relink_strip
       fn relink_bus(&mut self, b: &BusState);       // mixer_relink_bus
       fn rename(&mut self, app: &AppState);         // rename_strip/bus (Gerätebeschreibung)
       fn strip_apps(&self, s: &StripState) -> Vec<StripApp>;
       fn unassigned_apps(&self) -> Vec<StripApp>;   // Linux: leer
       fn move_streams(&mut self, ids: &[u32], strip: &StripState);
       fn set_stream_volume(&mut self, ids: &[u32], v: f32);
       fn set_default_output(&mut self, on: bool, app: &AppState);
       fn bus_latency_ms(&self) -> HashMap<BusId, f32>;
       fn rt_report(&self) -> RtReport;
       fn net_sync(&mut self, app: &AppState) -> NetworkStatus;
       fn midi_sync(&mut self, on: bool) -> Vec<String>;   // Geräte
       fn midi_drain(&mut self, out: &mut Vec<(String, Vec<u8>)>);
       fn tick(&mut self, core: &mut CoreEvents);           // 30 Hz: Hotplug, Auto-Layout-Daten
       fn shutdown(&mut self);
   }
   ```
   `Engine::handle` behält die Matchliste; reine Zustandsbefehle (Gain, Mute, Solo, Route,
   Effekte, Labels, MIDI, Profile-Daten) gehen in `Core`, Geräte-/Graph-Befehle an das Backend.
   `stream_rules`/`app_pending`/`app_move_step` (PipeWire-Session-Manager-Umweg) bleiben im
   Linux-Backend.
6. **Plugin-Grenze.** Feature `lv2` (Default auf Linux) zieht `lm-host`; im Kern
   `trait PluginHost` (catalog, build chain → `InsertChain`, params, state save/restore,
   UI open/close, latency). Ohne Host: `PluginSlot`s bleiben im Profil, Status `missing`, Audio
   läuft durch → Profile zwischen Linux und Windows austauschbar. Später `lm-clap` als 2. Host.
7. **Dateien verschieben** (`git mv`, reiner Move-Commit): `registry.rs`, `links.rs`,
   `params.rs`, `mixer/node.rs`, `net.rs`, `net_guard.rs`, `midi/node.rs`, `midi/sources.rs`,
   Rest von `engine.rs` → `src/pipewire/`, alles `#[cfg(target_os = "linux")]`.
8. **`FakeBackend`** (nur Tests): zeichnet Aufrufe auf → Kernlogik ohne Audio testbar
   (Routing-Bits, Profilwechsel behält Geräte, AddBus sortiert, Capabilities-Ausblendung).
   Läuft auch auf dem Windows-CI.
9. `persist::config_home()` bekommt den Windows-Zweig (Phase 4), CLAUDE.md-Architekturteil
   aktualisieren.

## Uhr- und Resampler-Design (`crates/lm-engine/src/clock/`, plattformneutral)

PipeWire gab allen Geräten einen gemeinsamen Takt. Unter WASAPI hat jedes Endpoint seine eigene
Uhr (auch zwei Geräte „mit 48 kHz“ driften um 10–200 ppm).

- **Master** = Render-Endpoint des ersten online A-Busses (in den Audio-Einstellungen wählbar);
  ohne A-Bus der erste Capture-Endpoint; ohne beides ein Waitable-Timer-Takt (48 kHz).
  Der Master-Thread (MMCSS „Pro Audio“, `AvSetMmThreadCharacteristicsW`) läuft event-gesteuert
  im Shared Mode, mit `IAudioClient3::InitializeSharedAudioStream` auf der kleinsten Periode
  (typisch 128–480 Frames), sonst 10 ms. Graph-Rate = Mixformat des Masters.
- **Jedes andere Gerät** (Capture, Render, Process-Loopback, VBAN) ist ein `DevicePort`:
  eigener event-gesteuerter Thread + SPSC-Ring (`rtrb`) + Resampler (`rubato`,
  `FastFixedIn/Out` mit `set_resample_ratio_relative`).
  - Capture: Gerätethread schreibt in den Ring; der Master liest pro Zyklus genau `n` Frames über
    den Resampler.
  - Render: der Master schreibt `n` Frames über den Resampler, der Gerätethread holt ab.
  - Nominalverhältnis = Geräterate / Graph-Rate (44,1 ↔ 48 kHz geht so gleich mit).
- **Drift-Regelung** je Port: Füllstand gleitend mitteln (~0,5 s), PI-Regler auf
  Ziel = max(Geräteperiode, Masterperiode) × 1,5 + 1 ms; Korrektur auf ±1000 ppm begrenzt,
  langsame Verstärkung (kein hörbares Pitch-Wobbeln). Beim Start erst Ziel-Füllstand vorladen.
- **Unter-/Überlauf**: Stille einfügen bzw. ältestes verwerfen, zählen → `RtReport`
  (skipped/slow cycles, wie heute ins `lm_diag`-Log und die Statuszeile).
- **Gerät verschwindet** (`AUDCLNT_E_DEVICE_INVALIDATED`, `IMMNotificationClient`): Port
  schließen, Strip/Bus `online = false`; Rückkehr → neu öffnen (= `relink_*`). Ist es der Master,
  wird der nächste Kandidat Master und der Graph neu installiert (kurzer Aussetzer, wie heute
  beim Neuerzeugen von `lm.engine`).
- **Latenz** je Port = Ringziel + Geräteperiode + `GetStreamLatency` → `bus_latency_ms()` →
  bestehende `sync_delays_all`-Logik gleicht SYNC-Strips wie unter Linux aus.
- **Install** (Strips/Busse/Layouts geändert): alle Ports stoppen, neue `MixControls`,
  Threads neu starten — derselbe Ablauf wie `mixer_install_node`.
- **Tests** (laufen auf Linux und Windows, ohne Audio): simuliertes Gerät mit ±200 ppm und
  44,1/48 kHz über 10 Minuten Signalzeit → kein Unter-/Überlauf nach der Einschwingzeit,
  Füllstand bleibt im Band, Sinus kommt mit < 0,1 dB Pegelfehler und ohne Sprünge an;
  Master-Wechsel; Gerät mit Aussetzern (Loopback einer stillen App).

## Phase 1 — WASAPI-Hardware (`crates/lm-engine/src/wasapi/`)

Crates `wasapi` (HEnquist; Shared/Event-Modus, Application-Loopback) + `windows`
(`IMMDeviceEnumerator`, `IMMNotificationClient`, MMCSS, Audio-Sessions).

- Geräteliste → `DeviceInfo`; stabile Identität = Endpoint-ID-String (Rolle von `node.name`);
  Layout aus `KSAUDIO_CHANNEL_CONFIG`/Kanalzahl → `ChannelLayout::from_channels`.
- Hardware-Strip = Capture-Endpoint, A-Bus = Render-Endpoint, beide als `DevicePort`
  (Float32, Layout des Strips/Busses; `layout_auto` folgt dem Endpoint).
- Master-Zyklus: Capture-Ports lesen → `MixCore::process` → Render-Ports schreiben.
- Default-Ausgang übernehmen: nicht in v1 (`capabilities.default_output = false`).

## Phase 2 — Apps über Process Loopback, B-Busse über virtuelles Kabel

**Spike zuerst (1–2 Tage, wegwerfbares Beispiel in `examples/`)**, klärt zwei Annahmen, von
denen das Design abhängt:

1. Wird der Process-Loopback-Mitschnitt von Lautstärke/Stummschaltung der App-Session
   (`ISimpleAudioVolume`) beeinflusst?
2. Latenz und Paketverhalten, wenn die App still ist (kommen keine Pakete → als Stille behandeln).

**App-Erkennung**: `IAudioSessionManager2` auf jedem Render-Endpoint + `IAudioSessionNotification`
(neue Sessions) + `IAudioSessionEvents` (Zustand, Lautstärke). Je Session: PID, Zustand,
Lautstärke. App-Schlüssel = exe-Name (`QueryFullProcessImageNameW`, Anzeigename aus der
Versionsinfo); Mehrprozess-Apps (Browser: Audio im Utility-Prozess) → oberster Vorfahr mit
gleichem exe-Namen, Loopback auf dessen PID mit `PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE`.
Eigene PID, Systemklänge und `audiodg` nie listen.

**Zuordnung** (`capabilities.app_capture = Process`):

- `StripApp.streams` = PIDs (transient wie heute die Global-IDs), `details` = eine Zeile pro
  Session — Tabs einzeln gibt es unter Windows nicht (im Manual erwähnt).
- Unter Linux tauchen Apps auf dem Strip auf, auf dem sie spielen. Unter Windows spielen nicht
  zugeordnete Apps normal weiter. Neu in gui2: im App-Bereich jedes virtuellen Strips ein
  „+ App“-Auswahlmenü mit `unassigned_apps()` (aktive Sessions ohne Strip), × an einer App =
  Mitschnitt beenden. Ziehen zwischen Strips (`MoveStreams`) bleibt wie heute.
- `app_strips` (Profil) wird direkt angewandt, sobald eine Session der App erscheint — kein
  Session-Manager, keine Retry-Schleife; `stream_rules` (Tab-Verfolgung) entfällt unter Windows.
- Jede zugeordnete App = ein Loopback-`DevicePort` (Stereo, angefordert in der Graph-Rate,
  `AUTOCONVERTPCM`), mehrere Apps je Strip werden summiert; der Strip ist fest 2.0.
- `SetStreamVolume` → `ISimpleAudioVolume` der Sessions der App.
- Windows < 19041: virtuelle Strips gesperrt mit Hinweis.

**Doppelt hören** (die App spielt weiter auf ihr eigenes Gerät) — Lösung je nach Spike:

- Wenn der Loopback _vor_ der Session-Lautstärke abgreift: Session stummschalten, solange sie
  einem Strip zugeordnet ist (beim Entfernen/Beenden zurücksetzen; vorherigen Zustand im Profil
  merken, damit ein Absturz ihn nicht verliert). App-Lautstärke regeln wir dann im Strip.
- Sonst: App-Ausgang umleiten über `IAudioPolicyConfigFactory` (undokumentiert, wie EarTrumpet;
  versionsabhängige Interface-IDs) auf ein ungehörtes Endpoint — virtuelles Kabel, falls da,
  sonst ein vom Nutzer gewähltes ungenutztes Gerät; Original im Profil merken und zurücksetzen.
  Hinter einem Schalter in den Einstellungen („Original-Ausgabe der App umleiten“).
- In jedem Fall im Manual: die manuelle Variante über Windows-Einstellungen → „App-Lautstärke und
  Geräteeinstellungen“.

**Virtuelle Kabel**: Erkennung über Gerätename/Hersteller (VB-Audio CABLE/VoiceMeeter-Kabel,
Virtual Audio Cable), zusätzlich frei wählbar. B-Bus = Render auf die Wiedergabeseite des Kabels
(`SetBusTarget` funktioniert für B-Busse wie für A-Busse). Kabel-Aufnahmeseite ist als normaler
Capture-Endpoint auch Quelle für einen Strip. Ohne Kabel: B-Busse ausgegraut + Hinweis.

## Phase 3 — MIDI und VBAN

- **MIDI**: `midir` (WinMM) → bestehender `midi/parse.rs` + `midi::Mapper`; Gerätename =
  Portname. Learn, Soft Takeover, Bindings unverändert (Kernlogik aus Phase 0).
- **VBAN** eigen in Rust (`net/vban.rs`, plattformneutral): Sender = Abgriff des Bus-Ausgangs →
  UDP (PCM16/24/Float, 48 kHz, Layout des Busses); Empfänger = UDP-Socket je `VbanReceiver`, je
  Stream (Name + IP) ein `DevicePort` (eigene Uhr des Senders → Resampler), Gerät
  `vban:<stream>@<ip>` (gleicher `hw_key` wie unter Linux). Header-Parser aus `net_guard.rs`
  wiederverwenden; Formatwechsel dekodieren wir selbst, `format_guard` ist ein No-op.
  Linux bleibt bei den PipeWire-Modulen.

## Phase 4 — gui2-Plattformintegration

`crates/gui2/src/services/` per `cfg` getrennt, gleiche Schnittstellen:

- **Tray** (`tray.rs`): `tray-icon` + `muda` unter Windows, gleiche `TrayEvent`s/`status()`,
  Icons aus `assets/tray/*.rgba`.
- **Skip Taskbar** (`x11_taskbar.rs`): iceds `PlatformSpecific::skip_taskbar`; der
  `WAYLAND_DISPLAY`-Trick in `main.rs` nur unter Linux.
- **Fensterposition** (`window_position.rs`): `EnumDisplayMonitors` statt RandR, gleiche
  `place(..)`-Regeln.
- **Beenden** (`main.rs`): `SetConsoleCtrlHandler` + `WM_QUERYENDSESSION`/`WM_ENDSESSION` →
  `Shutdown` (Session-Stummschaltungen/Umleitungen zurücksetzen!).
- **Autostart**: `HKCU\…\Run` mit aktuellem exe-Pfad + `--minimized`; beim Start Pfad nachziehen.
- **Konsole**: `#![windows_subsystem = "windows"]`; `--verbose`/`--debug` per
  `AttachConsole(ATTACH_PARENT_PROCESS)`, sonst Log-Datei in `data\`.
- **Portabel speichern**: `<exe-Ordner>\data\`; nicht beschreibbar → `%APPDATA%\jammeeter` +
  einmaliger Hinweis.
- Audio-Settings-Seite (PipeWire-Status) und `diag.rs`-Snapshots unter Windows ersetzt durch
  Geräte-/Master-/Ringfüllstand-Übersicht; FX ausgeblendet (`capabilities.plugins`).
- Neue Texte mit `tr!` + `locales/de.toml` + `locales/fr.toml`.

## Phase 5 — Paket, CI, Doku

- `build.rs` mit `winresource` (Icon aus `packaging/icons/` als .ico, Versionsinfo); statische
  CRT über `.cargo/config.toml` für `x86_64-pc-windows-msvc`.
- ZIP `JAMMeeter-<version>-windows-x64-portable.zip`: `jammeeter.exe`, leeres `data\`,
  `LICENSE`, `THIRD-PARTY-LICENSES.txt`, Font-Lizenz, `README.txt`
  (Skript `packaging/windows/build-zip.ps1`).
- CI: `rust.yml` + `windows-latest` (`cargo test --workspace`, clippy); `release.yml` +
  Windows-Job, ZIP ans Release. GitLab-CI prüfen.
- `make licenses` nach neuen Crates (`wasapi`, `windows`, `rubato`, `rtrb`, `midir`,
  `tray-icon`, `muda`, `winresource`).
- Doku zweisprachig: `Manual/Windows.md` + `Manual/de/Windows.md`, README/README.de Abschnitt,
  CLAUDE.md.

## Eigener Treiber — offene Entscheidung

Wunsch des Nutzers: zusätzlich einen eigenen Treiber für virtuelle Geräte anbieten; **die App
selbst bleibt portabel** (Treiber = optionales Zusatzpaket, einmalige Installation mit Admin).

**Signierung**: Kernel-Treiber laden mit Secure Boot nur mit Microsoft-Signatur (Attestation
Signing im Partner Center). Das Konto ist kostenlos, braucht aber ein EV-Zertifikat (Schlüssel auf
Hardware-Token/HSM); Azure Trusted Signing ersetzt es laut Fundstellen nicht. Kostenloser Weg für
OSS: SignPath Foundation — **noch zu klären, ob SignPath Kernel-Treiber inkl. Microsoft-Attestation
abdeckt** oder nur Authenticode.

**Recherche 2026-12-07 — vorhandene Open-Source-Treiber** (keiner ist heute fertig zum Mitliefern):
| Projekt | Lizenz | Signiert | Endpoints |
|---|---|---|---|
| VirtualDrivers/Virtual-Audio-Driver | MIT + MS-PL (SysVAD) | SignPath Authenticode; Secure-Boot unklar | 1 Lautsprecher + 1 Mikro, fest, nicht verbunden |
| abutbul/VirtualCable | SysVAD-Lizenz | nur testsigniert | 4 feste Kabelpaare, 48 kHz/16 bit |
| KDrop25/OpenPotato (`driver/cable`) | MS-PL | nur testsigniert | beliebig viele Kabel zur Laufzeit, Loopback-Ring im Kernel |
| DeckX Virtual Audio Driver | MIT | SignPath geplant, kein Release | 1 festes Paar |
| Nopitch/hostmic | MS-PL + MIT/Apache | keins, experimentell | 1 Mikro, Ring per Mapping vom Host gefüttert |

Bauprinzip überall: SysVAD/SimpleAudioSample (MS-PL) mit Loopback-Ringpuffer zwischen
Wiedergabe- und Aufnahme-Endpoint. MS-PL-Treiber als eigenständiges Programm neben der GPL-App ist
lizenzrechtlich unproblematisch.

**VB-CABLE**: 1 Kabel gratis (Donationware), A+B und C+D Download erst nach Spende (Betrag frei).
Mitliefern nur nach Absprache/Rechnung mit VB-Audio → besser verlinken und automatisch erkennen.

**Zur Wahl (nächstes Mal entscheiden)**:

1. Eigener SysVAD-Kabeltreiber (benannte Kabelpaare pro virtuellem Strip/B-Bus per IOCTL, stabile
   Slot-IDs, damit Discord & Co. das Gerät behalten), Entwicklung in Test-VM, Release nach
   geklärter Signierung; bis dahin Process Loopback + VB-CABLE-Erkennung. _(bisherige Empfehlung)_
2. Nur fremde Kabel (VB-CABLE, VoiceMeeter-Kabel, Virtual Audio Cable) erkennen und nutzen.
3. Mit VirtualDrivers zusammenarbeiten (Kabelpaare upstream beisteuern, deren signiertes Paket
   mitliefern).
   Außerdem offen: Verteilung (Treiber im App-ZIP mit UAC-Knopf vs. eigener Download).

Quellen: github.com/VirtualDrivers/Virtual-Audio-Driver, github.com/abutbul/VirtualCable,
github.com/KDrop25/OpenPotato, github.com/Nactro-Development/DeckX-Virtual-Audio-Driver,
github.com/Nopitch/hostmic, learn.microsoft.com/windows-hardware/drivers/dashboard/code-signing-reqs,
vb-audio.com/Services/licensing.htm.

## Eigener Treiber — unzurreichende Bedingungen

Derzeitige verfügbare Varianten:

- USB/IP Lösung

  Zu hohe Latenz. Hohe CPU last. (unbestätigt)

- Synchronous Audio Router

  keine signierten Treiber, secureboot Problematic.

- VB-CABLE

  Commerziell, nur ein Kanal pro Kabel.

- Virtual Audio Cable (Muzychenko)
  Potenziell interessant aber in der Freien Version auf 1 Kable, 2 Channels und Maximum 16 bits per sample beschränkt. Volle version $30 Home Lizenz.
- VoiceMeeter

  Irrelevant, wollen wir ja ersetzen.

- Microsoft SysVAD
  Beispiel implementierung von MS, ebenfals irrelevant da eigener Treiber selbst signiert wenden muss und zusätzlichen Pflegeaufwand bedarf.

- JACK
  Theoretisch möglich, mit anwendungsgesteuertem JACK Dienst. Bedingt aber installation von JACK.

Alles in allem wiederspricht das einer einfachen all-in-one Lösung.
Eine Umsetzung für Windows wäre nur eine Kompromisslösung um einen Windows Build anzubieten.

## Später (eigener Plan)

CLAP/VST3-Host (`clack`), Default-Ausgang übernehmen, Exklusiv-Modus/ASIO.

## Wichtige Dateien

- `crates/lm-engine/src/engine.rs` → `core/` + `pipewire/`; `lib.rs`, `Cargo.toml`
- `crates/lm-engine/src/mixer/dsp.rs` (`MixCore`, unverändert), `mixer/node.rs` (Vorbild für den
  WASAPI-Zyklus)
- `crates/lm-protocol/src/lib.rs` (`Capabilities`, Doku zu `StripApp.streams`)
- neu: `crates/lm-engine/src/{core,clock,wasapi}/`, `src/net/vban.rs`
- `crates/gui2/src/engine.rs`, `main.rs`, `app.rs` (App-Auswahl, Ausblenden), `services/*`
- `.github/workflows/*.yml`, `Makefile`, `Containerfile`, `packaging/windows/`

## Verifikation

- Phase 0: nach jedem Commit `make test`, `make test-audio`, `make clippy`, `make app` manuell
  (reine Umstrukturierung; die Audio-Tests fangen „Knopf tut nichts“); `FakeBackend`-Tests neu.
- Laufend `make check-windows`; Windows-CI `cargo test --workspace` (Kern, Clock, VBAN-Roundtrip,
  Config-Pfad).
- Spike-Ergebnis (Phase 2) vor dem App-Teil im Plan festhalten.
- Manuell auf Windows 10 (≥ 2004) und 11: ZIP irgendwo entpacken, starten; Mikro → Strip → A1,
  Fader/Meter/EQ/Gate/Comp wirken; Browser + Spotify per „+ App“ auf einen Strip, kein
  Doppelt-Hören, nach Beenden spielen beide wieder normal; mit VB-CABLE: B1 in Discord/OBS als
  Mikrofon; Gerät ab-/anstecken, auch den Master; USB-Interface mit 44,1 kHz neben 48-kHz-Master
  30 min ohne Knacken; MIDI lernen; VBAN Windows ↔ Linux beide Richtungen; Linux-Profil laden;
  nach Beenden alles in `data\`, nichts in `%APPDATA%`.
