//! Measured against the installed LSP plugins (`lsp-plugins-lv2`, a runtime
//! dependency of the app anyway). A missing plugin skips its test with a note
//! instead of failing, so `make test` still runs on a machine without them.

use super::*;
use std::sync::OnceLock;
use std::time::Instant;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

fn host() -> &'static Host {
    // One world for all tests: loading is the slow part.
    static HOST: OnceLock<HostCell> = OnceLock::new();
    &HOST.get_or_init(|| HostCell(Host::lsp())).0
}

/// `Host` holds a lilv world that is not `Sync`; tests only use it to
/// instantiate (lilv is safe for that from one thread at a time).
struct HostCell(Host);
unsafe impl Sync for HostCell {}
unsafe impl Send for HostCell {}

fn lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

macro_rules! require {
    ($uri:expr) => {
        if !host().has($uri) {
            eprintln!("SKIP: {} not installed", $uri);
            return;
        }
    };
}

/// Feed `seconds` of a 1 kHz sine (amplitude `amp`) through `chain`; return the
/// peak of the second half (after attack/release/lookahead settled).
fn sine_through(chain: &mut Chain, amp: f32, seconds: f64) -> f32 {
    let total = (RATE * seconds) as usize;
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let mut peak = 0.0f32;
    let mut pos = 0;
    while pos < total {
        for i in 0..BLOCK {
            let s = amp * (2.0 * std::f64::consts::PI * 1000.0 * (pos + i) as f64 / RATE).sin() as f32;
            l[i] = s;
            r[i] = s;
        }
        chain.process([&mut l, &mut r], BLOCK);
        if pos >= total / 2 {
            peak = l.iter().chain(&r).fold(peak, |m, x| m.max(x.abs()));
        }
        pos += BLOCK;
    }
    peak
}

fn single(uri: &str) -> (Chain, Params) {
    let (p, params) = host().instantiate(uri, RATE).expect("instantiate");
    (Chain::new(vec![p]), params)
}

#[test]
fn empty_chain_is_a_bit_exact_passthrough() {
    let mut c = Chain::new(Vec::new());
    let mut l = vec![0.25f32; 64];
    let mut r = vec![-0.5f32; 64];
    c.process([&mut l, &mut r], 64);
    assert!(l.iter().all(|&x| x == 0.25) && r.iter().all(|&x| x == -0.5));
}

#[test]
fn lsp_bundle_loads_quickly() {
    require!(LSP_GATE);
    let t = Instant::now();
    let h = Host::lsp();
    let ms = t.elapsed().as_millis();
    assert!(h.has(LSP_COMP) && h.has(LSP_LIMITER));
    assert!(h.eq_uri().is_some(), "neither x8 nor x16 parametric EQ installed");
    eprintln!("Host::lsp() in {ms} ms");
}

#[test]
fn gate_closes_above_the_signal_and_opens_below() {
    require!(LSP_GATE);
    let (mut c, p) = single(LSP_GATE);
    assert!(p.set("enabled", 1.0) && p.set("gt", lin(-1.0)) && p.set("gr", lin(-60.0)));
    let closed = db(sine_through(&mut c, 0.5, 1.0));
    p.set("gt", lin(-60.0));
    let open = db(sine_through(&mut c, 0.5, 1.0));
    assert!((open - -6.02).abs() < 0.1, "open gate must pass unchanged: {open:.2}");
    assert!(closed < -60.0, "closed gate let {closed:.2} dBFS through");
}

#[test]
fn compressor_reduces_a_signal_above_threshold() {
    require!(LSP_COMP);
    let (mut c, p) = single(LSP_COMP);
    p.set("enabled", 1.0);
    p.set("al", lin(-30.0));
    p.set("cr", 4.0);
    let out = db(sine_through(&mut c, 0.5, 1.0));
    assert!(out < -15.0, "−6 dBFS into a −30 dB / 4:1 compressor came out at {out:.2}");
}

#[test]
fn limiter_holds_the_ceiling_with_alr_and_boost_off() {
    require!(LSP_LIMITER);
    let (mut c, p) = single(LSP_LIMITER);
    for (k, v) in [("enabled", 1.0), ("th", lin(-12.0)), ("alr", 0.0), ("boost", 0.0)] {
        assert!(p.set(k, v), "limiter has no control {k}");
    }
    let out = db(sine_through(&mut c, 0.5, 1.0));
    assert!((out - -12.0).abs() < 0.2, "ceiling −12 dB, got {out:.2}");
}

#[test]
fn eq_bell_band_raises_its_frequency() {
    let Some(eq) = host().eq_uri() else {
        eprintln!("SKIP: no LSP parametric EQ installed");
        return;
    };
    let (mut c, p) = single(eq);
    p.set("enabled", 1.0);
    p.set("ft_0", 1.0); // Bell
    p.set("f_0", 1000.0);
    p.set("g_0", lin(6.0));
    p.set("q_0", 1.0);
    let out = db(sine_through(&mut c, 0.25, 0.5));
    assert!((out - (-12.04 + 6.0)).abs() < 0.3, "+6 dB bell at 1 kHz: {out:.2} dBFS");
}

#[test]
fn unknown_symbols_are_reported_not_ignored() {
    require!(LSP_GATE);
    let (_c, p) = single(LSP_GATE);
    assert!(!p.set("no_such_port", 1.0));
    assert!(p.set("gt", 0.5));
    assert_eq!(p.get("gt"), Some(0.5));
}

#[test]
fn chain_runs_plugins_in_series() {
    require!(LSP_GATE);
    require!(LSP_LIMITER);
    let (g, gp) = host().instantiate(LSP_GATE, RATE).unwrap();
    let (l, lp) = host().instantiate(LSP_LIMITER, RATE).unwrap();
    gp.set("enabled", 0.0);
    for (k, v) in [("enabled", 1.0), ("th", lin(-20.0)), ("alr", 0.0), ("boost", 0.0)] {
        lp.set(k, v);
    }
    let mut c = Chain::new(vec![g, l]);
    assert_eq!(c.len(), 2);
    let out = db(sine_through(&mut c, 0.5, 1.0));
    assert!((out - -20.0).abs() < 0.2, "bypassed gate → −20 dB limiter: {out:.2}");
}

#[test]
fn plugins_that_fit_no_strip_are_rejected() {
    const SC: &str = "http://lsp-plug.in/plugins/lv2/sc_gate_stereo";
    require!(SC);
    match host().instantiate(SC, RATE) {
        Err(HostError::NotStereo { inputs: 4, outputs: 2, .. }) => {}
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("a side-chain plugin must not be accepted into a strip"),
    }
}

/// Peak (dBFS) per channel after `seconds` of a 1 kHz sine with amplitude
/// `amp[ch]` per channel, through one plugin.
fn sine_per_channel(p: &mut Plugin, amp: [f32; 2], seconds: f64) -> [f32; 2] {
    let total = (RATE * seconds) as usize;
    let (mut il, mut ir) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let (mut ol, mut or) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut peak = [0.0f32; 2];
    let mut pos = 0;
    while pos < total {
        for i in 0..BLOCK {
            let s = (2.0 * std::f64::consts::PI * 1000.0 * (pos + i) as f64 / RATE).sin() as f32;
            il[i] = amp[0] * s;
            ir[i] = amp[1] * s;
        }
        p.run([&il, &ir], [&mut ol, &mut or], BLOCK);
        if pos > total / 2 {
            peak[0] = ol.iter().fold(peak[0], |m, x| m.max(x.abs()));
            peak[1] = or.iter().fold(peak[1], |m, x| m.max(x.abs()));
        }
        pos += BLOCK;
    }
    [db(peak[0]), db(peak[1])]
}

/// A mono plugin runs as two instances, one per channel: the parameters
/// reach both, and the channels stay apart (no summing, no crosstalk).
#[test]
fn mono_plugins_run_as_dual_mono() {
    const MONO_EQ: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_mono";
    require!(MONO_EQ);
    let (mut p, params) = host().instantiate(MONO_EQ, RATE).expect("mono EQ instantiates");
    assert!(p.is_dual_mono());
    for (k, v) in [("enabled", 1.0), ("ft_0", 1.0), ("f_0", 1000.0), ("g_0", lin(6.0)), ("q_0", 1.0)] {
        assert!(params.set(k, v), "{k}");
    }
    let [l, r] = sine_per_channel(&mut p, [0.25, 0.25], 0.5);
    assert!((l - (-12.04 + 6.0)).abs() < 0.3 && (r - (-12.04 + 6.0)).abs() < 0.3, "+6 dB on both: {l:.2} / {r:.2}");
    let [l, r] = sine_per_channel(&mut p, [0.25, 0.0], 0.5);
    assert!((l - -6.04).abs() < 0.3, "left: {l:.2}");
    assert!(r < -100.0, "right stays silent: {r:.1} dBFS");
    let [l, r] = sine_per_channel(&mut p, [0.0, 0.125], 0.5);
    assert!(l < -100.0 && (r - (-18.06 + 6.0)).abs() < 0.3, "{l:.1} / {r:.2}");

    let stereo = host().eq_uri().expect("stereo EQ");
    assert!(!host().instantiate(stereo, RATE).unwrap().0.is_dual_mono());
    let info = plugin(MONO_EQ).expect("in catalog");
    assert!(info.compatible && info.mono, "{:?}", info.reason);
}

// ---- catalog (docs/PlanEigenePlugins.md, step 1) ----------------------------

fn catalog() -> &'static [lm_protocol::PluginInfo] {
    static CAT: OnceLock<Vec<lm_protocol::PluginInfo>> = OnceLock::new();
    CAT.get_or_init(|| host().catalog())
}

fn plugin(uri: &str) -> Option<&'static lm_protocol::PluginInfo> {
    catalog().iter().find(|p| p.uri == uri)
}

fn param<'a>(p: &'a lm_protocol::PluginInfo, symbol: &str) -> &'a lm_protocol::ParamInfo {
    p.params.iter().find(|x| x.symbol == symbol).unwrap_or_else(|| panic!("{} has no {symbol}", p.uri))
}

#[test]
fn catalog_lists_the_lsp_gate_with_sensible_ports() {
    require!(LSP_GATE);
    use lm_protocol::ParamKind;
    let gate = plugin(LSP_GATE).expect("gate in catalog");
    assert!(gate.compatible, "{:?}", gate.reason);
    assert!(gate.name.to_lowercase().contains("gate"), "{}", gate.name);
    assert!(gate.author.is_some());
    let gt = param(gate, "gt");
    assert_eq!(gt.kind, ParamKind::Log, "LSP marks thresholds logarithmic");
    assert!(gt.min > 0.0 && gt.max <= 1.0 && (gt.min..=gt.max).contains(&gt.default), "{gt:?}");
    assert_eq!(param(gate, "enabled").kind, ParamKind::Toggle);
    let scm = param(gate, "scm");
    assert_eq!(scm.kind, ParamKind::Enum);
    assert!(scm.choices.len() >= 2 && scm.choices.iter().all(|c| !c.label.is_empty()), "{scm:?}");
    // Two ways to give a unit: a units: URI (ms) or a blank node with its own
    // symbol (LSP's linear gains, "G").
    assert_eq!(param(gate, "at").unit.as_deref(), Some("ms"));
    assert_eq!(gt.unit.as_deref(), Some("G"));
}

#[test]
fn catalog_rejects_side_chain_variants() {
    let sc = "http://lsp-plug.in/plugins/lv2/sc_gate_stereo";
    require!(sc);
    let p = plugin(sc).expect("sc gate in catalog");
    assert!(!p.compatible);
    assert!(p.reason.as_deref().unwrap_or("").contains("Sidechain"), "{:?}", p.reason);
}

#[test]
fn catalog_marks_latency_and_is_sorted() {
    require!(LSP_LIMITER);
    assert!(plugin(LSP_LIMITER).unwrap().reports_latency, "the limiter's lookahead is reported");
    let names: Vec<String> = catalog().iter().map(|p| p.name.to_lowercase()).collect();
    assert!(names.windows(2).all(|w| w[0] <= w[1]), "sorted by name");
    let compatible = catalog().iter().filter(|p| p.compatible).count();
    eprintln!("catalog: {} plugins, {compatible} usable as strip inserts", catalog().len());
    assert!(compatible > 10);
}


// ---- plugin windows (ui.rs) -----------------------------------------------------

/// Finding the X11 UI needs no display: the window itself is opened only by
/// `ui::open` (checked by hand under Xvfb, see the protocol).
#[test]
fn lsp_compressor_has_an_x11_ui_with_numbered_controls() {
    require!(LSP_COMP);
    assert!(plugin(LSP_COMP).unwrap().ui, "catalog marks the UI");
    let ui = host().ui_info(LSP_COMP).expect("X11 UI");
    assert!(ui.binary.is_file(), "{:?}", ui.binary);
    assert!(ui.bundle.to_string_lossy().ends_with('/'), "LV2 bundle path with trailing slash");
    assert!(ui.ui_uri.starts_with("http://lsp-plug.in/ui/"), "{}", ui.ui_uri);
    let symbols: Vec<&str> = ui.controls.iter().map(|(_, s)| s.as_str()).collect();
    for s in ["g_in", "g_out", "al"] {
        assert!(symbols.contains(&s), "{s} missing: {symbols:?}");
    }
    let mut idx: Vec<u32> = ui.controls.iter().map(|(i, _)| *i).collect();
    idx.dedup();
    assert_eq!(idx.len(), ui.controls.len(), "port indices unique");
}

// ---- plugin ↔ window exchange (UiLink) ------------------------------------------

#[test]
fn window_messages_reach_the_atom_input_in_order() {
    let mut seq = LV2AtomSequence::new(&host().features, 64);
    let atom = |ty: u32, body: &[u8]| {
        let mut v = (body.len() as u32).to_ne_bytes().to_vec();
        v.extend_from_slice(&ty.to_ne_bytes());
        v.extend_from_slice(body);
        v
    };
    assert!(push_atom(&mut seq, &atom(7, &[1, 2, 3])));
    assert!(push_atom(&mut seq, &atom(9, &[4; 8])));
    assert!(!push_atom(&mut seq, &atom(9, &[0; 64])), "does not fit: refused, sequence intact");
    let got: Vec<(u32, Vec<u8>)> = seq.iter().map(|e| (e.event.body.type_, e.data.to_vec())).collect();
    assert_eq!(got, vec![(7, vec![1, 2, 3]), (9, vec![4; 8])]);
    assert!(seq.iter().all(|e| e.event.time_in_frames == 0));
}

/// While a window is attached, a running plugin publishes its control outputs
/// (LSP: meters); without one the RT side leaves the link alone.
#[test]
fn attached_link_carries_meters_and_lsp_announcement_starts_the_stream() {
    require!(LSP_COMP);
    let (mut p, params) = host().instantiate(LSP_COMP, RATE).unwrap();
    let link = params.ui_link();
    let block = |p: &mut Plugin| {
        let x: Vec<f32> = (0..BLOCK).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
        let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
        p.run([&x, &x], [&mut l, &mut r], BLOCK);
    };
    for _ in 0..20 {
        block(&mut p);
    }
    assert!(link.outputs.iter().all(|o| o.load(Ordering::Relaxed) == 0), "detached: nothing published");
    let mut buf = vec![0u8; crate::UI_RING];
    assert!(link.to_ui.read(&mut buf).is_none());

    link.attach(true);
    for _ in 0..20 {
        block(&mut p);
    }
    assert!(
        link.outputs.iter().any(|o| f32::from_bits(o.load(Ordering::Relaxed)) > 0.01),
        "meters move with signal"
    );
    // What LSP's window sends when it opens (recorded from the real UI): an
    // atom Object with id `<plugin>/ui_connect`, otype lsp:UINotification.
    // After it the plugin streams to the window.
    let f = &host().features;
    let urid = |s: &std::ffi::CStr| f.urid(s);
    let connect = std::ffi::CString::new(format!("{LSP_COMP}/ui_connect")).unwrap();
    let mut msg = 8u32.to_ne_bytes().to_vec(); // body: object header (id, otype)
    msg.extend_from_slice(&urid(c"http://lv2plug.in/ns/ext/atom#Object").to_ne_bytes());
    msg.extend_from_slice(&urid(&connect).to_ne_bytes());
    msg.extend_from_slice(&urid(c"http://lsp-plug.in/types/lv2/types#UINotification").to_ne_bytes());
    let port = p.atom_in_ports[0];
    assert!(link.from_ui.write(port, &[&msg]));
    for _ in 0..40 {
        block(&mut p);
    }
    let mut n = 0;
    while link.to_ui.read(&mut buf).is_some() {
        n += 1;
    }
    assert!(n > 0, "the plugin answers the announcement with messages for the window");
    link.attach(false);
}

/// A plugin with lookahead reports its latency through its latency port;
/// the value follows its parameters. One without lookahead reports 0 or none.
#[test]
fn reported_latency_follows_the_lookahead() {
    require!(LSP_LIMITER);
    require!(LSP_GATE);
    let (mut p, params) = host().instantiate(LSP_LIMITER, RATE).unwrap();
    assert_eq!(params.latency_samples(), None, "nothing before the first run");
    let silence = [0.0f32; BLOCK];
    let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
    let mut run = |p: &mut Plugin| {
        for _ in 0..4 {
            p.run([&silence, &silence], [&mut l, &mut r], BLOCK);
        }
    };
    run(&mut p);
    let at_5ms = params.latency_samples().expect("the limiter reports latency");
    assert!((240.0..240.0 + 64.0).contains(&at_5ms), "5 ms lookahead at 48 kHz: {at_5ms} samples");
    params.set("lk", 10.0);
    run(&mut p);
    let at_10ms = params.latency_samples().unwrap();
    assert!((at_10ms - at_5ms - 240.0).abs() < 2.0, "+5 ms lookahead = +240 samples: {at_5ms} → {at_10ms}");

    let (mut g, gp) = host().instantiate(LSP_GATE, RATE).unwrap();
    run(&mut g);
    assert_eq!(gp.latency_samples().unwrap_or(0.0), 0.0, "a gate has no lookahead");
}
