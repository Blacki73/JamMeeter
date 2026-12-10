//! Fensterlage unter nativem Wayland: Wayland lässt Programme weder ihre
//! Position lesen noch setzen. Stattdessen meldet unser winit-Patch
//! (`vendor/winit`, `types/session.rs`) die Fenster in einer Sitzung des
//! Compositors an (`xdg-session-management-v1`, KWin ab 6.7, Mutter; vorher
//! `xx-session-management-v1`, KWin 6.4–6.6). Der Compositor merkt sich Lage
//! und Größe; wir speichern nur die Sitzungs-ID in `window.json`
//! (`wayland_session`) und geben sie beim nächsten Start zurück.
//!
//! Unter X11/XWayland gilt weiter `services::window_position`.

/// Läuft das Programm nativ unter Wayland (nach einem möglichen Umschalten
/// auf XWayland in `main`)?
pub fn native() -> bool {
    static NATIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NATIVE.get_or_init(|| std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()))
}

/// Vor dem ersten Fenster: Sitzungen einschalten, die gespeicherte
/// wiederherstellen.
pub fn start(saved: Option<String>) {
    if native() {
        winit::platform::wayland::set_session_restore(saved);
    }
}

/// Die ID, unter der der Compositor die Fenster gerade führt (`None` ohne
/// Unterstützung oder bevor er geantwortet hat).
pub fn current() -> Option<String> {
    if native() { winit::platform::wayland::session_id().0 } else { None }
}
