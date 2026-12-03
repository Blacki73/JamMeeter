//! Engine-Anbindung: Pipewire-Engine-Thread, Kommando-Kanal und
//! Event-Verteilung in die iced-Subscription.
//!
//! Die Engine läuft in ihrem eigenen Thread (Besitzer des PipeWire-Main-Loops).
//! Kommandos laufen über den Pipewire-Channel, Events über einen Broadcast-Kanal,
//! aus dem die App-Subscription bedient wird.

use std::sync::OnceLock;
use std::time::Duration;

use lm_engine::engine as lm_engine;
use lm_protocol::{EngineCommand, EngineEvent};
use pipewire::channel::Sender;
use tokio::sync::broadcast;

static CMD_TX: OnceLock<Sender<EngineCommand>> = OnceLock::new();
static EVENTS: OnceLock<broadcast::Sender<EngineEvent>> = OnceLock::new();

/// Startet die Engine, sichert den Kommando-Kanal und pumpt
/// Engine-Events in den Broadcast-Kanal.
pub fn start() {
    let handle = lm_engine::spawn();
    let (tx, _) = broadcast::channel::<EngineEvent>(64);

    let _ = CMD_TX.set(handle.cmd_tx);
    let _ = EVENTS.set(tx);

    std::thread::spawn(move || {
        while let Ok(event) = handle.evt_rx.recv() {
            if let Some(bus) = EVENTS.get() {
                let _ = bus.send(event);
            }
        }
    });
}

/// Sendet ein Kommando an die Engine.
pub fn send(cmd: EngineCommand) {
    if let Some(tx) = CMD_TX.get() {
        let _ = tx.send(cmd);
    }
}

/// Ein neuer Empfänger für Engine-Events (pro Subscription).
pub fn events() -> broadcast::Receiver<EngineEvent> {
    EVENTS
        .get()
        .expect("engine not started")
        .subscribe()
}

/// Sauberer Engine-Shutdown vor dem Prozessende: `Shutdown` senden und
/// kurz schlafen, damit die `lm.*`-Node-Entfernung abgeschlossen wird.
pub fn shutdown() {
    send(EngineCommand::Shutdown);
    std::thread::sleep(Duration::from_millis(200));
}
