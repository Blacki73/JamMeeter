mod app;
mod brand;
mod diag;
mod components;
mod engine;
mod message;
mod services;
mod state;
mod theme;
mod utils;

use crate::app::App;
use crate::components::strip_rack;

/// Startgröße aus dem zuletzt benutzten Profil, damit das Fenster gleich
/// passt. Eine Größenänderung direkt nach dem Start kann KWin mit einer
/// verspäteten Bestätigung der Ausgangsgröße überschreiben (BUG-017).
/// Ohne Profil (erster Start): Demo-Daten wie bisher.
/// Wie viel auf der Konsole (stderr) erscheint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verbosity {
    /// Standard: Statuszeilen (Ziel `lm_engine::STATUS`), Warnungen und
    /// Fehler von JAMMeeter, von Fremdbibliotheken nur Fehler.
    Status,
    /// `-v`/`--verbose`: alles auf info (das frühere Standardverhalten).
    Verbose,
    /// `--debug`: JAMMeeter auf debug.
    Debug,
}

const FILTER_STATUS: &str = "error,lm_engine=warn,lm_host=warn,lm_dsp=warn,lm_protocol=warn,gui2=warn,jammeeter=info";
// livi meldet jedes geladene LV2-Plugin auf info (~170 Zeilen).
const FILTER_VERBOSE: &str = "info,livi=warn";
const FILTER_DEBUG: &str = "info,lm_engine=debug,lm_host=debug,lm_dsp=debug,gui2=debug,lm_diag=debug,livi=warn";

const HELP: &str = "JAMMeeter – virtueller Audio-Mixer für PipeWire

Aufruf: jammeeter [Optionen]

  -v, --verbose   ausführliche Ausgabe auf der Konsole (alle Infos)
      --debug     zusätzlich Debug-Ausgaben von JAMMeeter
  -h, --help      diese Hilfe
  -V, --version   Version

Ohne Option erscheinen nur Statuszeilen (Profil, Geräte, Audio-Takt, Plugins,
Netzwerk) sowie Warnungen und Fehler. RUST_LOG übersteuert alles,
LM_DIAG=1 schreibt zusätzlich eine Diagnose-Logdatei in den aktuellen Ordner.";

/// Liest die Kommandozeile. `--help`/`--version` beenden das Programm.
/// Unbekannte Optionen werden gemeldet und übergangen (`--minimized` setzt
/// der Autostart-Eintrag; noch ohne Wirkung).
fn parse_args() -> Verbosity {
    let mut v = Verbosity::Status;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            // `--debug --verbose` bleibt debug.
            "-v" | "--verbose" if v == Verbosity::Status => v = Verbosity::Verbose,
            "-v" | "--verbose" => {}
            "--debug" => v = Verbosity::Debug,
            "-h" | "--help" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("jammeeter {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--minimized" => app::START_MINIMIZED.store(true, std::sync::atomic::Ordering::Relaxed),
            other => eprintln!("jammeeter: unbekannte Option {other:?} (--help zeigt alle)"),
        }
    }
    v
}

impl Verbosity {
    fn filter(self) -> &'static str {
        match self {
            Verbosity::Status => FILTER_STATUS,
            Verbosity::Verbose => FILTER_VERBOSE,
            Verbosity::Debug => FILTER_DEBUG,
        }
    }
}

/// stderr nach `verbosity` (RUST_LOG hat Vorrang); mit `LM_DIAG=1`
/// zusätzlich eine ausführliche Logdatei im aktuellen Ordner (siehe diag.rs).
fn init_logging(verbosity: Verbosity) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::{fmt, EnvFilter, Layer};

    let stderr = fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| verbosity.filter().into()));

    let diag = if diag::requested() {
        match diag::create_file() {
            Ok((file, path)) => Some((file, path)),
            Err(e) => {
                eprintln!("LM_DIAG: Logdatei konnte nicht angelegt werden: {e}");
                None
            }
        }
    } else {
        None
    };
    let file_layer = diag.as_ref().map(|(file, _)| {
        fmt::layer()
            .with_writer(file.clone())
            .with_ansi(false)
            .with_thread_names(true)
            .with_filter(EnvFilter::new(diag::FILE_FILTER))
    });

    tracing_subscriber::registry().with(stderr).with(file_layer).try_init().ok();

    if let Some((file, path)) = diag {
        tracing::info!(target: lm_engine::STATUS, "Diagnose-Log: {}", path.display());
        diag::start(file);
    }
}

/// Startgröße und Mindestgröße des Fensters (beide hängen von der Busanzahl
/// des zuletzt benutzten Profils ab).
fn startup_window_size() -> (iced::Size, iced::Size) {
    use lm_engine::persist;
    use lm_protocol::StripKind;
    let name = persist::load_config().last_profile;
    let prefs = services::window_prefs::load();
    let (target, bus_count) = match persist::load_profile(&name) {
        Some(p) => {
            let hw = p.strips.iter().filter(|s| s.kind == StripKind::Hardware).count();
            let virt = p.strips.len() - hw;
            let a = p.buses.iter().filter(|b| b.id.kind == lm_protocol::BusKind::A).count();
            (strip_rack::window_size_for_counts(hw, virt, (a, p.buses.len() - a), prefs.density()), p.buses.len())
        }
        None => {
            let (strips, buses, _devices) = App::demo_data();
            (strip_rack::window_size(&strips, &buses, prefs.density()), buses.len())
        }
    };
    let size = prefs.startup_size(target, strip_rack::MIN_WINDOW_SIZE.width);
    tracing::info!("startup window {size:?}, content {target:?} (profile {name}, auto width {})", prefs.auto_width);
    (size, strip_rack::min_window_size(prefs.density(), bus_count))
}

/// SIGTERM (Abmelden, `kill`), SIGINT (Strg+C) und SIGHUP beenden wie das
/// Schließen des Fensters: Engine-Shutdown (Profil speichern, `lm.*`-Nodes
/// abbauen, Markierungsdatei der Plugins löschen). Ohne das gälte jedes
/// Abmelden als Absturz und der nächste Start schaltete die Plugins aus.
///
/// Muss vor jedem anderen Thread laufen: Die Signale werden blockiert (das
/// erben alle späteren Threads) und nur von einem eigenen Thread per
/// `sigwait` abgeholt. Kindprozesse bekommen von std eine leere Maske.
fn handle_signals() {
    // SAFETY: plain libc calls on a local, initialised sigset.
    let set = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, s);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    };
    let _ = std::thread::Builder::new().name("signals".into()).spawn(move || {
        let mut sig = 0;
        // SAFETY: `set` lives in this closure.
        if unsafe { libc::sigwait(&set, &mut sig) } == 0 {
            tracing::info!(target: lm_engine::STATUS, "Signal {sig}: beende JAMMeeter");
            engine::shutdown();
            std::process::exit(0);
        }
    });
}

/// Hilfsprozess für den Plugin-Scan (`lm_engine::plugin_scan`): JAMMeeter
/// startet sich selbst mit `--scan-plugins <lv2|clap> <Datei>`. Kein Fenster,
/// keine Engine; beendet sich nach dem Scan.
fn scan_process(args: &[String]) -> ! {
    // Die Signalmaske des Mischpults (SIGTERM … blockiert, siehe
    // handle_signals) überlebt exec: wieder freigeben, sonst ließe sich der
    // Scan nicht abbrechen.
    // SAFETY: plain libc calls on a local, initialised sigset.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::pthread_sigmask(libc::SIG_SETMASK, &set, std::ptr::null_mut());
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(FILTER_STATUS));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).try_init();
    std::process::exit(lm_engine::plugin_scan::child_main(args));
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(lm_engine::plugin_scan::SCAN_ARG) {
        scan_process(&args[2..]);
    }
    let verbosity = parse_args();
    // Vor jedem Thread: „In der Fensterliste verstecken“ gibt es nur unter X11,
    // in einer Wayland-Sitzung also über XWayland.
    let forced_x11 =
        services::x11_taskbar::force_x11_for_skip_taskbar(services::window_prefs::load().wants_skip_taskbar());
    handle_signals();
    init_logging(verbosity);
    if forced_x11 {
        tracing::info!(target: lm_engine::STATUS, "Fensterliste verstecken ist an: JAMMeeter läuft über XWayland");
    }

    // Umbenennung LinuxMeeter → JAMMeeter: alten Einstellungsordner und
    // Autostart-Eintrag übernehmen, bevor irgendetwas die Einstellungen liest.
    match lm_engine::persist::migrate_old_config_dir() {
        Ok(true) => tracing::info!(
            target: lm_engine::STATUS,
            "Einstellungen aus ~/.config/{} nach ~/.config/{} übernommen",
            lm_engine::persist::OLD_APP_DIR,
            lm_engine::persist::APP_DIR
        ),
        Ok(false) => {}
        Err(e) => tracing::warn!(
            "Alter Einstellungsordner ~/.config/{} ließ sich nicht übernehmen: {e}",
            lm_engine::persist::OLD_APP_DIR
        ),
    }
    app::migrate_autostart();

    // Mitgelieferte Beispiel-Themes in den Theme-Ordner legen (einmalig je
    // Theme), bevor das gespeicherte Theme gewählt wird.
    match theme::user::install_bundled(&theme::user::dir()) {
        Ok(files) if !files.is_empty() => tracing::info!("Beispiel-Themes abgelegt: {}", files.join(", ")),
        Ok(_) => {}
        Err(e) => tracing::warn!("Beispiel-Themes ließen sich nicht ablegen: {e}"),
    }

    // Gespeicherte PipeWire-Overrides (Audio-Settings-Dialog) vor dem Engine-Start setzen.
    services::audio_settings::apply_saved_on_startup();

    let prefs = services::window_prefs::load();
    // Sprache vor dem Engine-Start und dem ersten Bild: Systemsprache oder
    // die gewählte, ohne Übersetzung Englisch.
    lm_i18n::set(lm_i18n::resolve(&prefs.language));
    // Natives Wayland: Fensterlage über die Sitzung des Compositors.
    services::wayland_session::start(prefs.wayland_session.clone());
    // Plugin-Scans in einem Hilfsprozess (dieses Programm mit --scan-plugins):
    // ihr Speicher geht danach ganz ans System zurück.
    match std::env::current_exe() {
        Ok(exe) => lm_engine::plugin_scan::use_scan_process(exe),
        Err(e) => tracing::warn!("Plugin-Scan im eigenen Prozess, Programmpfad unbekannt: {e}"),
    }
    theme::apply_startup(&prefs.theme);
    theme::set_density(prefs.density().layer());
    let (target, min_size) = startup_window_size();
    let _ = app::STARTUP_WINDOW.set(target);

    let _ = app::STARTUP_MIN_SIZE.set(min_size);

    // Daemon statt Application: Das Fenster kann geschlossen werden, während
    // JAMMeeter im Infobereich weiterläuft (Wayland kann Fenster nicht
    // verstecken, nur schließen und wieder öffnen). Beendet wird über
    // `App::quit` (iced::exit).
    let result = iced::daemon(App::init, App::update, App::view_window)
        .title(App::title)
        .font(theme::FONT_BYTES)
        .theme(|app: &App, _id| app.theme())
        // Eigene Skalierung über der des Systems (BUG-048).
        .scale_factor(|app: &App, _id| app.ui_scale())
        .subscription(App::subscription)
        .run();

    // Sauberer Engine-Shutdown: `Shutdown` senden, kurz warten,
    // damit keine `lm.*`-Node im Daemon zurückbleibt.
    engine::shutdown();

    result
}
