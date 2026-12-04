mod app;
mod diag;
mod components;
mod engine;
mod message;
mod models;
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
/// stderr wie bisher (RUST_LOG, Standard „info,livi=warn“); mit `LM_DIAG=1`
/// zusätzlich eine ausführliche Logdatei im aktuellen Ordner (siehe diag.rs).
fn init_logging() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::{fmt, EnvFilter, Layer};

    // Engine-Logs sichtbar machen: RUST_LOG=lm_engine=debug target/debug/gui2
    let stderr = fmt::layer().with_writer(std::io::stderr).with_filter(
        EnvFilter::try_from_default_env()
            // livi meldet jedes geladene LV2-Plugin auf info (~170 Zeilen).
            .unwrap_or_else(|_| "info,livi=warn".into()),
    );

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
        tracing::info!("Diagnose-Log: {}", path.display());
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
            (strip_rack::window_size_for_counts(hw, virt, p.buses.len(), prefs.compact), p.buses.len())
        }
        None => {
            let (strips, buses, _devices) = App::demo_data();
            (strip_rack::window_size(&strips, &buses, prefs.compact), buses.len())
        }
    };
    let size = prefs.startup_size(target, strip_rack::MIN_WINDOW_SIZE.width);
    tracing::info!("startup window {size:?}, content {target:?} (profile {name}, auto width {})", prefs.auto_width);
    (size, strip_rack::min_window_size(prefs.compact, bus_count))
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
            tracing::info!("Signal {sig}: beende LinuxMeeter");
            engine::shutdown();
            std::process::exit(0);
        }
    });
}

fn main() -> iced::Result {
    handle_signals();
    init_logging();

    // Gespeicherte PipeWire-Overrides (Audio-Settings-Dialog) vor dem Engine-Start setzen.
    services::audio_settings::apply_saved_on_startup();

    let (target, min_size) = startup_window_size();
    let _ = app::STARTUP_WINDOW.set(target);

    let result = iced::application(App::init, App::update, App::view)
        .title("LinuxMeeter")
        .theme(App::theme)
        .subscription(App::subscription)
        // Eigene Titelleiste via TopBar/window_controls (wie im Original).
        // Anders als im Tauri-Original (resizable=false) ist das Fenster
        // skalierbar (BUG-008): Startgröße = Inhaltsgröße, Mindestgröße fest,
        // keine Maximalgröße. Gezogen wird über components::resize_frame.
        .window(iced::window::Settings {
            size: target,
            min_size: Some(min_size),
            max_size: None,
            resizable: true,
            decorations: false,
            // Wayland app_id / X11 WM_CLASS: muss zu packaging/linuxmeeter.desktop
            // (StartupWMClass, Dateiname) passen, sonst ordnet die Taskleiste
            // das Fenster nicht dem Starter-Icon zu.
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "linuxmeeter".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run();

    // Sauberer Engine-Shutdown: `Shutdown` senden, kurz warten,
    // damit keine `lm.*`-Node im Daemon zurückbleibt.
    engine::shutdown();

    result
}
