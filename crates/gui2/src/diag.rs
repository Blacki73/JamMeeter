//! Diagnosemodus (`LM_DIAG=1`): schreibt eine Logdatei in den aktuellen Ordner.
//!
//! Inhalt (für BUG-016/BUG-018 – Standardgerät, Aussetzer, A/V-Versatz):
//! - alle Logs der Engine ab `debug` (Metadaten `default.*`, neue Streams,
//!   Links, Taktgeber/Quantum, ausgelassene/langsame Zyklen von `lm.engine`),
//!   unabhängig von `RUST_LOG` (das gilt weiter nur für stderr);
//! - Schnappschüsse des Systems nach 5 s, 20 s und danach jede Minute:
//!   Standardgeräte, Latenzen (pactl, Port-Latenzen aus pw-dump), Streams,
//!   Links von/zu `lm.*`, `pw-top`, `wpctl status`, WirePlumber-Journal.
//!
//! Alles läuft außerhalb der Engine in einem eigenen Thread und ruft nur
//! lesende Kommandos auf.

use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Geteilte Logdatei (tracing-Layer und Schnappschuss-Thread schreiben hinein).
#[derive(Clone)]
pub struct DiagFile(Arc<Mutex<File>>);

pub struct DiagGuard<'a>(std::sync::MutexGuard<'a, File>);

impl Write for DiagGuard<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for DiagFile {
    type Writer = DiagGuard<'a>;
    fn make_writer(&'a self) -> Self::Writer {
        DiagGuard(self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl DiagFile {
    fn write_block(&self, text: &str) {
        let mut f = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let _ = f.write_all(text.as_bytes());
        let _ = f.flush();
    }
}

/// Filter für die Datei (fest, unabhängig von RUST_LOG).
pub const FILE_FILTER: &str = "info,lm_engine=debug,lm_diag=debug,lm_host=debug,gui2=debug,\
livi=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn,iced_wgpu=warn,cosmic_text=warn,sctk=warn";

/// Ist der Diagnosemodus angefordert?
pub fn requested() -> bool {
    std::env::var("LM_DIAG").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Legt `linuxmeeter-diag-<UTC-Zeit>.log` im aktuellen Ordner an.
pub fn create_file() -> io::Result<(DiagFile, PathBuf)> {
    let name = format!("linuxmeeter-diag-{}.log", utc_stamp(SystemTime::now(), true));
    let path = std::env::current_dir()?.join(name);
    let file = File::create(&path)?;
    Ok((DiagFile(Arc::new(Mutex::new(file))), path))
}

/// Startet den Schnappschuss-Thread und schreibt den Kopf mit Versionen.
pub fn start(file: DiagFile) {
    let mut head = String::new();
    head.push_str(&format!(
        "===== LinuxMeeter Diagnose, Start {} (gui2 {}) =====\n",
        utc_stamp(SystemTime::now(), false),
        env!("CARGO_PKG_VERSION")
    ));
    head.push_str(&format!("LM_ENGINE={:?}\n", std::env::var("LM_ENGINE").ok()));
    for (label, cmd, args) in [
        ("pipewire", "pipewire", &["--version"][..]),
        ("wireplumber", "wireplumber", &["--version"][..]),
        ("lsp (pacman)", "pacman", &["-Q", "lsp-plugins-lv2"][..]),
        ("lsp (dpkg)", "dpkg-query", &["-W", "lsp-plugins-lv2"][..]),
        ("lsp (rpm)", "rpm", &["-q", "lsp-plugins-lv2"][..]),
        ("kernel", "uname", &["-r"][..]),
    ] {
        if let Some(out) = run(cmd, args) {
            let out = out.trim();
            if !out.is_empty() {
                head.push_str(&format!("{label}: {}\n", out.replace('\n', " | ")));
            }
        }
    }
    head.push('\n');
    file.write_block(&head);

    let started = Instant::now();
    let _ = std::thread::Builder::new().name("lm-diag".into()).spawn(move || {
        let mut n = 0u32;
        for wait in [5u64, 15].into_iter().chain(std::iter::repeat(60)) {
            std::thread::sleep(Duration::from_secs(wait));
            n += 1;
            file.write_block(&snapshot(n, started.elapsed(), wait));
        }
    });
}

fn snapshot(n: u32, since_start: Duration, interval: u64) -> String {
    let mut s = format!(
        "\n===== Schnappschuss {n}, {} (t+{}s) =====\n",
        utc_stamp(SystemTime::now(), false),
        since_start.as_secs()
    );
    let mut section = |title: &str, body: Option<String>| {
        s.push_str(&format!("--- {title}\n"));
        match body {
            Some(b) => s.push_str(b.trim_end()),
            None => s.push_str("(nicht verfügbar)"),
        }
        s.push('\n');
    };

    section(
        "Standardgeräte (pw-metadata 0)",
        run("pw-metadata", &["0"]).map(|o| keep_lines(&o, |l| l.contains("default."))),
    );
    section("pactl get-default-sink", run("pactl", &["get-default-sink"]));
    section(
        "Sinks: Latenz/Zustand (pactl list sinks)",
        run("pactl", &["list", "sinks"]).map(|o| {
            keep_lines(&o, |l| {
                let t = l.trim_start();
                t.starts_with("Name:") || t.starts_with("State:") || t.starts_with("Latency:") || t.starts_with("Description:")
            })
        }),
    );
    section("Streams (pactl list short sink-inputs)", run("pactl", &["list", "short", "sink-inputs"]));
    section("pw-dump (Auszug)", run("pw-dump", &[]).map(|o| pw_dump_summary(&o)));
    section("pw-top -b -n 2 (letzte Messung)", run("pw-top", &["-b", "-n", "2"]).map(|o| last_pw_top(&o)));
    section(
        "wpctl status (Audio)",
        run("wpctl", &["status"]).map(|o| {
            let start = o.find("Audio").unwrap_or(0);
            let end = o[start..].find("Video").map_or(o.len(), |e| start + e);
            o[start..end].to_string()
        }),
    );
    let since = format!("-{}s", interval + 5);
    section(
        "WirePlumber-Journal",
        run("journalctl", &["--user", "-u", "wireplumber", "--since", &since, "--no-pager", "-n", "60", "-o", "short-precise"]),
    );
    s
}

/// Führt ein lesendes Kommando aus (max. 10 s). `None`, wenn es fehlt/scheitert.
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(cmd)
        .args(args)
        // Englische Ausgabe, damit die Filter (z. B. „Latency:“) greifen.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // Ausgabe parallel lesen: pw-dump schreibt mehr, als die Pipe puffert,
    // und bliebe sonst beim Schreiben hängen.
    let reader = |mut r: Box<dyn io::Read + Send>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
            buf
        })
    };
    let out_t = reader(Box::new(child.stdout.take()?));
    let err_t = reader(Box::new(child.stderr.take()?));
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Some(format!("({cmd}: Zeitüberschreitung)"));
            }
        }
    };
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    let mut text = String::from_utf8_lossy(&stdout).into_owned();
    if !status.success() {
        let err = String::from_utf8_lossy(&stderr);
        if text.trim().is_empty() && err.trim().is_empty() {
            return None;
        }
        text.push_str(&format!("({cmd}: {status}, {})", err.trim()));
    }
    Some(text)
}

fn keep_lines(text: &str, keep: impl Fn(&str) -> bool) -> String {
    text.lines().filter(|l| keep(l)).collect::<Vec<_>>().join("\n")
}

/// Nur die letzte Messung von `pw-top -b` (die erste ist meist leer). Jede
/// Messung beginnt mit der Kopfzeile `S   ID  QUANT …`.
fn last_pw_top(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .rposition(|l| l.starts_with('S') && l.contains("QUANT"))
        .unwrap_or(0);
    lines[start..].join("\n")
}

/// Relevanter Ausschnitt aus `pw-dump`: Audio-Geräte, Streams und `lm.*`-Knoten
/// mit Taktgeber-Eigenschaften, deren Port-Latenzen und alle Links von/zu `lm.*`.
pub fn pw_dump_summary(json: &str) -> String {
    use serde_json::Value;
    let Ok(Value::Array(objs)) = serde_json::from_str::<Value>(json) else {
        return "(pw-dump nicht lesbar)".into();
    };
    let ty = |o: &Value| o["type"].as_str().unwrap_or("").rsplit(':').next().unwrap_or("").to_string();
    let props = |o: &Value| o["info"]["props"].clone();
    let mut names = std::collections::HashMap::new();
    let mut port_names = std::collections::HashMap::new();
    for o in &objs {
        let id = o["id"].as_u64().unwrap_or(0);
        match ty(o).as_str() {
            "Node" => {
                names.insert(id, props(o)["node.name"].as_str().unwrap_or("?").to_string());
            }
            "Port" => {
                port_names.insert(id, props(o)["port.name"].as_str().unwrap_or("?").to_string());
            }
            _ => {}
        }
    }
    let interesting = |p: &Value| {
        let name = p["node.name"].as_str().unwrap_or("");
        let class = p["media.class"].as_str().unwrap_or("");
        name.starts_with("lm.") || class.starts_with("Audio/") || class.starts_with("Stream/")
    };

    let mut out = String::from("Knoten:\n");
    let mut wanted = std::collections::HashSet::new();
    for o in objs.iter().filter(|o| ty(o) == "Node") {
        let p = props(o);
        if !interesting(&p) {
            continue;
        }
        let id = o["id"].as_u64().unwrap_or(0);
        wanted.insert(id);
        let f = |k: &str| match &p[k] {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            v => Some(v.to_string()),
        };
        out.push_str(&format!(
            "  {id} {} [{}] state={} driver={:?} prio.driver={:?} latency={:?} target={:?} app={:?}\n",
            f("node.name").unwrap_or_default(),
            f("media.class").unwrap_or_default(),
            o["info"]["state"].as_str().unwrap_or("?"),
            f("node.driver"),
            f("priority.driver"),
            f("node.latency"),
            f("target.object"),
            f("application.name"),
        ));
    }

    out.push_str("Port-Latenzen (nur lm.* und Audio-Geräte):\n");
    for o in objs.iter().filter(|o| ty(o) == "Port") {
        let p = props(o);
        let node = p["node.id"].as_u64().unwrap_or(0);
        let node_name = names.get(&node).cloned().unwrap_or_default();
        if !wanted.contains(&node) {
            continue;
        }
        let lat = o["info"]["params"]["Latency"].as_array().cloned().unwrap_or_default();
        let lat: Vec<String> = lat
            .iter()
            .map(|l| {
                format!(
                    "{}:q{}-{} ns{}-{}",
                    l["direction"].as_str().unwrap_or("?"),
                    l["minQuantum"],
                    l["maxQuantum"],
                    l["minNs"],
                    l["maxNs"]
                )
            })
            .collect();
        if lat.is_empty() && !node_name.starts_with("lm.") {
            continue;
        }
        out.push_str(&format!(
            "  {node_name}:{} [{}] {}\n",
            p["port.name"].as_str().unwrap_or("?"),
            o["info"]["direction"].as_str().unwrap_or("?"),
            if lat.is_empty() { "(keine)".to_string() } else { lat.join(", ") }
        ));
    }

    out.push_str("Links mit lm.*:\n");
    for o in objs.iter().filter(|o| ty(o) == "Link") {
        let i = &o["info"];
        let on = i["output-node-id"].as_u64().unwrap_or(0);
        let inn = i["input-node-id"].as_u64().unwrap_or(0);
        let (a, b) = (names.get(&on).cloned().unwrap_or_default(), names.get(&inn).cloned().unwrap_or_default());
        if !a.starts_with("lm.") && !b.starts_with("lm.") {
            continue;
        }
        let op = port_names.get(&i["output-port-id"].as_u64().unwrap_or(0)).cloned().unwrap_or_default();
        let ip = port_names.get(&i["input-port-id"].as_u64().unwrap_or(0)).cloned().unwrap_or_default();
        out.push_str(&format!("  {a}:{op} -> {b}:{ip} [{}]\n", i["state"].as_str().unwrap_or("?")));
    }
    out
}

/// UTC-Zeitstempel ohne zusätzliche Abhängigkeit. `for_file`: `20261202-181540`.
fn utc_stamp(t: SystemTime, for_file: bool) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    if for_file {
        format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}")
    } else {
        format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamp_formats_known_dates() {
        let t = UNIX_EPOCH + Duration::from_secs(1_796_235_340); // 2026-12-02 18:15:40 UTC
        assert_eq!(utc_stamp(t, true), "20261202-181540");
        assert_eq!(utc_stamp(UNIX_EPOCH, false), "1970-01-01 00:00:00 UTC");
    }

    #[test]
    fn last_pw_top_keeps_the_whole_last_measurement() {
        let t = "S   ID  QUANT NAME\nR   1  1024 a\nS   ID  QUANT NAME\nR   2  1024 drv\nS 487  0 Firefox\n";
        assert_eq!(last_pw_top(t), "S   ID  QUANT NAME\nR   2  1024 drv\nS 487  0 Firefox");
    }

    #[test]
    fn pw_dump_summary_picks_lm_nodes_latency_and_links() {
        let json = r#"[
          {"id":10,"type":"PipeWire:Interface:Node","info":{"state":"running","props":{"node.name":"lm.engine"}}},
          {"id":11,"type":"PipeWire:Interface:Node","info":{"state":"running","props":{"node.name":"alsa_output.x","media.class":"Audio/Sink","priority.driver":1009}}},
          {"id":12,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"other","media.class":"Video/Source"}}},
          {"id":20,"type":"PipeWire:Interface:Port","info":{"direction":"output","props":{"node.id":10,"port.name":"bus.a1.FL"},"params":{}}},
          {"id":21,"type":"PipeWire:Interface:Port","info":{"direction":"input","props":{"node.id":11,"port.name":"playback_FL"},
             "params":{"Latency":[{"direction":"Input","minQuantum":1.0,"maxQuantum":1.0,"minNs":5000000,"maxNs":5000000}]}}},
          {"id":30,"type":"PipeWire:Interface:Link","info":{"output-node-id":10,"output-port-id":20,"input-node-id":11,"input-port-id":21,"state":"active"}}
        ]"#;
        let s = pw_dump_summary(json);
        assert!(s.contains("10 lm.engine"), "{s}");
        assert!(s.contains("prio.driver=Some(\"1009\")"), "{s}");
        assert!(!s.contains("other"), "{s}");
        assert!(s.contains("lm.engine:bus.a1.FL [output] (keine)"), "{s}");
        assert!(s.contains("alsa_output.x:playback_FL [input] Input:q1.0-1.0 ns5000000-5000000"), "{s}");
        assert!(s.contains("lm.engine:bus.a1.FL -> alsa_output.x:playback_FL [active]"), "{s}");
    }
}
