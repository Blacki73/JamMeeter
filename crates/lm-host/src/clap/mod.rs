//! CLAP plugin host (docs/PlanClapPlugins.md), next to the LV2 host in this
//! crate. Only loaded when the user switches CLAP on in the settings.
//!
//! Threading follows CLAP: everything but `process` happens on the main
//! thread, which for running plugins is the engine thread. [`ClapHost`]
//! keeps the instances there; [`ClapPlugin`] carries their activated audio
//! processors into a strip's insert chain on the RT thread. When the chain
//! is dropped (engine thread), [`ClapHost::collect`] frees the instances.

mod gui;
pub(crate) mod handlers;
mod params;
mod plugin;
pub mod scan;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Instant;

use base64::Engine as _;
use clack_extensions::latency::PluginLatency;
use clack_extensions::params::PluginParams;
use clack_extensions::posix_fd::{FdFlags, PluginPosixFd};
use clack_extensions::state::PluginState;
use clack_extensions::timer::{PluginTimer, TimerId};
use clack_host::prelude::*;
use lm_i18n::tr;
use lm_protocol::PluginFormat;

pub use params::{to_param_info, ClapParams, RawParam};
pub use plugin::ClapPlugin;
pub use scan::{Cache, ScanResult};

use handlers::{Handlers, MainState, SharedState};
use params::Controls;
use plugin::Proc;

use crate::{HostError, MAX_BLOCK};

pub(crate) type Instance = PluginInstance<Handlers>;

fn host_info() -> HostInfo {
    HostInfo::new("JAMMeeter", "JAMMeeter", "", env!("CARGO_PKG_VERSION"))
        .expect("no NUL in static strings")
}

/// Create (and `init`) one instance of plugin `id` from `entry` on the
/// calling thread, which becomes its main thread.
pub(crate) fn create_instance(
    entry: &PluginEntry,
    id: &str,
    name: &str,
) -> Result<Instance, String> {
    let cid = scan::c_id(id)?;
    PluginInstance::<Handlers>::new(
        |_| SharedState::new(name),
        |shared| MainState::new(shared),
        entry,
        &cid,
        &host_info(),
    )
    .map_err(|e| tr!("the plugin could not be started ({error})", error = e))
}

/// The CLAP id of a plugin key (`clap:<id>`).
pub fn plugin_id(uri: &str) -> Option<&str> {
    uri.strip_prefix(PluginFormat::CLAP_PREFIX)
}

/// Handle of a running plugin on the engine thread (state, window,
/// restart requests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClapKey(u64);

/// What [`ClapHost::pump`] has to tell the engine.
#[derive(Debug, PartialEq)]
pub enum ClapEvent {
    /// The plugin's window was closed (by the user or because it failed).
    WindowClosed(ClapKey, Option<String>),
}

struct Live {
    key: ClapKey,
    uri: String,
    name: String,
    insts: Vec<Instance>,
    alive: Weak<()>,
    window: Option<gui::Window>,
}

/// The CLAP host on the engine thread.
pub struct ClapHost {
    /// Plugin key → its file (from the scan).
    files: BTreeMap<String, PathBuf>,
    /// Loaded plugin files. Never unloaded while the host lives.
    entries: HashMap<PathBuf, PluginEntry>,
    live: Vec<Live>,
    next_key: u64,
    gui: gui::Display,
    /// Recent restarts per plugin key (loop guard, [`allow_restart`]).
    restart_log: HashMap<String, Vec<Instant>>,
}

/// At most this many restarts of one plugin within [`RESTART_WINDOW`].
const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(10);

/// Loop guard: a plugin that asks for a restart after every restart would
/// rebuild its chain 30 times a second. `log` = its recent restarts; true
/// (and logged) if one more is allowed now.
fn allow_restart(log: &mut Vec<Instant>, now: Instant) -> bool {
    log.retain(|t| now.duration_since(*t) < RESTART_WINDOW);
    if log.len() >= MAX_RESTARTS {
        return false;
    }
    log.push(now);
    true
}

impl ClapHost {
    pub fn new(scan: &ScanResult) -> Self {
        Self {
            files: scan.files.clone(),
            entries: HashMap::new(),
            live: Vec::new(),
            next_key: 1,
            gui: gui::Display::default(),
            restart_log: HashMap::new(),
        }
    }

    /// No instance left (all chains with CLAP plugins are gone and
    /// collected): the host can be dropped, unloading its plugin files.
    pub fn is_idle(&self) -> bool {
        self.live.is_empty()
    }

    /// A new scan's files (running plugins keep their loaded files).
    pub fn update(&mut self, scan: &ScanResult) {
        self.files = scan.files.clone();
    }

    pub fn has(&self, uri: &str) -> bool {
        self.files.contains_key(uri)
    }

    fn entry(&mut self, uri: &str) -> Result<PluginEntry, HostError> {
        let file = self
            .files
            .get(uri)
            .ok_or_else(|| HostError::NotFound(uri.into()))?
            .clone();
        if let Some(e) = self.entries.get(&file) {
            return Ok(e.clone());
        }
        // SAFETY: loading the plugin's library runs its code; the scan has
        // done so before without crashing.
        let e = unsafe { PluginEntry::load(&file) }
            .map_err(|e| HostError::Instantiate(format!("{}: {e}", file.display())))?;
        self.entries.insert(file, e.clone());
        Ok(e)
    }

    /// Instantiate plugin `uri` for a stereo strip at `rate`: a stereo plugin
    /// once, a mono plugin twice (dual mono). `state` (from [`Self::save_state`])
    /// is loaded before activation. Engine thread only.
    pub fn instantiate(
        &mut self,
        uri: &str,
        name: &str,
        rate: f64,
        state: Option<&str>,
    ) -> Result<(ClapPlugin, ClapParams, ClapKey), HostError> {
        let id = plugin_id(uri)
            .ok_or_else(|| HostError::NotFound(uri.into()))?
            .to_string();
        let entry = self.entry(uri)?;
        let mut first = create_instance(&entry, &id, name)
            .map_err(|e| HostError::Instantiate(format!("{name}: {e}")))?;
        let ports = scan::main_ports(&mut first);
        let (copies, channels) = match ports.as_ref().map(|p| (p.main_in, p.main_out, p.extra_in)) {
            Some((2, 2, 0)) => (1, 2),
            Some((1, 1, 0)) => (2, 1),
            other => {
                let (i, o, x) = other.unwrap_or((0, 0, 0));
                return Err(HostError::NotStereo {
                    uri: uri.into(),
                    inputs: (i + x) as usize,
                    outputs: o as usize,
                });
            }
        };
        let state = match state {
            Some(s) => Some(
                base64::engine::general_purpose::STANDARD
                    .decode(s)
                    .map_err(|e| HostError::State(e.to_string()))?,
            ),
            None => None,
        };
        let mut insts = vec![first];
        for _ in 1..copies {
            insts.push(
                create_instance(&entry, &id, name)
                    .map_err(|e| HostError::Instantiate(format!("{name}: {e}")))?,
            );
        }
        // The state first: the values below are then the restored ones (the
        // first run sends them all, so they must not undo the state).
        let mut state_error = None;
        if let Some(bytes) = &state {
            for inst in &mut insts {
                if let Err(e) = load_state(inst, bytes) {
                    state_error = Some(e);
                }
            }
        }
        // The parameters the FX window shows, with their current values.
        let raw = scan::read_params(&mut insts[0]);
        let shown: Vec<(u32, f64)> = {
            let first = &mut insts[0];
            let ext = first.plugin_shared_handle().get_extension::<PluginParams>();
            let handle = first.plugin_handle();
            raw.iter()
                .filter(|(p, _)| to_param_info(p, |_| None).is_some())
                .map(|(p, _)| {
                    (
                        p.id,
                        ext.and_then(|x| x.get_value(&handle, ClapId::new(p.id)))
                            .unwrap_or(p.default),
                    )
                })
                .collect()
        };
        let controls = Arc::new(Controls::new(&shown));
        let config = PluginAudioConfiguration {
            sample_rate: rate,
            min_frames_count: 1,
            max_frames_count: MAX_BLOCK as u32,
        };
        let mut procs = Vec::with_capacity(copies);
        for inst in &mut insts {
            let params = inst.plugin_shared_handle().get_extension::<PluginParams>();
            let stopped = inst
                .activate(|_, _| (), config)
                .map_err(|e| HostError::Instantiate(format!("{name}: {e}")))?;
            procs.push(Proc::new(stopped, channels, &controls, params));
        }
        if let Some(e) = state_error {
            tracing::warn!("CLAP {name}: {e}");
        }
        if let Some(lat) = insts[0]
            .plugin_shared_handle()
            .get_extension::<PluginLatency>()
        {
            let samples = lat.get(&insts[0].plugin_handle());
            controls
                .latency
                .store((samples as f32).to_bits(), Ordering::Relaxed);
        }
        let alive = Arc::new(());
        let key = ClapKey(self.next_key);
        self.next_key += 1;
        // Latency reported or restart asked for while being activated: that
        // is how CLAP plugins announce their latency (read just above), not
        // a reason to rebuild (that would loop: DPF does it every time).
        for inst in &insts {
            inst.access_shared_handler(|s| s.restart.store(false, Ordering::Release));
            inst.access_handler(|m| m.latency_changed.set(false));
        }
        self.live.push(Live {
            key,
            uri: uri.to_string(),
            name: name.to_string(),
            insts,
            alive: Arc::downgrade(&alive),
            window: None,
        });
        Ok((
            ClapPlugin::new(procs, controls.clone(), alive),
            ClapParams(controls),
            key,
        ))
    }

    fn live_mut(&mut self, key: ClapKey) -> Option<&mut Live> {
        self.live.iter_mut().find(|l| l.key == key)
    }

    /// The running plugin's state (base64 of `clap.state`), None when it is
    /// gone or has no state. Engine thread, while the plugin runs (CLAP
    /// allows that).
    pub fn save_state(&mut self, key: ClapKey) -> Option<String> {
        let live = self.live_mut(key)?;
        if live.alive.strong_count() == 0 {
            return None;
        }
        let inst = &mut live.insts[0];
        let ext = inst.plugin_shared_handle().get_extension::<PluginState>()?;
        let mut bytes = Vec::new();
        ext.save(&inst.plugin_handle(), &mut bytes).ok()?;
        Some(base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    /// Free the instances whose chain has been dropped (and close their
    /// windows). Engine thread, after dropping replaced chains.
    pub fn collect(&mut self) {
        let mut gone = Vec::new();
        self.live.retain_mut(|l| {
            if l.alive.strong_count() == 0 {
                gone.push((l.window.take(), std::mem::take(&mut l.insts)));
                false
            } else {
                true
            }
        });
        for (window, mut insts) in gone {
            if let Some(w) = window {
                self.gui.close(w, &mut insts[0]);
            }
            drop(insts); // deactivates and destroys
        }
    }

    /// Plugins that asked to be restarted (changed latency, ports or
    /// parameters): the engine rebuilds their chain.
    pub fn take_restarts(&mut self) -> Vec<ClapKey> {
        let mut out = Vec::new();
        for l in &self.live {
            let asked = l.insts.iter().fold(false, |acc, i| {
                let r = i.access_shared_handler(|s| s.restart.swap(false, Ordering::AcqRel));
                let lat = i.access_handler(|m| m.latency_changed.replace(false));
                acc | r | lat
            });
            if !asked || l.alive.strong_count() == 0 {
                continue;
            }
            let log = self.restart_log.entry(l.uri.clone()).or_default();
            if allow_restart(log, Instant::now()) {
                out.push(l.key);
            } else if log.len() == MAX_RESTARTS {
                // Once per burst: the plugin keeps asking; it runs on as it is.
                tracing::warn!(
                    "CLAP {}: asks for restarts again and again, ignored for now",
                    l.name
                );
                log.push(Instant::now());
            }
        }
        out
    }

    /// Whether [`Self::pump`] has work: open windows, timers, file
    /// descriptors, or a plugin waiting for its main-thread callback.
    pub fn wants_pump(&self) -> bool {
        self.live.iter().any(|l| {
            l.window.is_some()
                || l.insts.iter().any(|i| {
                    i.access_shared_handler(|s| s.callback.load(Ordering::Acquire))
                        || i.access_handler(|m| {
                            !m.timers.borrow().is_empty() || !m.fds.borrow().is_empty()
                        })
                })
        })
    }

    /// Main-thread service for every running plugin (engine thread, ~100 Hz
    /// while [`Self::wants_pump`]): `on_main_thread`, timers, file
    /// descriptors, the windows.
    pub fn pump(&mut self) -> Vec<ClapEvent> {
        let now = Instant::now();
        for l in &mut self.live {
            for inst in &mut l.insts {
                if inst.access_shared_handler(|s| s.callback.swap(false, Ordering::AcqRel)) {
                    inst.call_on_main_thread_callback();
                }
                let due = inst.access_handler(|m| m.due_timers(now));
                if !due.is_empty() {
                    if let Some(t) = inst.plugin_shared_handle().get_extension::<PluginTimer>() {
                        for id in due {
                            t.on_timer(&inst.plugin_handle(), TimerId(id));
                        }
                    }
                }
                let fds = inst.access_handler(|m| m.fds.borrow().clone());
                if !fds.is_empty() {
                    let ready = poll_fds(&fds);
                    if let Some(ext) = inst.plugin_shared_handle().get_extension::<PluginPosixFd>()
                    {
                        for (fd, flags) in ready {
                            ext.on_fd(&inst.plugin_handle(), fd, flags);
                        }
                    }
                }
            }
        }
        let mut events = Vec::new();
        let Self { live, gui, .. } = self;
        gui.poll();
        for l in live.iter_mut() {
            let Some(w) = l.window.as_mut() else { continue };
            if let Some(reason) = gui.service(w, &mut l.insts[0]) {
                let w = l.window.take().expect("checked above");
                gui.close(w, &mut l.insts[0]);
                events.push(ClapEvent::WindowClosed(l.key, reason));
            }
        }
        events
    }

    /// Open the plugin's own window. Engine thread.
    pub fn open_window(&mut self, key: ClapKey, title: &str) -> Result<(), String> {
        let Self { live, gui, .. } = self;
        let l = live
            .iter_mut()
            .find(|l| l.key == key)
            .ok_or_else(|| tr!("the plugin is not running").to_string())?;
        if l.window.is_some() {
            return Ok(());
        }
        let title = if title.is_empty() {
            l.name.clone()
        } else {
            title.to_string()
        };
        l.window = Some(gui.open(&mut l.insts[0], &title)?);
        Ok(())
    }

    pub fn close_window(&mut self, key: ClapKey) {
        let Self { live, gui, .. } = self;
        if let Some(l) = live.iter_mut().find(|l| l.key == key) {
            if let Some(w) = l.window.take() {
                gui.close(w, &mut l.insts[0]);
            }
        }
    }

    pub fn has_window(&self, key: ClapKey) -> bool {
        self.live.iter().any(|l| l.key == key && l.window.is_some())
    }

    /// Close every window and free every instance whose chain is gone
    /// (shutdown, host switched off).
    pub fn close_all_windows(&mut self) {
        let keys: Vec<ClapKey> = self
            .live
            .iter()
            .filter(|l| l.window.is_some())
            .map(|l| l.key)
            .collect();
        for k in keys {
            self.close_window(k);
        }
    }
}

fn load_state(inst: &mut Instance, bytes: &[u8]) -> Result<(), String> {
    let ext = inst
        .plugin_shared_handle()
        .get_extension::<PluginState>()
        .ok_or_else(|| "no state extension".to_string())?;
    ext.load(&inst.plugin_handle(), &mut &bytes[..])
        .map_err(|e| e.to_string())
}

/// Which of `fds` are ready now (no waiting).
fn poll_fds(fds: &[(std::os::fd::RawFd, FdFlags)]) -> Vec<(std::os::fd::RawFd, FdFlags)> {
    let mut pfds: Vec<libc::pollfd> = fds
        .iter()
        .map(|(fd, f)| {
            let mut events = 0;
            if f.contains(FdFlags::READ) {
                events |= libc::POLLIN;
            }
            if f.contains(FdFlags::WRITE) {
                events |= libc::POLLOUT;
            }
            libc::pollfd {
                fd: *fd,
                events,
                revents: 0,
            }
        })
        .collect();
    // SAFETY: a valid array of pollfd of the given length; timeout 0.
    let n = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 0) };
    if n <= 0 {
        return Vec::new();
    }
    pfds.iter()
        .filter(|p| p.revents != 0)
        .map(|p| {
            let mut f = FdFlags::empty();
            if p.revents & libc::POLLIN != 0 {
                f |= FdFlags::READ;
            }
            if p.revents & libc::POLLOUT != 0 {
                f |= FdFlags::WRITE;
            }
            if p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                f |= FdFlags::ERROR;
            }
            (p.fd, f)
        })
        .collect()
}

#[cfg(test)]
mod tests;
