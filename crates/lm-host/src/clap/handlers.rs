//! What a CLAP plugin can ask of us (the host side of the CLAP extensions).
//!
//! Threads in CLAP terms: the *main thread* is the thread that created the
//! instance (the engine thread at runtime, the scan thread while scanning);
//! the *audio thread* is whichever thread runs `process` (marked per call by
//! [`AudioThread`]). Requests that need the main thread are only
//! recorded here and served from [`super::ClapHost::pump`] / the engine's
//! 30 Hz tick.

use std::cell::{Cell, RefCell};
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use clack_extensions::audio_ports::{AudioPortRescanFlags, HostAudioPorts, HostAudioPortsImpl};
use clack_extensions::gui::{GuiSize, HostGui, HostGuiImpl};
use clack_extensions::latency::{HostLatency, HostLatencyImpl};
use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::params::{
    HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamRescanFlags,
};
use clack_extensions::posix_fd::{FdFlags, HostPosixFd, HostPosixFdImpl};
use clack_extensions::state::{HostState, HostStateImpl};
use clack_extensions::thread_check::{HostThreadCheck, HostThreadCheckImpl};
use clack_extensions::timer::{HostTimer, HostTimerImpl, TimerId};
use clack_host::prelude::*;

thread_local! {
    static AUDIO_THREAD: Cell<bool> = const { Cell::new(false) };
}

/// While it lives, the calling thread counts as the audio thread (it runs a
/// plugin's `process`). The RT thread runs only plugins; the engine thread
/// also runs the probe before a chain is installed, so the mark is undone.
pub(crate) struct AudioThread(bool);

impl AudioThread {
    pub fn enter() -> Self {
        Self(AUDIO_THREAD.with(|a| a.replace(true)))
    }
}

impl Drop for AudioThread {
    fn drop(&mut self) {
        AUDIO_THREAD.with(|a| a.set(self.0));
    }
}

/// Shortest timer period we serve (the pump runs every 10 ms).
const MIN_TIMER: Duration = Duration::from_millis(10);

pub(crate) struct Handlers;

impl HostHandlers for Handlers {
    type Shared<'a> = SharedState;
    type MainThread<'a> = MainState<'a>;
    type AudioProcessor<'a> = ();

    fn declare_extensions(builder: &mut HostExtensions<Self>, _shared: &Self::Shared<'_>) {
        builder
            .register::<HostLog>()
            .register::<HostThreadCheck>()
            .register::<HostParams>()
            .register::<HostLatency>()
            .register::<HostState>()
            .register::<HostAudioPorts>()
            .register::<HostGui>()
            .register::<HostTimer>()
            .register::<HostPosixFd>();
    }
}

/// Thread-safe part: flags the plugin raises from any thread.
pub(crate) struct SharedState {
    /// For log lines.
    pub name: String,
    main_thread: ThreadId,
    /// `request_restart`: deactivate and activate again (latency changed …).
    pub restart: AtomicBool,
    /// `request_callback`: call `on_main_thread` on the main thread.
    pub callback: AtomicBool,
    /// `params.request_flush`: the plugin has parameter changes for us.
    pub flush: AtomicBool,
    /// The window asks for a new size.
    pub gui_resize: Mutex<Option<(u32, u32)>>,
    /// A floating window was closed by the user.
    pub gui_closed: AtomicBool,
}

impl SharedState {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            main_thread: std::thread::current().id(),
            restart: AtomicBool::new(false),
            callback: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            gui_resize: Mutex::new(None),
            gui_closed: AtomicBool::new(false),
        }
    }
}

impl<'a> SharedHandler<'a> for SharedState {
    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }

    fn request_process(&self) {
        // Our plugins are processed all the time while they are switched on.
    }

    fn request_callback(&self) {
        self.callback.store(true, Ordering::Release);
    }
}

impl HostLogImpl for SharedState {
    fn log(&self, severity: LogSeverity, message: &str) {
        match severity {
            LogSeverity::Debug => tracing::debug!("CLAP {}: {message}", self.name),
            LogSeverity::Info => tracing::info!("CLAP {}: {message}", self.name),
            LogSeverity::Warning => tracing::warn!("CLAP {}: {message}", self.name),
            _ => tracing::warn!("CLAP {} ({severity:?}): {message}", self.name),
        }
    }
}

impl HostThreadCheckImpl for SharedState {
    fn is_main_thread(&self) -> bool {
        std::thread::current().id() == self.main_thread
    }

    fn is_audio_thread(&self) -> bool {
        AUDIO_THREAD.with(|a| a.get())
    }
}

impl HostParamsImplShared for SharedState {
    fn request_flush(&self) {
        self.flush.store(true, Ordering::Release);
    }
}

impl HostGuiImpl for SharedState {
    fn resize_hints_changed(&self) {}

    fn request_resize(&self, new_size: GuiSize) -> Result<(), HostError> {
        *self
            .gui_resize
            .lock()
            .map_err(|_| HostError::Message("poisoned"))? = Some((new_size.width, new_size.height));
        Ok(())
    }

    fn request_show(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn request_hide(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn closed(&self, _was_destroyed: bool) {
        self.gui_closed.store(true, Ordering::Release);
    }
}

/// A timer the plugin registered.
pub(crate) struct Timer {
    pub id: u32,
    pub period: Duration,
    pub next: Instant,
}

/// Main-thread part: what only the main thread touches.
pub(crate) struct MainState<'a> {
    pub shared: &'a SharedState,
    pub timers: RefCell<Vec<Timer>>,
    next_timer: Cell<u32>,
    pub fds: RefCell<Vec<(RawFd, FdFlags)>>,
    /// The plugin changed its latency (only allowed while activating or
    /// after `request_restart`).
    pub latency_changed: Cell<bool>,
    /// Internal state changed (worth saving).
    pub state_dirty: Cell<bool>,
}

impl<'a> MainState<'a> {
    pub fn new(shared: &'a SharedState) -> Self {
        Self {
            shared,
            timers: RefCell::new(Vec::new()),
            next_timer: Cell::new(1),
            fds: RefCell::new(Vec::new()),
            latency_changed: Cell::new(false),
            state_dirty: Cell::new(false),
        }
    }

    /// Timers that are due, moved on to their next tick.
    pub fn due_timers(&self, now: Instant) -> Vec<u32> {
        let mut due = Vec::new();
        for t in self.timers.borrow_mut().iter_mut() {
            if now >= t.next {
                due.push(t.id);
                t.next = now + t.period;
            }
        }
        due
    }
}

impl<'a> MainThreadHandler<'a> for MainState<'a> {}

impl HostTimerImpl for MainState<'_> {
    fn register_timer(&self, period_ms: u32) -> Result<TimerId, HostError> {
        let id = self.next_timer.get();
        self.next_timer.set(id + 1);
        let period = Duration::from_millis(period_ms.into()).max(MIN_TIMER);
        self.timers.borrow_mut().push(Timer {
            id,
            period,
            next: Instant::now() + period,
        });
        Ok(TimerId(id))
    }

    fn unregister_timer(&self, timer_id: TimerId) -> Result<(), HostError> {
        self.timers.borrow_mut().retain(|t| t.id != timer_id.0);
        Ok(())
    }
}

impl HostPosixFdImpl for MainState<'_> {
    fn register_fd(&self, fd: RawFd, flags: FdFlags) -> Result<(), HostError> {
        let mut fds = self.fds.borrow_mut();
        fds.retain(|(f, _)| *f != fd);
        fds.push((fd, flags));
        Ok(())
    }

    fn modify_fd(&self, fd: RawFd, flags: FdFlags) -> Result<(), HostError> {
        match self.fds.borrow_mut().iter_mut().find(|(f, _)| *f == fd) {
            Some(e) => {
                e.1 = flags;
                Ok(())
            }
            None => Err(HostError::Message("unknown fd")),
        }
    }

    fn unregister_fd(&self, fd: RawFd) -> Result<(), HostError> {
        self.fds.borrow_mut().retain(|(f, _)| *f != fd);
        Ok(())
    }
}

impl HostLatencyImpl for MainState<'_> {
    fn changed(&self) {
        self.latency_changed.set(true);
    }
}

impl HostStateImpl for MainState<'_> {
    fn mark_dirty(&self) {
        self.state_dirty.set(true);
    }
}

impl HostParamsImplMainThread for MainState<'_> {
    fn rescan(&self, flags: ParamRescanFlags) {
        // New parameters or ranges: the simplest correct answer is a
        // rebuild, which reads them again.
        if flags.intersects(ParamRescanFlags::ALL | ParamRescanFlags::INFO) {
            self.shared.restart.store(true, Ordering::Release);
        }
    }

    fn clear(&self, _param_id: ClapId, _flags: ParamClearFlags) {}
}

impl HostAudioPortsImpl for MainState<'_> {
    fn is_rescan_flag_supported(&self, _flag: AudioPortRescanFlags) -> bool {
        false
    }

    fn rescan(&self, _flags: AudioPortRescanFlags) {
        self.shared.restart.store(true, Ordering::Release);
    }
}
