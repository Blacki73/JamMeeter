//! JAMMeeter-Patch: Fensterlage über Wayland-Sitzungen wiederherstellen.
//!
//! `xdg-session-management-v1` (wayland-protocols 1.48, Staging; KWin ab 6.7,
//! Mutter) und der Vorläufer `xx-session-management-v1` (KWin 6.4–6.6). Der
//! Compositor merkt sich Lage und Größe jedes Fensters einer Sitzung; das
//! Programm speichert nur die Sitzungs-ID und meldet sie beim nächsten Start
//! wieder an. Ohne einen der beiden Globals passiert nichts.
//!
//! Abgeschaltet, bis das Programm [`set_session`] aufruft
//! (`platform::wayland::set_session_restore`).

use std::sync::Mutex;

use sctk::globals::GlobalData;
use sctk::reexports::client::globals::GlobalList;
use sctk::reexports::client::{delegate_dispatch, Connection, Dispatch, Proxy, QueueHandle};
use sctk::reexports::protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;

use crate::platform_impl::wayland::state::WinitState;

/// Bindungen für `xdg-session-management-v1` (die Staging-XML liegt in
/// wayland-protocols 0.32.13, ohne erzeugtes Modul).
#[allow(dead_code, non_camel_case_types, unused_unsafe, unused_variables)]
#[allow(non_upper_case_globals, non_snake_case, unused_imports)]
#[allow(missing_docs, clippy::all)]
pub mod xdg {
    use sctk::reexports::client as wayland_client;
    use sctk::reexports::client::protocol::*;
    use sctk::reexports::protocols::xdg::shell::client::*;

    pub mod __interfaces {
        use sctk::reexports::client::protocol::__interfaces::*;
        use sctk::reexports::protocols::xdg::shell::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/xdg-session-management-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/xdg-session-management-v1.xml");
}

use wayland_protocols_experimental::session_management::v1::client as xx;
use xdg::{xdg_session_manager_v1, xdg_session_v1, xdg_toplevel_session_v1};

/// Was das Programm will und was der Compositor geantwortet hat.
struct Config {
    enabled: bool,
    /// Die Sitzung, die wiederhergestellt werden soll.
    restore: Option<String>,
    /// Die Sitzung, in der die Fenster jetzt liegen (`created`/`restored`).
    current: Option<String>,
    /// Welches Protokoll gebunden wurde.
    protocol: Option<&'static str>,
}

static CONFIG: Mutex<Config> =
    Mutex::new(Config { enabled: false, restore: None, current: None, protocol: None });

/// Schaltet die Sitzungen ein (vor dem ersten Fenster): `restore` = die
/// zuletzt gemeldete ID oder `None` für eine neue Sitzung.
pub fn set_session(restore: Option<String>) {
    let mut c = CONFIG.lock().unwrap();
    c.enabled = true;
    c.restore = restore;
}

/// Die aktuelle Sitzungs-ID (zum Speichern) und das gebundene Protokoll.
pub fn current_session() -> (Option<String>, Option<&'static str>) {
    let c = CONFIG.lock().unwrap();
    (c.current.clone(), c.protocol)
}

enum Manager {
    Xdg(xdg_session_manager_v1::XdgSessionManagerV1),
    Xx(xx::xx_session_manager_v1::XxSessionManagerV1),
}

enum Session {
    Xdg(xdg_session_v1::XdgSessionV1),
    Xx(xx::xx_session_v1::XxSessionV1),
}

/// Griff auf ein Fenster in der Sitzung; wird beim Schließen des Fensters
/// zerstört (vor dem Toplevel), die gespeicherte Lage bleibt. Erst danach ist
/// sein Name wieder frei (KWin: `name_in_use`, ein Protokollfehler, solange
/// ein Griff mit dem Namen lebt).
pub struct ToplevelSession {
    proxy: ToplevelProxy,
    name: String,
}

enum ToplevelProxy {
    Xdg(xdg_toplevel_session_v1::XdgToplevelSessionV1),
    Xx(xx::xx_toplevel_session_v1::XxToplevelSessionV1),
}

/// Namen mit lebendem Griff.
static LIVE_NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());

impl Drop for ToplevelSession {
    fn drop(&mut self) {
        match &self.proxy {
            ToplevelProxy::Xdg(t) => t.destroy(),
            ToplevelProxy::Xx(t) => t.destroy(),
        }
        LIVE_NAMES.lock().unwrap().retain(|n| *n != self.name);
    }
}

pub struct SessionState {
    manager: Manager,
    session: Option<Session>,
}

impl SessionState {
    /// Bindet das neuere Protokoll, sonst das ältere; `None`, wenn das
    /// Programm Sitzungen nicht eingeschaltet hat oder der Compositor keines
    /// anbietet.
    pub fn bind(globals: &GlobalList, queue_handle: &QueueHandle<WinitState>) -> Option<Self> {
        let mut c = CONFIG.lock().unwrap();
        if !c.enabled {
            return None;
        }
        let manager = if let Ok(m) = globals.bind(queue_handle, 1..=1, GlobalData) {
            c.protocol = Some("xdg_session_manager_v1");
            Manager::Xdg(m)
        } else if let Ok(m) = globals.bind(queue_handle, 1..=1, GlobalData) {
            c.protocol = Some("xx_session_manager_v1");
            Manager::Xx(m)
        } else {
            tracing::info!("Wayland: kein Sitzungsprotokoll, Fensterlage wird nicht wiederhergestellt");
            return None;
        };
        tracing::info!("Wayland: Fensterlage über {}", c.protocol.unwrap_or_default());
        Some(Self { manager, session: None })
    }

    /// Meldet `toplevel` unter `name` in der Sitzung an (vor dem ersten
    /// Commit). Ist der Name bekannt, stellt der Compositor seine Lage wieder
    /// her; sonst ist es ein neues Fenster der Sitzung. `None`, wenn ein
    /// anderes offenes Fenster den Namen schon hat (das bliebe sonst mit
    /// einem Protokollfehler hängen).
    pub fn restore_toplevel(
        &mut self,
        queue_handle: &QueueHandle<WinitState>,
        toplevel: &XdgToplevel,
        name: &str,
    ) -> Option<ToplevelSession> {
        {
            let mut live = LIVE_NAMES.lock().unwrap();
            if live.iter().any(|n| n == name) {
                tracing::warn!("Wayland: Fenstername {name:?} ist schon in der Sitzung, Lage wird nicht gemerkt");
                return None;
            }
            live.push(name.to_string());
        }
        if self.session.is_none() {
            let restore = CONFIG.lock().unwrap().restore.clone();
            self.session = Some(match &self.manager {
                Manager::Xdg(m) => Session::Xdg(m.get_session(
                    xdg_session_manager_v1::Reason::Launch,
                    restore,
                    queue_handle,
                    GlobalData,
                )),
                Manager::Xx(m) => Session::Xx(m.get_session(
                    xx::xx_session_manager_v1::Reason::Launch,
                    restore,
                    queue_handle,
                    GlobalData,
                )),
            });
        }
        let proxy = match self.session.as_ref().unwrap() {
            Session::Xdg(s) => ToplevelProxy::Xdg(s.restore_toplevel(
                toplevel,
                name.to_string(),
                queue_handle,
                GlobalData,
            )),
            Session::Xx(s) => ToplevelProxy::Xx(s.restore_toplevel(
                toplevel,
                name.to_string(),
                queue_handle,
                GlobalData,
            )),
        };
        Some(ToplevelSession { proxy, name: name.to_string() })
    }
}

fn created(id: String) {
    tracing::info!("Wayland: neue Fenstersitzung {id}");
    CONFIG.lock().unwrap().current = Some(id);
}

fn restored() {
    let mut c = CONFIG.lock().unwrap();
    tracing::info!("Wayland: Fenstersitzung wiederhergestellt");
    c.current = c.restore.clone();
}

fn replaced() {
    tracing::warn!("Wayland: Fenstersitzung von einem anderen Prozess übernommen");
    CONFIG.lock().unwrap().current = None;
}

impl Dispatch<xdg_session_manager_v1::XdgSessionManagerV1, GlobalData, WinitState> for SessionState {
    fn event(
        _: &mut WinitState,
        _: &xdg_session_manager_v1::XdgSessionManagerV1,
        _: <xdg_session_manager_v1::XdgSessionManagerV1 as Proxy>::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<xdg_session_v1::XdgSessionV1, GlobalData, WinitState> for SessionState {
    fn event(
        _: &mut WinitState,
        _: &xdg_session_v1::XdgSessionV1,
        event: xdg_session_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
        match event {
            xdg_session_v1::Event::Created { session_id } => created(session_id),
            xdg_session_v1::Event::Restored => restored(),
            xdg_session_v1::Event::Replaced => replaced(),
        }
    }
}

impl Dispatch<xdg_toplevel_session_v1::XdgToplevelSessionV1, GlobalData, WinitState>
    for SessionState
{
    fn event(
        _: &mut WinitState,
        _: &xdg_toplevel_session_v1::XdgToplevelSessionV1,
        _: xdg_toplevel_session_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
        tracing::debug!("Wayland: Fensterlage wiederhergestellt");
    }
}

impl Dispatch<xx::xx_session_manager_v1::XxSessionManagerV1, GlobalData, WinitState>
    for SessionState
{
    fn event(
        _: &mut WinitState,
        _: &xx::xx_session_manager_v1::XxSessionManagerV1,
        _: <xx::xx_session_manager_v1::XxSessionManagerV1 as Proxy>::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<xx::xx_session_v1::XxSessionV1, GlobalData, WinitState> for SessionState {
    fn event(
        _: &mut WinitState,
        _: &xx::xx_session_v1::XxSessionV1,
        event: xx::xx_session_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
        match event {
            xx::xx_session_v1::Event::Created { id } => created(id),
            xx::xx_session_v1::Event::Restored => restored(),
            xx::xx_session_v1::Event::Replaced => replaced(),
            _ => {},
        }
    }
}

impl Dispatch<xx::xx_toplevel_session_v1::XxToplevelSessionV1, GlobalData, WinitState>
    for SessionState
{
    fn event(
        _: &mut WinitState,
        _: &xx::xx_toplevel_session_v1::XxToplevelSessionV1,
        _: xx::xx_toplevel_session_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<WinitState>,
    ) {
        tracing::debug!("Wayland: Fensterlage wiederhergestellt");
    }
}

delegate_dispatch!(WinitState: [xdg_session_manager_v1::XdgSessionManagerV1: GlobalData] => SessionState);
delegate_dispatch!(WinitState: [xdg_session_v1::XdgSessionV1: GlobalData] => SessionState);
delegate_dispatch!(WinitState: [xdg_toplevel_session_v1::XdgToplevelSessionV1: GlobalData] => SessionState);
delegate_dispatch!(WinitState: [xx::xx_session_manager_v1::XxSessionManagerV1: GlobalData] => SessionState);
delegate_dispatch!(WinitState: [xx::xx_session_v1::XxSessionV1: GlobalData] => SessionState);
delegate_dispatch!(WinitState: [xx::xx_toplevel_session_v1::XxToplevelSessionV1: GlobalData] => SessionState);
