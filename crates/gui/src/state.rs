use std::sync::{Arc, Mutex, mpsc, OnceLock};
use lm_protocol::{EngineCommand, EngineEvent};

/// Global shared state for the GUI. Holds the command sender to the engine and a receiver for events.
pub struct GlobalState {
    pub cmd_tx: mpsc::Sender<EngineCommand>,
    pub event_rx: Arc<Mutex<mpsc::Receiver<EngineEvent>>>,
}

static GLOBAL_STATE: OnceLock<Arc<Mutex<Option<GlobalState>>>> = OnceLock::new();

/// Initialise the global state. Should be called exactly once at program start.
pub fn set_state(state: GlobalState) {
    let _ = GLOBAL_STATE.set(Arc::new(Mutex::new(Some(state))));
}

/// Retrieve a clone of the Arc containing the global state. The caller must lock it before use.
pub fn get_state() -> Arc<Mutex<Option<GlobalState>>> {
    GLOBAL_STATE.get_or_init(|| Arc::new(Mutex::new(None))).clone()
}