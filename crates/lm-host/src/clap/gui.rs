//! The plugin's own window for CLAP plugins (X11 only, like LV2).
//!
//! Unlike LV2 there is no separate UI library: the window belongs to the
//! running instance and CLAP calls it on the main thread, i.e. the engine
//! thread. We create a top-level window (our own X connection, shared by
//! all CLAP windows) and embed the plugin's window into it; a plugin that
//! can only float opens its own top-level. Events and resize requests are
//! served from [`super::ClapHost::pump`].

use std::ffi::CString;
use std::sync::atomic::Ordering;

use clack_extensions::gui::{
    GuiApiType, GuiConfiguration, GuiSize, PluginGui, Window as ClapWindow,
};
use lm_i18n::tr;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::Instance;

struct Conn {
    conn: RustConnection,
    root: u32,
    black: u32,
    protocols: u32,
    delete: u32,
    utf8: u32,
    net_name: u32,
}

/// The X connection for every CLAP window, opened with the first one.
#[derive(Default)]
pub(crate) struct Display {
    conn: Option<Conn>,
    /// Events read in this pump round, for every window.
    events: Vec<Event>,
}

/// One open plugin window.
pub(crate) struct Window {
    /// Our top-level (embedded plugins); None for a floating plugin window.
    xid: Option<u32>,
    gui: PluginGui,
}

impl Display {
    fn conn(&mut self) -> Result<&Conn, String> {
        if self.conn.is_none() {
            let (conn, screen_num) =
                x11rb::connect(None).map_err(|e| tr!("no X11 connection: {error}", error = e))?;
            let screen = &conn.setup().roots[screen_num];
            let (root, black) = (screen.root, screen.black_pixel);
            let atom = |name: &str| -> Result<u32, String> {
                Ok(conn
                    .intern_atom(false, name.as_bytes())
                    .map_err(|e| e.to_string())?
                    .reply()
                    .map_err(|e| e.to_string())?
                    .atom)
            };
            let (protocols, delete, utf8, net_name) = (
                atom("WM_PROTOCOLS")?,
                atom("WM_DELETE_WINDOW")?,
                atom("UTF8_STRING")?,
                atom("_NET_WM_NAME")?,
            );
            self.conn = Some(Conn {
                conn,
                root,
                black,
                protocols,
                delete,
                utf8,
                net_name,
            });
        }
        Ok(self.conn.as_ref().expect("just set"))
    }

    /// Open the window of `inst` (engine thread).
    pub fn open(&mut self, inst: &mut Instance, title: &str) -> Result<Window, String> {
        let gui = inst
            .plugin_shared_handle()
            .get_extension::<PluginGui>()
            .ok_or_else(|| tr!("the plugin has no window").to_string())?;
        let embedded = GuiConfiguration {
            api_type: GuiApiType::X11,
            is_floating: false,
        };
        let floating = GuiConfiguration {
            api_type: GuiApiType::X11,
            is_floating: true,
        };
        inst.access_shared_handler(|s| {
            s.gui_closed.store(false, Ordering::Release);
            s.gui_resize.lock().map(|mut r| *r = None).ok();
        });
        let handle = inst.plugin_handle();
        let ctitle = CString::new(title.replace('\0', "")).unwrap_or_default();
        let can_embed = gui.is_api_supported(&handle, embedded);
        let can_float = gui.is_api_supported(&handle, floating);
        tracing::debug!(
            "CLAP window {title:?}: x11 embedded {can_embed}, floating {can_float}, preferred {:?}",
            gui.get_preferred_api(&handle)
        );
        let failed = |step: &str| {
            tr!(
                "the plugin window could not be started ({step})",
                step = step
            )
        };
        let mut error = None;
        if can_embed {
            match self.open_embedded(gui, &handle, embedded, title) {
                Ok(w) => return Ok(w),
                Err(step) => {
                    tracing::warn!("CLAP window {title:?}: embedded window failed at {step}");
                    error = Some(failed(step));
                }
            }
        }
        if can_float {
            if gui.create(&handle, floating).is_err() {
                tracing::warn!("CLAP window {title:?}: floating window failed at create");
                return Err(failed("create"));
            }
            gui.suggest_title(&handle, &ctitle);
            if gui.show(&handle).is_err() {
                // Some plugins show their window on create already.
                tracing::warn!(
                    "CLAP window {title:?}: show() of the floating window returned false"
                );
            }
            return Ok(Window { xid: None, gui });
        }
        Err(error.unwrap_or_else(|| tr!("the plugin has no window").to_string()))
    }

    /// The plugin's window inside a top-level of ours. `Err(step)` names
    /// the CLAP call that failed (everything is undone then).
    fn open_embedded(
        &mut self,
        gui: PluginGui,
        handle: &clack_host::prelude::PluginMainThreadHandle,
        config: GuiConfiguration,
        title: &str,
    ) -> Result<Window, &'static str> {
        let c = self.conn().map_err(|_| "X11")?;
        gui.create(handle, config).map_err(|_| "create")?;
        let _ = gui.set_scale(handle, 1.0); // X11 plugins usually refuse: they scale themselves
        let size = gui
            .get_size(handle)
            .filter(|s| s.width > 0 && s.height > 0)
            .unwrap_or(GuiSize {
                width: 640,
                height: 400,
            });
        let Ok(win) = top_level(c, title, size) else {
            gui.destroy(handle);
            return Err("X11");
        };
        // Mapped before the plugin sees it: some toolkits read the parent's
        // attributes when they attach.
        let _ = c.conn.map_window(win);
        let _ = c.conn.flush();
        // SAFETY: `win` lives until `close`, which destroys the plugin's
        // window first.
        if unsafe { gui.set_parent(handle, ClapWindow::from_x11_handle(win.into())) }.is_err() {
            gui.destroy(handle);
            let _ = c.conn.destroy_window(win);
            let _ = c.conn.flush();
            return Err("set_parent");
        }
        if gui.show(handle).is_err() {
            // Optional for an embedded window (many plugins return false or
            // do not implement it): the window is in our top-level anyway.
            tracing::debug!("CLAP window {title:?}: show() returned false (embedded, ignored)");
        }
        // The size may only be known once the window exists.
        if let Some(s) = gui
            .get_size(handle)
            .filter(|s| s.width > 0 && s.height > 0 && *s != size)
        {
            let _ = c.conn.configure_window(
                win,
                &ConfigureWindowAux::new().width(s.width).height(s.height),
            );
        }
        let _ = c.conn.flush();
        Ok(Window {
            xid: Some(win),
            gui,
        })
    }

    /// Read the X events of this pump round (call once before [`Self::service`]).
    pub fn poll(&mut self) {
        self.events.clear();
        if let Some(c) = &self.conn {
            while let Ok(Some(e)) = c.conn.poll_for_event() {
                self.events.push(e);
            }
        }
    }

    /// Serve one window: resize requests, close. `Some(reason)` when it has
    /// to be closed (reason None = closed by the user).
    pub fn service(&mut self, w: &mut Window, inst: &mut Instance) -> Option<Option<String>> {
        if inst.access_shared_handler(|s| s.gui_closed.swap(false, Ordering::AcqRel)) {
            return Some(None);
        }
        let wanted =
            inst.access_shared_handler(|s| s.gui_resize.lock().ok().and_then(|mut r| r.take()));
        let handle = inst.plugin_handle();
        let xid = w.xid?;
        let c = self.conn.as_ref()?;
        for e in &self.events {
            match e {
                Event::ClientMessage(m)
                    if m.window == xid
                        && m.type_ == c.protocols
                        && m.data.as_data32()[0] == c.delete =>
                {
                    return Some(None)
                }
                Event::ConfigureNotify(n) if n.window == xid && w.gui.can_resize(&handle) => {
                    let want = GuiSize {
                        width: n.width.into(),
                        height: n.height.into(),
                    };
                    let fit = w.gui.adjust_size(&handle, want).unwrap_or(want);
                    if w.gui.get_size(&handle) != Some(fit) {
                        let _ = w.gui.set_size(&handle, fit);
                    }
                }
                Event::DestroyNotify(n) if n.window == xid => {
                    return Some(Some(tr!("the plugin window was closed").into()))
                }
                _ => {}
            }
        }
        if let Some((width, height)) = wanted {
            let _ = c
                .conn
                .configure_window(xid, &ConfigureWindowAux::new().width(width).height(height));
            let _ = c.conn.flush();
            let _ = w.gui.set_size(&handle, GuiSize { width, height });
        }
        None
    }

    /// Close a window: the plugin's window first, then ours.
    pub fn close(&mut self, w: Window, inst: &mut Instance) {
        let handle = inst.plugin_handle();
        let _ = w.gui.hide(&handle);
        w.gui.destroy(&handle);
        if let (Some(xid), Some(c)) = (w.xid, &self.conn) {
            let _ = c.conn.destroy_window(xid);
            let _ = c.conn.flush();
        }
    }
}

fn top_level(c: &Conn, title: &str, size: GuiSize) -> Result<u32, String> {
    let win = c.conn.generate_id().map_err(|e| e.to_string())?;
    c.conn
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            win,
            c.root,
            0,
            0,
            size.width.clamp(64, 4096) as u16,
            size.height.clamp(64, 4096) as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new()
                .background_pixel(c.black)
                .event_mask(EventMask::STRUCTURE_NOTIFY),
        )
        .map_err(|e| e.to_string())?;
    let _ = c.conn.change_property32(
        PropMode::REPLACE,
        win,
        c.protocols,
        AtomEnum::ATOM,
        &[c.delete],
    );
    let _ = c.conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        title.as_bytes(),
    );
    let _ = c
        .conn
        .change_property8(PropMode::REPLACE, win, c.net_name, c.utf8, title.as_bytes());
    let _ = c.conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"jammeeter-plugin\0JAMMeeter\0",
    );
    c.conn.flush().map_err(|e| e.to_string())?;
    Ok(win)
}
