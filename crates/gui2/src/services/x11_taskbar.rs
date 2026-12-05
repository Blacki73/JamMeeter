//! „In der Fensterliste verstecken“: `_NET_WM_STATE_SKIP_TASKBAR` (und
//! `_SKIP_PAGER`) nach EWMH. Das gibt es nur unter X11 (auch XWayland); unter
//! Wayland kennt kein Protokoll diese Angabe. Deshalb startet `main` die App
//! bei eingeschalteter Option unter XWayland (`force_x11_for_skip_taskbar`).

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

/// Setzt oder löscht die Angabe für das X-Fenster `window`.
pub fn set_skip_taskbar(window: u32, on: bool) -> Result<(), String> {
    let (conn, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let root = conn.setup().roots[screen].root;
    let atom = |name: &str| -> Result<u32, String> {
        Ok(conn.intern_atom(false, name.as_bytes()).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?.atom)
    };
    let state = atom("_NET_WM_STATE")?;
    let skip_taskbar = atom("_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = atom("_NET_WM_STATE_SKIP_PAGER")?;
    let mapped = conn
        .get_window_attributes(window)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .map_state
        == MapState::VIEWABLE;
    tracing::debug!("skip taskbar {on} on X window {window:#x} (mapped {mapped})");
    if mapped {
        // Sichtbares Fenster: den Fenstermanager bitten (EWMH-Client-Message).
        let event = ClientMessageEvent::new(32, window, state, [u32::from(on), skip_taskbar, skip_pager, 1, 0]);
        conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .map_err(|e| e.to_string())?
        // Auf die Antwort warten: Ohne Rundreise ging die Anfrage beim
        // Schließen der Verbindung manchmal verloren (Openbox, Xvfb).
        .check()
        .map_err(|e| e.to_string())?;
    } else if on {
        // Noch nicht abgebildet: der Fenstermanager liest die Eigenschaft beim Abbilden.
        conn.change_property32(PropMode::APPEND, window, state, AtomEnum::ATOM, &[skip_taskbar, skip_pager])
            .map_err(|e| e.to_string())?
            .check()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Bei eingeschalteter Option in einer Wayland-Sitzung: unter XWayland starten
/// (`WAYLAND_DISPLAY` entfernen, `DISPLAY` muss da sein). Muss laufen, bevor
/// ein anderer Thread existiert. Gibt zurück, ob umgeschaltet wurde.
pub fn force_x11_for_skip_taskbar(wanted: bool) -> bool {
    if !wanted || std::env::var_os("WAYLAND_DISPLAY").is_none() || std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    std::env::remove_var("WAYLAND_DISPLAY");
    true
}

