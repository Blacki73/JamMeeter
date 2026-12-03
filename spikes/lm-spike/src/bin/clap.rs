//! Phase 0 (d): CLAP-Plugin über `clack-host` laden, aktivieren und verarbeiten.
//!
//! Lädt das Test-Plugin aus `lm-spike-clap` (oder den als Argument gegebenen Pfad),
//! verarbeitet 1 s Sinus in 256er-Blöcken auf einem eigenen „Audio“-Thread, setzt nach
//! 0,5 s Parameter 0 per `ParamValueEvent` und misst beide Hälften.
//! Aufruf: `cargo build -p lm-spike-clap --release && cargo run -p lm-spike --bin clap --release -- <pfad.so>`

use std::ffi::CStr;
use std::time::Instant;

use clack_host::events::event_types::ParamValueEvent;
use clack_host::prelude::*;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

struct SpikeShared;
impl SharedHandler<'_> for SpikeShared {
    fn request_restart(&self) {}
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

struct SpikeHost;
impl HostHandlers for SpikeHost {
    type Shared<'a> = SpikeShared;
    type MainThread<'a> = ();
    type AudioProcessor<'a> = ();
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).expect("Pfad zur CLAP-.so angeben");
    let host_info = HostInfo::new("LinuxMeeter Spike", "LinuxMeeter", "https://example.invalid", "0.0.0")?;

    let t = Instant::now();
    let entry = unsafe { PluginEntry::load(&path)? };
    let factory = entry.get_plugin_factory().ok_or("keine Plugin-Factory")?;
    let descriptors: Vec<_> = factory.plugin_descriptors().collect();
    for d in &descriptors {
        println!(
            "Gefunden: {:?} ({:?})",
            d.id().map(CStr::to_string_lossy),
            d.name().map(CStr::to_string_lossy)
        );
    }
    let id = descriptors[0].id().ok_or("Plugin ohne ID")?;

    let mut instance =
        PluginInstance::<SpikeHost>::new(|_| SpikeShared, |_| (), &entry, id, &host_info)?;
    let config = PluginAudioConfiguration {
        sample_rate: RATE,
        min_frames_count: 1,
        max_frames_count: BLOCK as u32,
    };
    let processor = instance.activate(|_, _| (), config)?;
    println!("Geladen + aktiviert in {:.1} ms", t.elapsed().as_secs_f64() * 1e3);

    // Verarbeitung auf eigenem Thread, wie später im pw_filter-RT-Callback.
    let processor = std::thread::scope(|s| {
        s.spawn(move || {
            let mut p = processor.start_processing().expect("start_processing");
            let mut input = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
            let mut output = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
            let mut in_ports = AudioPorts::with_capacity(2, 1);
            let mut out_ports = AudioPorts::with_capacity(2, 1);
            let mut out_events = EventBuffer::new();

            let total = RATE as usize;
            let half = total / 2;
            let gain_event = [ParamValueEvent::new(0, ClapId::new(0), Pckn::match_all(), 0.25)];
            let mut stats = [(0.0f32, 0.0f64, 0usize); 2];
            let (mut max_us, mut sum_us, mut blocks) = (0.0f64, 0.0f64, 0usize);

            let mut pos = 0;
            while pos < total {
                for i in 0..BLOCK {
                    let v = 0.5
                        * (2.0 * std::f64::consts::PI * 1000.0 * (pos + i) as f64 / RATE).sin()
                            as f32;
                    input[0][i] = v;
                    input[1][i] = v;
                }
                // Parameter-Event genau im ersten Block der zweiten Hälfte.
                let events: &[ParamValueEvent] = if (half..half + BLOCK).contains(&pos) { &gain_event } else { &[] };
                let in_events = InputEvents::from_buffer(&events);
                out_events.clear();
                let mut out_ev = OutputEvents::from_buffer(&mut out_events);

                let in_audio = in_ports.with_input_buffers([AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_input_only(
                        input.iter_mut().map(|b| InputChannel::variable(b.as_mut_slice())),
                    ),
                }]);
                let mut out_audio = out_ports.with_output_buffers([AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_output_only(
                        output.iter_mut().map(|b| b.as_mut_slice()),
                    ),
                }]);

                let t = Instant::now();
                p.process(&in_audio, &mut out_audio, &in_events, &mut out_ev, None, None)
                    .expect("process");
                let us = t.elapsed().as_secs_f64() * 1e6;
                max_us = max_us.max(us);
                sum_us += us;
                blocks += 1;

                let st = &mut stats[usize::from(pos >= half + BLOCK)];
                for ch in &output {
                    for &v in ch {
                        st.0 = st.0.max(v.abs());
                        st.1 += (v as f64) * (v as f64);
                        st.2 += 1;
                    }
                }
                pos += BLOCK;
            }

            for (name, (peak, sumsq, n)) in ["Gain 1.0 (Standard)", "Gain 0.25 per Event"].iter().zip(stats) {
                println!(
                    "{name:<24} Peak {:>7.2} dBFS  RMS {:>7.2} dBFS",
                    db(peak),
                    db((sumsq / n as f64).sqrt() as f32)
                );
            }
            println!(
                "Block Ø {:.2} µs / max {:.2} µs (Budget {:.0} µs)",
                sum_us / blocks as f64,
                max_us,
                BLOCK as f64 / RATE * 1e6
            );
            p.stop_processing()
        })
        .join()
        .expect("Audio-Thread")
    });

    instance.deactivate(processor);
    println!("Deaktiviert und entladen.");
    Ok(())
}
