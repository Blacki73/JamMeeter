//! Headless engine: the full mixer (`engine::spawn`) without the GUI, driven
//! from stdin. It loads and saves the last profile like the app does.
//!
//! Run `make graph` (or `cargo run -p lm-engine --example graph`), then:
//!   state                    strips and buses with their routes
//!   route <strip> <bus> 0|1  e.g. `route 1 a1 0`: strip 1 off speakers
//!   gain <strip> <dB>        strip fader
//!   mute <strip> 0|1
//!   layout <strip|bus> <fmt>  channel format: 1.0 2.0 2.1 4.0 4.1 5.1 5.1-side
//!                            7.1 7.2, or auto (e.g. `layout a1 5.1`, `layout 1 auto`)
//!   upmix <bus> <method>     off copy simple psd
//!   default 0|1              DEFAULT OUT: System strip as the default output
//!   move <stream> <strip>    move a playback stream (global id) to a virtual
//!                            strip and remember its application there
//!   meters 0|1               print peak levels once a second
//!   q                        quit (the engine removes every lm.* node)
//!
//! Verify: play into "JAM System", record a bus with
//! `pw-record --target lm.bus.b1 out.wav`, toggle routes live, `pw-dump`.

use std::io::BufRead;
use std::time::{Duration, Instant};

use lm_engine::engine::spawn;
use lm_protocol::{AppState, BusId, ChannelLayout, EngineCommand, EngineEvent, Target, UpmixMethod, UpmixParams};

fn bus_id(s: &str) -> Option<BusId> {
    BusId::parse(s)
}

fn print_state(s: &AppState) {
    println!("profile {:?}", s.profile_name);
    for st in &s.strips {
        let on: Vec<String> = st.routes.iter().filter(|(_, on)| **on).map(|(b, _)| format!("{b:?}")).collect();
        println!(
            "  strip {} {:<12} {}{} {:>6.1} dB{} -> {}",
            st.id,
            st.label,
            st.layout.label(),
            if st.layout_auto { " (auto)" } else { "" },
            st.gain_db,
            if st.mute { " MUTE" } else { "" },
            on.join(" ")
        );
    }
    for b in &s.buses {
        println!(
            "  bus {:?} {:<12} {}{} upmix {:?} -> {}",
            b.id,
            b.label,
            b.layout.label(),
            if b.layout_auto { " (auto)" } else { "" },
            b.upmix.method,
            b.target_hw_key.as_deref().unwrap_or(&b.node_base())
        );
    }
}

/// Parse one REPL line into an engine command; `Err` is the message to show.
fn parse(line: &str) -> Result<Option<EngineCommand>, String> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok()).ok_or("number expected");
    let strip = |i: usize| w.get(i).and_then(|v| v.parse::<u32>().ok()).ok_or("strip id expected");
    let flag = |i: usize| match w.get(i) {
        Some(&"1") => Ok(true),
        Some(&"0") => Ok(false),
        _ => Err("0 or 1 expected"),
    };
    Ok(match w.as_slice() {
        [] | ["state"] | ["meters", ..] => None,
        ["route", _, b, _] => {
            let bus = bus_id(b).ok_or("bus: a1 a2 b1 b2")?;
            Some(EngineCommand::SetRoute { strip: strip(1)?, bus, on: flag(3)? })
        }
        ["gain", _, _] => Some(EngineCommand::SetGain { target: Target::Strip { strip: strip(1)? }, db: num(2)? }),
        ["move", id, _] => {
            let id = id.parse::<u32>().map_err(|_| "stream id expected")?;
            Some(EngineCommand::MoveStreams { streams: vec![id], strip: strip(2)?, remember: true })
        }
        ["default", _] => Some(EngineCommand::SetDefaultOutput { on: flag(1)? }),
        ["mute", _, _] => Some(EngineCommand::SetMute { target: Target::Strip { strip: strip(1)? }, mute: flag(2)? }),
        ["layout", t, f] => {
            let layout = match *f {
                "auto" => None,
                f => Some(
                    ChannelLayout::ALL
                        .into_iter()
                        .find(|l| serde_json::to_value(l).ok().and_then(|v| v.as_str().map(|s| s == f)) == Some(true))
                        .ok_or("format: 1.0 2.0 2.1 4.0 4.1 5.1 5.1-side 7.1 7.2 auto")?,
                ),
            };
            match bus_id(t) {
                Some(bus) => Some(EngineCommand::SetBusLayout { bus, layout }),
                None => Some(EngineCommand::SetStripLayout { strip: strip(1)?, layout }),
            }
        }
        ["upmix", b, m] => {
            let bus = bus_id(b).ok_or("bus: a1 a2 b1 b2")?;
            let method: UpmixMethod = serde_json::from_value(serde_json::Value::String(m.to_string()))
                .map_err(|_| "method: off copy simple psd")?;
            Some(EngineCommand::SetBusUpmix { bus, params: UpmixParams { method, ..UpmixParams::default() } })
        }
        _ => return Err(format!("unknown command: {line}")),
    })
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let engine = spawn();
    let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut state: Option<AppState> = None;
    let mut meters = false;
    let mut last_print = Instant::now();
    println!("commands: state | route <strip> <bus> 0|1 | gain <strip> <dB> | mute <strip> 0|1 | default 0|1 | move <stream> <strip> | meters 0|1 | q");
    loop {
        while let Ok(ev) = engine.evt_rx.try_recv() {
            match ev {
                EngineEvent::State(s) => state = Some(s),
                EngineEvent::Meters(f) if meters && last_print.elapsed() >= Duration::from_secs(1) => {
                    last_print = Instant::now();
                    let strips: Vec<String> = f.strips.iter().map(|m| format!("{:6.1}", m[0])).collect();
                    let buses: Vec<String> = f.buses.iter().map(|m| format!("{:6.1}", m[0])).collect();
                    println!("peak dBFS  strips [{}]  buses [{}]", strips.join(" "), buses.join(" "));
                }
                _ => {}
            }
        }
        match line_rx.try_recv() {
            Ok(line) => {
                let line = line.trim();
                if line == "q" {
                    break;
                }
                if line == "state" {
                    match &state {
                        Some(s) => print_state(s),
                        None => println!("graph not built yet"),
                    }
                }
                if let Some(rest) = line.strip_prefix("meters") {
                    meters = rest.trim() == "1";
                }
                match parse(line) {
                    Ok(Some(cmd)) => {
                        // Gain sends no State back (the GUI is optimistic); mirror it.
                        if let (EngineCommand::SetGain { target: Target::Strip { strip }, db }, Some(s)) = (&cmd, &mut state) {
                            if let Some(st) = s.strips.iter_mut().find(|st| st.id == *strip) {
                                st.gain_db = *db;
                            }
                        }
                        if engine.cmd_tx.send(cmd).is_err() {
                            eprintln!("engine gone");
                            break;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("{e}"),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            Err(std::sync::mpsc::TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let _ = engine.cmd_tx.send(EngineCommand::Shutdown);
    // Let the engine save and unload before the process ends.
    std::thread::sleep(Duration::from_millis(500));
}
