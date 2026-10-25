use lm_engine::engine::{spawn as engine_spawn, EngineHandle};
use lm_protocol::{EngineCommand, EngineEvent};
// No direct pipewire imports needed in this module.
use std::sync::mpsc;

/// Starts the audio engine in a background thread and returns a sender to issue commands
/// and a receiver for events.
/// Starts the audio engine in a background thread and returns a sender to issue commands
/// from the GUI side (as an `std::sync::mpsc::Sender`) and a receiver for events.
pub fn start_engine() -> (
    mpsc::Sender<lm_protocol::EngineCommand>,
    mpsc::Receiver<lm_protocol::EngineEvent>,
) {
    // Spawn the engine thread – `engine_spawn` creates an EngineHandle
    let handle = engine_spawn();

    // Forward events from the engine to a local channel so that the GUI can read them.
    let (event_tx, event_rx) = mpsc::channel::<lm_protocol::EngineEvent>();
    // Split the handle into its components. The command sender is cloned because it does
    // not implement `Copy` and we need to move one copy into the forwarding thread.
    let evt_rx = handle.evt_rx;
    let cmd_sender = handle.cmd_tx.clone();

    std::thread::Builder::new()
        .name("lm-engine".into())
        .spawn(move || {
            for evt in evt_rx {
                // Ignore errors – the GUI may be closed.
                let _ = event_tx.send(evt);
            }
        })
        .expect("failed to spawn engine thread");
    // Create an additional mpsc channel for commands coming from the GUI. The
    // local sender is a standard `std::sync::mpsc` channel because we only need to forward
    // commands to the engine thread.
    // forwarded side.
    let (cmd_tx_local, cmd_rx_local) = mpsc::channel::<lm_protocol::EngineCommand>();

    // Forward GUI commands to the engine's pipewire sender in a separate thread.
    // Forward GUI commands to the engine's pipewire sender in a separate thread.
    std::thread::spawn(move || {
        for cmd in cmd_rx_local {
            let _ = cmd_sender.send(cmd);
        }
    });

    // Return the local command sender for the GUI and the event receiver.
    (cmd_tx_local, event_rx)
}