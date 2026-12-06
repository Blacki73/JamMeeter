//! The plugin's own window (LV2 UI), X11 UIs only.
//!
//! The UI runs on its own thread with its own X connection: we create a
//! top-level window, hand it to the UI as `ui:parent`, and call the UI's idle
//! interface ~30 times a second. The UI never touches the DSP instance (no
//! `instance-access`, unless the UI requires it, see below): control inputs travel as symbols and floats, UI → host
//! through [`FromUi::Write`], host → UI through [`UiHandle::set`]. Atom
//! messages (LSP: graphs, meters, file loading) and control outputs go
//! straight between this thread and the instance through its
//! [`UiLink`](crate::UiLink), lock-free; the URID map is the plugin's. Under
//! Wayland the window goes through XWayland; embedding into the mixer window
//! is not possible there, so it is always a window of its own.
//!
//! A UI that *requires* `instance-access`/`data-access` (DPF with direct
//! access, e.g. Cardinal) gets them ([`crate::Direct`]): it calls into the
//! running plugin from this thread. It holds the access until its cleanup;
//! the plugin's drop waits for that, and a rebuilt instance means the engine
//! closes and reopens the window (no relink). UIs that only list them as
//! optional (LSP) stay separated.
//!
//! The UI's library runs in our process: a crash in it takes the mixer down.
//! The library is never unloaded (several UI toolkits do not survive
//! `dlclose`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

use crate::{Host, UiLink};
use lm_i18n::tr;

const UI: &str = "http://lv2plug.in/ns/extensions/ui#";
const URID_MAP: &str = "http://lv2plug.in/ns/ext/urid#map";
const URID_UNMAP: &str = "http://lv2plug.in/ns/ext/urid#unmap";
const INSTANCE_ACCESS: &str = "http://lv2plug.in/ns/ext/instance-access";
const DATA_ACCESS: &str = "http://lv2plug.in/ns/ext/data-access";
const OPTIONS: &str = "http://lv2plug.in/ns/ext/options#options";
const SAMPLE_RATE: &str = "http://lv2plug.in/ns/ext/parameters#sampleRate";
const ATOM_FLOAT: &str = "http://lv2plug.in/ns/ext/atom#Float";
/// How often the UI's idle interface runs.
const IDLE: Duration = Duration::from_millis(33);

/// Where a plugin's X11 UI is and how its control ports are numbered.
/// Plain data, so it can be built on the engine thread and sent away.
#[derive(Debug, Clone)]
pub struct UiInfo {
    /// The host's features: their URID map is the one the plugin uses.
    pub features: Arc<livi::Features>,
    pub plugin_uri: String,
    pub ui_uri: String,
    pub binary: PathBuf,
    pub bundle: PathBuf,
    /// Control input ports: index → symbol.
    pub controls: Vec<(u32, String)>,
    /// The UI requires `instance-access` or `data-access` ([`crate::Direct`]).
    pub direct: bool,
    /// Graph rate, for the UI's `options` (`param:sampleRate`); set by the caller.
    pub sample_rate: f64,
}

impl Host {
    /// The plugin's X11 UI, if it has one this host can show.
    pub fn ui_info(&self, uri: &str) -> Option<UiInfo> {
        let p = self.world.iter_plugins().find(|p| p.uri() == uri)?;
        let raw = p.raw();
        let x11 = self.world.raw().new_uri(&format!("{UI}X11UI"));
        let ui = raw.uis()?.iter().find(|ui| ui.is_a(&x11))?;
        let path = |n: Option<lilv::node::Node>| n.and_then(|n| n.path()).map(|(_, p)| PathBuf::from(p));
        let binary = path(ui.binary_uri())?;
        let mut bundle = path(ui.bundle_uri())?;
        if !bundle.as_os_str().to_string_lossy().ends_with('/') {
            // LV2 wants the bundle path with its trailing slash.
            bundle = PathBuf::from(format!("{}/", bundle.display()));
        }
        let required = self.world.raw().new_uri("http://lv2plug.in/ns/lv2core#requiredFeature");
        let direct = self.world.raw().find_nodes(Some(&ui.uri()), &required, None).iter().any(|n| {
            n.as_uri().is_some_and(|u| u == INSTANCE_ACCESS || u == DATA_ACCESS)
        });
        Some(UiInfo {
            direct,
            sample_rate: 48_000.0,
            features: self.features.clone(),
            plugin_uri: uri.to_string(),
            ui_uri: ui.uri().as_uri()?.to_string(),
            binary,
            bundle,
            controls: p
                .ports_with_type(livi::PortType::ControlInput)
                .map(|port| (port.index.0 as u32, port.symbol.clone()))
                .collect(),
        })
    }

    /// Whether the plugin has an X11 UI (for the catalog).
    pub(crate) fn has_x11_ui(&self, raw: &lilv::plugin::Plugin) -> bool {
        let x11 = self.world.raw().new_uri(&format!("{UI}X11UI"));
        raw.uis().is_some_and(|uis| uis.iter().any(|ui| ui.is_a(&x11)))
    }
}

/// Messages from the UI thread.
#[derive(Debug)]
pub enum FromUi {
    /// The user moved a control in the plugin's window.
    Write { symbol: String, value: f32 },
    /// The window is gone (closed by the user, by [`UiHandle`] drop, or it
    /// failed to open: then with the reason).
    Closed(Option<String>),
}

enum ToUi {
    Set(String, f32),
    /// The instance was rebuilt (chain changed, rate changed): talk to this one.
    Relink(Option<Arc<UiLink>>),
    Close,
}

/// An open plugin window. Dropping it closes the window.
pub struct UiHandle {
    tx: mpsc::Sender<ToUi>,
    rx: mpsc::Receiver<FromUi>,
    direct: bool,
}

impl UiHandle {
    /// The window works on the instance directly: after a rebuild it must be
    /// reopened, [`UiHandle::relink`] does not reach it.
    pub fn is_direct(&self) -> bool {
        self.direct
    }

    /// Show a control's new value in the window.
    pub fn set(&self, symbol: &str, value: f32) {
        let _ = self.tx.send(ToUi::Set(symbol.to_string(), value));
    }

    /// Point the window at a new instance of the same plugin (`None`: no
    /// instance, e.g. it failed; the window then only edits values).
    pub fn relink(&self, link: Option<Arc<UiLink>>) {
        let _ = self.tx.send(ToUi::Relink(link));
    }

    /// Next message from the window, if any.
    pub fn try_recv(&self) -> Option<FromUi> {
        match self.rx.try_recv() {
            Ok(m) => Some(m),
            Err(mpsc::TryRecvError::Empty) => None,
            // Thread ended without a word (should not happen): closed.
            Err(mpsc::TryRecvError::Disconnected) => Some(FromUi::Closed(None)),
        }
    }
}

impl Drop for UiHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ToUi::Close);
    }
}

/// Open the plugin's window with these control values (symbol → value),
/// attached to the running instance's `link` if there is one. `direct`: the
/// running instance's access, needed when `info.direct`.
pub fn open(
    info: UiInfo,
    title: String,
    values: Vec<(String, f32)>,
    link: Option<Arc<UiLink>>,
    direct: Option<Arc<crate::Direct>>,
) -> UiHandle {
    let (tx, cmd_rx) = mpsc::channel();
    let (evt_tx, rx) = mpsc::channel();
    let is_direct = info.direct;
    let spawned = std::thread::Builder::new().name("lm-plugin-ui".into()).spawn(move || {
        let direct = if info.direct { direct } else { None };
        let reason = match &direct {
            None if info.direct => Some(tr!("this window needs the running plugin: switch it on first").to_string()),
            Some(d) if !d.acquire() => Some(tr!("the plugin is being rebuilt, try again").to_string()),
            _ => {
                let r = run(&info, &title, &values, link, direct.as_deref(), &cmd_rx, &evt_tx).err();
                if let Some(d) = &direct {
                    d.release();
                }
                r
            }
        };
        if let Some(r) = &reason {
            tracing::warn!("plugin UI {}: {r}", info.ui_uri);
        }
        let _ = evt_tx.send(FromUi::Closed(reason));
    });
    if let Err(e) = spawned {
        // The sender died with the closure: `rx` reports Closed on first poll.
        tracing::warn!("plugin UI thread: {e}");
    }
    UiHandle { tx, rx, direct: is_direct }
}

/// `data-access`: LV2_Extension_Data_Feature.
#[repr(C)]
struct DataAccess {
    data_access: Option<crate::ExtensionData>,
}

/// `options`: LV2_Options_Option (an array ends with a zeroed one).
#[repr(C)]
struct OptionsOption {
    context: u32,
    subject: u32,
    key: u32,
    size: u32,
    kind: u32,
    value: *const c_void,
}

// ---- LV2 UI ABI ---------------------------------------------------------------

#[repr(C)]
struct Feature {
    uri: *const c_char,
    data: *mut c_void,
}

#[repr(C)]
struct UridMap {
    handle: *mut c_void,
    map: extern "C" fn(*mut c_void, *const c_char) -> u32,
}

#[repr(C)]
struct UiResize {
    handle: *mut c_void,
    ui_resize: extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
}

#[repr(C)]
struct IdleInterface {
    idle: extern "C" fn(*mut c_void) -> c_int,
}

type WriteFn = extern "C" fn(*mut c_void, u32, u32, u32, *const c_void);

#[repr(C)]
struct Descriptor {
    uri: *const c_char,
    instantiate: Option<
        unsafe extern "C" fn(
            *const Descriptor,
            *const c_char,
            *const c_char,
            WriteFn,
            *mut c_void,
            *mut *mut c_void,
            *const *const Feature,
        ) -> *mut c_void,
    >,
    cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
    port_event: Option<unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void)>,
    extension_data: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

/// `controller` of the UI: float writes become [`FromUi::Write`], atom
/// writes go to the instance.
struct Controller {
    tx: mpsc::Sender<FromUi>,
    symbols: HashMap<u32, String>,
    event_transfer: u32,
    link: RefCell<Option<Arc<UiLink>>>,
    /// Atom messages the window sent (debug log), and how many found no room.
    sent: std::cell::Cell<(u32, u32)>,
    /// Everything the window sent to the plugin, in order, for a rebuilt
    /// instance: LSP's UI announces itself once at start and the plugin only
    /// sends graphs after that. Capped; the first message always stays.
    history: RefCell<Vec<(u32, Vec<u8>)>>,
    features: Option<Arc<livi::Features>>,
}

/// Upper bound of [`Controller::history`] in bytes.
const HISTORY_MAX: usize = 256 * 1024;

impl Controller {
    fn remember(&self, port: u32, bytes: &[u8]) {
        let mut h = self.history.borrow_mut();
        h.push((port, bytes.to_vec()));
        let mut total: usize = h.iter().map(|(_, b)| b.len()).sum();
        while total > HISTORY_MAX && h.len() > 2 {
            total -= h.remove(1).1.len();
        }
    }

    /// Replay the history into `link` (a new instance).
    fn replay(&self, link: &UiLink) {
        for (port, bytes) in self.history.borrow().iter() {
            link.from_ui.write(*port, &[bytes]);
        }
    }
}

extern "C" fn write_port(controller: *mut c_void, port: u32, size: u32, protocol: u32, buffer: *const c_void) {
    if controller.is_null() || buffer.is_null() {
        return;
    }
    let c = unsafe { &*(controller as *const Controller) };
    if protocol == 0 && size == 4 {
        // ui:floatProtocol: one control input.
        let value = unsafe { *(buffer as *const f32) };
        if let (Some(symbol), true) = (c.symbols.get(&port), value.is_finite()) {
            let _ = c.tx.send(FromUi::Write { symbol: symbol.clone(), value });
        }
    } else if protocol == c.event_transfer && size >= 8 {
        // atom:eventTransfer: one LV2_Atom (header + body) for an atom input.
        let bytes = unsafe { std::slice::from_raw_parts(buffer as *const u8, size as usize) };
        c.remember(port, bytes);
        if tracing::enabled!(tracing::Level::DEBUG) {
            let word = |i: usize| bytes.get(i..i + 4).map_or(0, |w| u32::from_ne_bytes([w[0], w[1], w[2], w[3]]));
            let f = c.features.as_ref();
            tracing::debug!(
                "plugin UI → port {port}: {} bytes, type {:?}, id {:?}, otype {:?}",
                bytes.len(),
                f.and_then(|f| f.uri(word(4))),
                f.and_then(|f| f.uri(word(8))),
                f.and_then(|f| f.uri(word(12)))
            );
        }
        if let Some(link) = c.link.borrow().as_ref() {
            let ok = link.from_ui.write(port, &[bytes]);
            let (n, dropped) = c.sent.get();
            c.sent.set((n + 1, dropped + u32::from(!ok)));
        }
    }
}

/// URID map/unmap: the plugin's own (`livi::Features`), so atom types match.
extern "C" fn map_uri(handle: *mut c_void, uri: *const c_char) -> u32 {
    if handle.is_null() || uri.is_null() {
        return 0;
    }
    let features = unsafe { &*(handle as *const livi::Features) };
    features.urid(unsafe { CStr::from_ptr(uri) })
}

extern "C" fn unmap_urid(handle: *mut c_void, urid: u32) -> *const c_char {
    if handle.is_null() {
        return std::ptr::null();
    }
    let features = unsafe { &*(handle as *const livi::Features) };
    // livi keeps its URIs as C strings: the &str points at one.
    features.uri(urid).map_or(std::ptr::null(), |s| s.as_ptr() as *const c_char)
}

#[repr(C)]
struct UridUnmap {
    handle: *mut c_void,
    unmap: extern "C" fn(*mut c_void, u32) -> *const c_char,
}

/// Size the UI asked for; applied to our window after the call returns.
struct ResizeRequest(std::cell::Cell<Option<(u16, u16)>>);

extern "C" fn ui_resize(handle: *mut c_void, w: c_int, h: c_int) -> c_int {
    if handle.is_null() || w <= 0 || h <= 0 {
        return 1;
    }
    let r = unsafe { &*(handle as *const ResizeRequest) };
    r.0.set(Some((w.min(u16::MAX as c_int) as u16, h.min(u16::MAX as c_int) as u16)));
    0
}

fn run(
    info: &UiInfo,
    title: &str,
    values: &[(String, f32)],
    link: Option<Arc<UiLink>>,
    direct: Option<&crate::Direct>,
    cmd_rx: &mpsc::Receiver<ToUi>,
    evt_tx: &mpsc::Sender<FromUi>,
) -> Result<(), String> {
    // --- our top-level window
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| tr!("no X11 connection: {error}", error = e))?;
    let screen = &conn.setup().roots[screen_num];
    let win = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        screen.root,
        0,
        0,
        640,
        400,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().background_pixel(screen.black_pixel).event_mask(EventMask::STRUCTURE_NOTIFY),
    )
    .map_err(|e| e.to_string())?;
    let atom = |name: &str| -> Result<u32, String> {
        Ok(conn.intern_atom(false, name.as_bytes()).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?.atom)
    };
    let (protocols, delete, utf8, net_name) = (atom("WM_PROTOCOLS")?, atom("WM_DELETE_WINDOW")?, atom("UTF8_STRING")?, atom("_NET_WM_NAME")?);
    let _ = conn.change_property32(PropMode::REPLACE, win, protocols, AtomEnum::ATOM, &[delete]);
    let _ = conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes());
    let _ = conn.change_property8(PropMode::REPLACE, win, net_name, utf8, title.as_bytes());
    let _ = conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"jammeeter-plugin\0JAMMeeter\0");
    conn.flush().map_err(|e| e.to_string())?;

    // --- the UI library
    let lib = unsafe { libloading::Library::new(&info.binary) }.map_err(|e| tr!("UI library: {error}", error = e))?;
    let lib = Box::leak(Box::new(lib));
    let entry: libloading::Symbol<unsafe extern "C" fn(u32) -> *const Descriptor> =
        unsafe { lib.get(b"lv2ui_descriptor\0") }.map_err(|e| format!("lv2ui_descriptor: {e}"))?;
    let desc = (0..)
        .map(|i| unsafe { entry(i) })
        .take_while(|d| !d.is_null())
        .find(|d| unsafe { CStr::from_ptr((**d).uri) }.to_str() == Ok(info.ui_uri.as_str()))
        .ok_or_else(|| tr!("{uri} not in the UI library", uri = info.ui_uri))?;
    let desc = unsafe { &*desc };
    let instantiate = desc.instantiate.ok_or("UI ohne instantiate")?;

    // --- features (they live until the end of this function)
    let features_ptr = Arc::as_ptr(&info.features) as *mut c_void;
    let map = Box::new(UridMap { handle: features_ptr, map: map_uri });
    let unmap = Box::new(UridUnmap { handle: features_ptr, unmap: unmap_urid });
    let event_transfer = info.features.urid(c"http://lv2plug.in/ns/ext/atom#eventTransfer");
    let resize_req = Box::new(ResizeRequest(Default::default()));
    let resize = Box::new(UiResize { handle: &*resize_req as *const ResizeRequest as *mut c_void, ui_resize });
    let uri_map = CString::new(URID_MAP).unwrap();
    let uri_unmap = CString::new(URID_UNMAP).unwrap();
    let uri_parent = CString::new(format!("{UI}parent")).unwrap();
    let uri_resize = CString::new(format!("{UI}resize")).unwrap();
    let uri_idle = CString::new(format!("{UI}idleInterface")).unwrap();
    let uri_options = CString::new(OPTIONS).unwrap();
    let uri_instance = CString::new(INSTANCE_ACCESS).unwrap();
    let uri_data = CString::new(DATA_ACCESS).unwrap();
    let rate = info.sample_rate as f32;
    let options = [
        OptionsOption {
            context: 0, // LV2_OPTIONS_INSTANCE
            subject: 0,
            key: info.features.urid(&CString::new(SAMPLE_RATE).unwrap()),
            size: 4,
            kind: info.features.urid(&CString::new(ATOM_FLOAT).unwrap()),
            value: &rate as *const f32 as *const c_void,
        },
        OptionsOption { context: 0, subject: 0, key: 0, size: 0, kind: 0, value: std::ptr::null() },
    ];
    let data_access = Box::new(DataAccess { data_access: direct.and_then(|d| d.extension_data()) });
    let mut features = vec![
        Feature { uri: uri_map.as_ptr(), data: &*map as *const UridMap as *mut c_void },
        Feature { uri: uri_unmap.as_ptr(), data: &*unmap as *const UridUnmap as *mut c_void },
        Feature { uri: uri_parent.as_ptr(), data: win as usize as *mut c_void },
        Feature { uri: uri_resize.as_ptr(), data: &*resize as *const UiResize as *mut c_void },
        // The host calls the idle interface (data: none).
        Feature { uri: uri_idle.as_ptr(), data: std::ptr::null_mut() },
        Feature { uri: uri_options.as_ptr(), data: options.as_ptr() as *mut c_void },
    ];
    if let Some(d) = direct {
        features.push(Feature { uri: uri_instance.as_ptr(), data: d.handle() });
        features.push(Feature { uri: uri_data.as_ptr(), data: &*data_access as *const DataAccess as *mut c_void });
    }
    let feature_ptrs: Vec<*const Feature> = features.iter().map(|f| f as *const Feature).chain([std::ptr::null()]).collect();

    let controller = Box::new(Controller {
        tx: evt_tx.clone(),
        symbols: info.controls.iter().map(|(i, s)| (*i, s.clone())).collect(),
        event_transfer,
        link: RefCell::new(None),
        sent: Default::default(),
        history: RefCell::new(Vec::new()),
        features: Some(info.features.clone()),
    });
    let attach = |l: Option<Arc<UiLink>>| {
        if let Some(old) = controller.link.replace(l.clone()) {
            old.attach(false);
        }
        if let Some(new) = &l {
            new.attach(true);
            controller.replay(new);
        }
    };
    attach(link);
    let index: HashMap<&str, u32> = info.controls.iter().map(|(i, s)| (s.as_str(), *i)).collect();
    let plugin_uri = CString::new(info.plugin_uri.as_str()).map_err(|e| e.to_string())?;
    let bundle = CString::new(info.bundle.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let mut widget: *mut c_void = std::ptr::null_mut();
    let handle = unsafe {
        instantiate(
            desc,
            plugin_uri.as_ptr(),
            bundle.as_ptr(),
            write_port,
            &*controller as *const Controller as *mut c_void,
            &mut widget,
            feature_ptrs.as_ptr(),
        )
    };
    if handle.is_null() {
        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        return Err(tr!("the plugin window could not be started").into());
    }
    let idle = desc.extension_data.and_then(|ext| {
        let uri = CString::new(format!("{UI}idleInterface")).unwrap();
        let p = unsafe { ext(uri.as_ptr()) } as *const IdleInterface;
        (!p.is_null()).then(|| unsafe { &*p })
    });
    let port_event = desc.port_event;
    let send = |symbol: &str, value: f32| {
        if let (Some(pe), Some(&i)) = (port_event, index.get(symbol)) {
            unsafe { pe(handle, i, 4, 0, &value as *const f32 as *const c_void) };
        }
    };
    for (symbol, value) in values {
        send(symbol, *value);
    }
    let apply_resize = |conn: &x11rb::rust_connection::RustConnection| {
        if let Some((w, h)) = resize_req.0.take() {
            let _ = conn.configure_window(win, &ConfigureWindowAux::new().width(w as u32).height(h as u32));
        }
    };
    apply_resize(&conn);
    let _ = conn.map_window(win);
    let _ = conn.flush();

    // --- loop
    // Atom messages from the plugin, 8-byte aligned for the UI.
    let mut atom_buf = vec![0u64; crate::UI_RING / 8];
    let mut last_out: Vec<u32> = Vec::new();
    let (mut got, mut outs, mut ticks) = (0u32, 0u32, 0u32);
    'run: loop {
        ticks += 1;
        if ticks % 30 == 0 {
            let (sent, dropped) = controller.sent.take();
            tracing::debug!("plugin UI: {got} atoms in, {sent} out ({dropped} dropped), {outs} output values");
            (got, outs) = (0, 0);
        }
        loop {
            match cmd_rx.try_recv() {
                Ok(ToUi::Set(symbol, value)) => send(&symbol, value),
                Ok(ToUi::Relink(l)) => {
                    attach(l);
                    last_out.clear(); // resend every output to the new instance's values
                }
                Ok(ToUi::Close) | Err(mpsc::TryRecvError::Disconnected) => break 'run,
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if direct.is_some_and(|d| d.is_revoked()) {
            break; // the instance is going away
        }
        if let (Some(pe), Some(link)) = (port_event, controller.link.borrow().clone()) {
            let bytes = unsafe { std::slice::from_raw_parts_mut(atom_buf.as_mut_ptr() as *mut u8, atom_buf.len() * 8) };
            while let Some((port, len)) = link.to_ui.read(bytes) {
                unsafe { pe(handle, port, len as u32, event_transfer, bytes.as_ptr() as *const c_void) };
                got += 1;
            }
            last_out.resize(link.outputs.len(), u32::MAX);
            for (k, out) in link.outputs.iter().enumerate() {
                let bits = out.load(Ordering::Relaxed);
                if bits != last_out[k] {
                    last_out[k] = bits;
                    outs += 1;
                    let v = f32::from_bits(bits);
                    unsafe { pe(handle, link.out_ports[k], 4, 0, &v as *const f32 as *const c_void) };
                }
            }
        }
        while let Ok(Some(ev)) = conn.poll_for_event() {
            if let Event::ClientMessage(m) = ev {
                if m.window == win && m.data.as_data32()[0] == delete {
                    break 'run;
                }
            }
        }
        if let Some(i) = idle {
            if (i.idle)(handle) != 0 {
                break; // the UI closed itself
            }
        }
        apply_resize(&conn);
        let _ = conn.flush();
        std::thread::sleep(IDLE);
    }
    attach(None);
    if let Some(cleanup) = desc.cleanup {
        unsafe { cleanup(handle) };
    }
    let _ = conn.destroy_window(win);
    let _ = conn.flush();
    // Keep the features alive until after cleanup.
    drop((controller, map, unmap, resize, resize_req, data_access));
    let _ = &options;
    Ok(())
}
