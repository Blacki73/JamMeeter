//! Renders a WAV file through every voice, for listening without a host:
//!
//! ```sh
//! cargo run -p jam-voice --example render -- recording.wav out/
//! ```
//!
//! Reads 16-bit PCM or 32-bit float WAV (the first channel), writes
//! `out/<n>-<voice>.wav` as 16-bit mono at the input's rate.

use std::io::{Read, Write};

use jam_voice::voice::{VoiceChanger, VOICES};

fn read_wav(path: &str) -> (u32, Vec<f32>) {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .expect("open input")
        .read_to_end(&mut b)
        .unwrap();
    assert!(
        &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE",
        "not a WAV file"
    );
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32le = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (mut fmt, mut channels, mut rate, mut bits) = (0, 0, 0, 0);
    let mut pos = 12;
    while pos + 8 <= b.len() {
        let (id, len) = (&b[pos..pos + 4], u32le(pos + 4) as usize);
        let body = pos + 8;
        if id == b"fmt " {
            fmt = u16le(body);
            channels = u16le(body + 2) as usize;
            rate = u32le(body + 4);
            bits = u16le(body + 14);
            if fmt == 0xFFFE {
                fmt = u16le(body + 24); // WAVE_FORMAT_EXTENSIBLE: sub format
            }
        } else if id == b"data" {
            let data = &b[body..(body + len).min(b.len())];
            let step = channels * bits as usize / 8;
            let samples = data
                .chunks_exact(step)
                .map(|f| match (fmt, bits) {
                    (1, 16) => i16::from_le_bytes([f[0], f[1]]) as f32 / 32768.0,
                    (3, 32) => f32::from_le_bytes([f[0], f[1], f[2], f[3]]),
                    _ => panic!("only 16-bit PCM or 32-bit float WAV (format {fmt}, {bits} bit)"),
                })
                .collect();
            return (rate, samples);
        }
        pos = body + len + (len & 1);
    }
    panic!("no data chunk");
}

fn write_wav(path: &std::path::Path, rate: u32, x: &[f32]) {
    let mut f = std::fs::File::create(path).expect("create output");
    let len = (x.len() * 2) as u32;
    let mut h = Vec::new();
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(36 + len).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&rate.to_le_bytes());
    h.extend_from_slice(&(rate * 2).to_le_bytes());
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&len.to_le_bytes());
    for s in x {
        h.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    f.write_all(&h).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: render <input.wav> <output folder>");
        std::process::exit(2);
    }
    let (rate, input) = read_wav(&args[1]);
    let out = std::path::Path::new(&args[2]);
    std::fs::create_dir_all(out).unwrap();
    for (i, r) in VOICES.iter().enumerate() {
        let mut v = VoiceChanger::new(rate as f32);
        v.set_voice(i);
        let latency = v.latency() as usize;
        // Run the latency out at the end, then drop it at the start.
        let mut y: Vec<f32> = input
            .iter()
            .chain(std::iter::repeat_n(&0.0, latency))
            .map(|&s| v.process(s))
            .collect();
        y.drain(..latency);
        let name = format!("{}-{}.wav", i + 1, r.name.to_lowercase().replace(' ', "-"));
        write_wav(&out.join(&name), rate, &y);
        println!("{}", out.join(name).display());
    }
}
