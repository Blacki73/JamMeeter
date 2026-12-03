//! Phase 0 (c): LSP-Gate/Kompressor/Limiter über `livi` laden und blockweise verarbeiten.
//!
//! Prüft: Laden per URI, Steuerports per Symbol setzen, Atom-Ports bedienen,
//! messbare Wirkung (Gate offen/zu, Limiter-Decke) und Laufzeit je Block.
//! Aufruf: `cargo run -p lm-spike --bin lv2 --release`

use std::collections::HashMap;
use std::time::Instant;

use livi::event::LV2AtomSequence;
use livi::{EmptyPortConnections, FeaturesBuilder, PortIndex, PortType, World};

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;
const SECONDS: f64 = 1.0;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

struct Result {
    peak: f32,
    rms: f32,
    max_block_us: f64,
    avg_block_us: f64,
}

/// Verarbeitet `SECONDS` Sinus (1 kHz, Amplitude `amp`) und misst die zweite Hälfte
/// (nach Einschwingen von Attack/Release).
fn run(world: &World, uri: &str, amp: f32, controls: &[(&str, f32)]) -> Result {
    let features = world
        .try_build_features(FeaturesBuilder {
            min_block_length: 1,
            max_block_length: BLOCK,
        })
        .expect("features");
    let plugin = world
        .plugin_by_uri(uri)
        .unwrap_or_else(|| panic!("Plugin nicht gefunden: {uri}"));

    let symbols: HashMap<String, PortIndex> = plugin
        .ports_with_type(PortType::ControlInput)
        .map(|p| (p.symbol, p.index))
        .collect();

    let mut inst = unsafe { plugin.instantiate(features.clone(), RATE) }.expect("instantiate");
    for (sym, v) in controls {
        let idx = *symbols
            .get(*sym)
            .unwrap_or_else(|| panic!("{uri}: kein Steuerport {sym}"));
        inst.set_control_input(idx, *v);
    }

    let counts = plugin.port_counts().clone();
    let mut atom_in: Vec<LV2AtomSequence> = (0..counts.atom_sequence_inputs)
        .map(|_| LV2AtomSequence::new(&features, 4096))
        .collect();
    let mut atom_out: Vec<LV2AtomSequence> = (0..counts.atom_sequence_outputs)
        .map(|_| LV2AtomSequence::new(&features, 4096))
        .collect();

    let total = (RATE * SECONDS) as usize;
    let mut input = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
    let mut output = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
    let (mut peak, mut sumsq, mut n) = (0.0f32, 0.0f64, 0usize);
    let (mut max_us, mut sum_us, mut blocks) = (0.0f64, 0.0f64, 0usize);

    let mut pos = 0;
    while pos < total {
        for i in 0..BLOCK {
            let s = amp
                * (2.0 * std::f64::consts::PI * 1000.0 * (pos + i) as f64 / RATE).sin() as f32;
            input[0][i] = s;
            input[1][i] = s;
        }
        for a in atom_in.iter_mut() {
            a.clear();
        }
        for a in atom_out.iter_mut() {
            a.clear_as_chunk();
        }
        let ports = EmptyPortConnections::new()
            .with_audio_inputs(input.iter().map(|v| v.as_slice()))
            .with_audio_outputs(output.iter_mut().map(|v| v.as_mut_slice()))
            .with_atom_sequence_inputs(atom_in.iter())
            .with_atom_sequence_outputs(atom_out.iter_mut());

        let t = Instant::now();
        unsafe { inst.run(BLOCK, ports) }.expect("run");
        let us = t.elapsed().as_secs_f64() * 1e6;
        max_us = max_us.max(us);
        sum_us += us;
        blocks += 1;

        if pos >= total / 2 {
            for ch in &output {
                for &s in ch {
                    peak = peak.max(s.abs());
                    sumsq += (s as f64) * (s as f64);
                    n += 1;
                }
            }
        }
        pos += BLOCK;
    }

    Result {
        peak,
        rms: (sumsq / n as f64).sqrt() as f32,
        max_block_us: max_us,
        avg_block_us: sum_us / blocks as f64,
    }
}

fn report(name: &str, r: &Result) {
    let budget_us = BLOCK as f64 / RATE * 1e6;
    println!(
        "{name:<44} Peak {:>7.2} dBFS  RMS {:>7.2} dBFS  Block Ø {:>6.1} µs / max {:>6.1} µs (Budget {:.0} µs)",
        db(r.peak),
        db(r.rms),
        r.avg_block_us,
        r.max_block_us,
        budget_us
    );
}

fn main() {
    let t = Instant::now();
    let world = World::new();
    println!(
        "World geladen: {} Plugins in {:.0} ms",
        world.iter_plugins().len(),
        t.elapsed().as_secs_f64() * 1e3
    );

    const GATE: &str = "http://lsp-plug.in/plugins/lv2/gate_stereo";
    const COMP: &str = "http://lsp-plug.in/plugins/lv2/compressor_stereo";
    const LIM: &str = "http://lsp-plug.in/plugins/lv2/limiter_stereo";
    let lin = |d: f32| 10f32.powf(d / 20.0);

    // Referenz: 0,5-Sinus = −6,02 dBFS Peak / −9,03 dBFS RMS.
    report("Gate aus (enabled=0)", &run(&world, GATE, 0.5, &[("enabled", 0.0)]));
    report(
        "Gate an, Schwelle −40 dB (offen)",
        &run(&world, GATE, 0.5, &[("enabled", 1.0), ("gt", lin(-40.0))]),
    );
    report(
        "Gate an, Schwelle 0 dB (zu)",
        &run(&world, GATE, 0.5, &[("enabled", 1.0), ("gt", lin(0.0)), ("gr", lin(-60.0))]),
    );
    report(
        "Comp an, −30 dB, 4:1",
        &run(&world, COMP, 0.5, &[("enabled", 1.0), ("al", lin(-30.0)), ("cr", 4.0)]),
    );
    report(
        "Limiter an, Decke −12 dB",
        &run(&world, LIM, 0.5, &[("enabled", 1.0), ("th", lin(-12.0))]),
    );
    report(
        "Limiter an, Decke −12 dB, boost=0",
        &run(&world, LIM, 0.5, &[("enabled", 1.0), ("th", lin(-12.0)), ("boost", 0.0)]),
    );
    // Entscheidung 2026-12-02: alr und boost fest aus (so lädt die Engine den Limiter).
    report(
        "Limiter an, Decke −12 dB, alr=0 boost=0",
        &run(
            &world,
            LIM,
            0.5,
            &[("enabled", 1.0), ("th", lin(-12.0)), ("alr", 0.0), ("boost", 0.0)],
        ),
    );
    report(
        "Limiter an, Decke −1 dB, alr=0 boost=0",
        &run(
            &world,
            LIM,
            0.5,
            &[("enabled", 1.0), ("th", lin(-1.0)), ("alr", 0.0), ("boost", 0.0)],
        ),
    );
}
