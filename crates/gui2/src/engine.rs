//! Engine-Anbindung: Pipewire-Engine-Thread, Kommando-Kanal und
//! Event-Verteilung in die iced-Subscription.
//!
//! Die Engine läuft in ihrem eigenen Thread (Besitzer des PipeWire-Main-Loops).
//! Kommandos laufen über den Pipewire-Channel, Events über einen Broadcast-Kanal,
//! aus dem die App-Subscription bedient wird.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use lm_engine::engine as lm_engine;
use lm_protocol::{EngineCommand, EngineEvent};
use pipewire::channel::Sender;
use tokio::sync::broadcast;

static CMD_TX: OnceLock<Sender<EngineCommand>> = OnceLock::new();
static EVENTS: OnceLock<broadcast::Sender<EngineEvent>> = OnceLock::new();

/// Pegel-Frames der Engine (30 Hz), abgeholt im 33-ms-Tick der App statt als
/// eigene Nachricht: Jede Nachricht zeichnet das ganze Fenster neu, und Frames
/// und Tick laufen unabhängig voneinander – das waren zwei volle Bilder pro
/// Takt, und bei großem Fenster kam die Darstellung nicht mehr nach.
static METERS: Mutex<VecDeque<lm_protocol::MeterFrame>> = Mutex::new(VecDeque::new());

/// Höchstens so viele Frames warten (≈ 0,5 s); ältere fallen weg.
const METERS_MAX: usize = 16;

/// Startet die Engine, sichert den Kommando-Kanal und pumpt
/// Engine-Events in den Broadcast-Kanal.
pub fn start() {
    let handle = lm_engine::spawn();
    let (tx, _) = broadcast::channel::<EngineEvent>(64);

    let _ = CMD_TX.set(handle.cmd_tx);
    let _ = EVENTS.set(tx);

    std::thread::spawn(move || {
        while let Ok(event) = handle.evt_rx.recv() {
            if let EngineEvent::Meters(frame) = event {
                let mut q = METERS.lock().unwrap_or_else(|e| e.into_inner());
                if q.len() == METERS_MAX {
                    q.pop_front();
                }
                q.push_back(frame);
                continue;
            }
            if let Some(bus) = EVENTS.get() {
                let _ = bus.send(event);
            }
        }
    });
}

/// Alle seit dem letzten Aufruf eingetroffenen Pegel-Frames, älteste zuerst.
pub fn take_meter_frames() -> Vec<lm_protocol::MeterFrame> {
    METERS.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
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
