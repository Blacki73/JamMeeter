//! Against the test plugins of `lm-clap-testplug`, built by cargo as a
//! shared library next to this test binary.

use std::path::PathBuf;

use lm_clap_testplug as tp;
use lm_protocol::{ParamKind, PluginFormat};

use super::*;

/// The newest `lib<name>.so` cargo built for this profile (as a dependency
/// it lands in `build/<crate>/<hash>/out/` or `deps/`).
fn built_library(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    // `<profile>/deps/<test>` or (newer cargo) `<profile>/build/<crate>/<hash>/out/<test>`;
    // a fresh build has no `deps` folder at all.
    let profile = exe
        .ancestors()
        .find(|d| d.file_name().is_some_and(|n| n == "build" || n == "deps"))
        .and_then(|d| d.parent())
        .expect("cargo's profile directory");
    let file = format!("lib{name}.so");
    let krate = name.replace('_', "-");
    let mut found: Vec<PathBuf> = vec![profile.join(&file)];
    for dir in [profile.join("deps"), profile.join(format!("build/{krate}"))] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            found.push(e.path().join("out").join(&file));
            found.push(e.path());
        }
    }
    found
        .into_iter()
        .filter(|p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy().starts_with(&format!("lib{name}"))
                    && n.to_string_lossy().ends_with(".so")
            })
        })
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
        .unwrap_or_else(|| panic!("{file} built by cargo"))
}

fn test_library() -> PathBuf {
    built_library("lm_clap_testplug")
}

/// A folder holding the test library as `test.clap`, plus a cache folder.
fn plugin_dir(name: &str) -> (PathBuf, Cache) {
    let lib = test_library();
    let dir = std::env::temp_dir().join(format!("lm-clap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    std::fs::copy(&lib, dir.join("plugins/test.clap")).unwrap();
    let cache = Cache::new(dir.join("cache"));
    (dir, cache)
}

fn host(name: &str) -> (PathBuf, ClapHost, ScanResult) {
    let (dir, cache) = plugin_dir(name);
    let r = scan::scan(&[dir.join("plugins")], &cache);
    (dir.clone(), ClapHost::new(&r), r)
}

fn uri(id: &str) -> String {
    format!("clap:{id}")
}

fn run(p: &mut ClapPlugin, l: f32, r: f32, n: usize) -> (Vec<f32>, Vec<f32>) {
    let (il, ir) = (vec![l; n], vec![r; n]);
    let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
    p.run([&il, &ir], [&mut ol, &mut or], n);
    (ol, or)
}

#[test]
fn scan_lists_both_plugins_with_their_parameters() {
    let (dir, cache) = plugin_dir("scan");
    let r = scan::scan(&[dir.join("plugins")], &cache);
    assert_eq!(r.plugins.len(), 2, "{:?}", r.plugins);
    let stereo = r
        .plugins
        .iter()
        .find(|p| p.uri == uri(tp::STEREO_ID))
        .unwrap();
    assert_eq!(stereo.format, PluginFormat::Clap);
    assert!(stereo.compatible, "{:?}", stereo.reason);
    assert!(!stereo.mono);
    assert!(stereo.reports_latency);
    assert!(!stereo.ui);
    assert_eq!(stereo.author.as_deref(), Some("JAMMeeter Tests"));
    assert_eq!(stereo.class, "Utility Plugin");
    // Hidden and bypass are not shown.
    let symbols: Vec<&str> = stereo.params.iter().map(|p| p.symbol.as_str()).collect();
    assert_eq!(symbols, ["1", "2", "5"]);
    let polarity = &stereo.params[1];
    assert_eq!(polarity.kind, ParamKind::Enum);
    assert_eq!(
        polarity
            .choices
            .iter()
            .map(|c| c.label.as_str())
            .collect::<Vec<_>>(),
        ["Normal", "Inverted"]
    );
    assert_eq!(stereo.params[2].kind, ParamKind::Toggle);
    let mono = r
        .plugins
        .iter()
        .find(|p| p.uri == uri(tp::MONO_ID))
        .unwrap();
    assert!(mono.compatible && mono.mono);
    // The second scan comes from the cache: the same result.
    let again = scan::scan(&[dir.join("plugins")], &cache);
    assert_eq!(again.plugins, r.plugins);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stereo_plugin_runs_with_parameters_latency_and_state() {
    let (dir, mut h, _) = host("run");
    let (mut p, params, key) = h
        .instantiate(&uri(tp::STEREO_ID), "Test Gain", 48000.0, None)
        .unwrap();
    assert_eq!(params.latency_samples(), Some(tp::LATENCY as f32));
    let (l, r) = run(&mut p, 0.5, -0.25, 64);
    assert!((l[63] - 0.5).abs() < 1e-6 && (r[63] + 0.25).abs() < 1e-6);
    assert!(params.set("1", -6.0));
    assert!(params.set("2", 1.0));
    let (l, _) = run(&mut p, 0.5, 0.5, 64);
    assert!(
        (l[63] + 0.5 * 10f32.powf(-6.0 / 20.0)).abs() < 1e-4,
        "{}",
        l[63]
    );

    // The state carries the gain; restored into a new instance.
    params.set("2", 0.0);
    let state = h.save_state(key).unwrap();
    let (mut p2, params2, _) = h
        .instantiate(&uri(tp::STEREO_ID), "Test Gain", 48000.0, Some(&state))
        .unwrap();
    assert_eq!(
        params2.get("1"),
        Some(-6.0),
        "the values are the restored ones"
    );
    let (l, _) = run(&mut p2, 1.0, 1.0, 16);
    assert!((l[15] - 10f32.powf(-6.0 / 20.0)).abs() < 1e-4, "{}", l[15]);

    // Dropping the chain frees the instances on collect.
    drop(p);
    drop(p2);
    h.collect();
    assert!(h.save_state(key).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plugin_side_changes_come_back_as_writes() {
    let (dir, mut h, _) = host("writes");
    let (mut p, params, _) = h
        .instantiate(&uri(tp::STEREO_ID), "Test Gain", 48000.0, None)
        .unwrap();
    run(&mut p, 0.0, 0.0, 32);
    assert!(params.take_plugin_writes().is_empty());
    params.set("5", 1.0); // Nudge: the plugin sets Gain itself
    run(&mut p, 0.0, 0.0, 32);
    let writes = params.take_plugin_writes();
    assert!(
        writes.contains(&("1".to_string(), tp::NUDGE_DB as f32)),
        "{writes:?}"
    );
    assert_eq!(params.get("1"), Some(tp::NUDGE_DB as f32));
    // A value the plugin set is not sent back to it as a change.
    run(&mut p, 0.0, 0.0, 32);
    assert!(params.take_plugin_writes().is_empty());
    // While switched off, changes still reach it (flush).
    params.set("5", 1.0);
    p.idle();
    assert!(params.take_plugin_writes().iter().any(|(s, _)| s == "1"));
    p.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mono_plugin_runs_as_dual_mono() {
    let (dir, mut h, _) = host("mono");
    let (mut p, params, _) = h
        .instantiate(&uri(tp::MONO_ID), "Test Gain Mono", 44100.0, None)
        .unwrap();
    assert!(p.is_dual_mono());
    params.set("1", -20.0);
    let (l, r) = run(&mut p, 1.0, -0.5, 128);
    assert!((l[127] - 0.1).abs() < 1e-4, "{}", l[127]);
    assert!((r[127] + 0.05).abs() < 1e-4, "{}", r[127]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_plugins_and_bad_states_are_errors() {
    let (dir, mut h, _) = host("errors");
    assert!(matches!(
        h.instantiate("clap:org.example.none", "x", 48000.0, None),
        Err(HostError::NotFound(_))
    ));
    assert!(matches!(
        h.instantiate(&uri(tp::STEREO_ID), "x", 48000.0, Some("not base64!")),
        Err(HostError::State(_))
    ));
    assert!(h.has(&uri(tp::MONO_ID)));
    assert!(!h.wants_pump());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn latency_reported_while_activating_is_no_restart() {
    // The test plugin calls `latency.changed()` in activate, like DPF
    // plugins (ZaMaximX2) do: that must not rebuild the chain (it looped).
    let (dir, mut h, _) = host("restart");
    let (mut p, params, _) = h
        .instantiate(&uri(tp::STEREO_ID), "Test Gain", 48000.0, None)
        .unwrap();
    assert_eq!(params.latency_samples(), Some(tp::LATENCY as f32));
    run(&mut p, 0.0, 0.0, 32);
    assert!(h.take_restarts().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_plugin_that_keeps_asking_is_restarted_only_a_few_times() {
    let t0 = std::time::Instant::now();
    let mut log = Vec::new();
    for _ in 0..super::MAX_RESTARTS {
        assert!(super::allow_restart(&mut log, t0));
    }
    assert!(!super::allow_restart(
        &mut log,
        t0 + std::time::Duration::from_secs(1)
    ));
    // Later it may ask again.
    assert!(super::allow_restart(
        &mut log,
        t0 + super::RESTART_WINDOW + std::time::Duration::from_secs(1)
    ));
}

/// The shipped voice changer (`crates/jam-voice`), as JAMMeeter sees it.
#[test]
fn the_voice_changer_scans_as_a_mono_effect_with_a_voice_list() {
    let dir = std::env::temp_dir().join(format!("lm-clap-voice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    std::fs::copy(
        built_library("jam_voice"),
        dir.join("plugins/jam-voice.clap"),
    )
    .unwrap();
    let cache = Cache::new(dir.join("cache"));
    let r = scan::scan(&[dir.join("plugins")], &cache);
    let info = r
        .plugins
        .iter()
        .find(|p| p.uri == uri(jam_voice::plugin::PLUGIN_ID))
        .expect("voice changer scanned");
    assert!(
        info.compatible && info.mono && info.reports_latency,
        "{info:?}"
    );
    let voice = &info.params[0];
    assert_eq!(voice.kind, ParamKind::Enum);
    let labels: Vec<&str> = voice.choices.iter().map(|c| c.label.as_str()).collect();
    let names: Vec<&str> = jam_voice::voice::VOICES.iter().map(|v| v.name).collect();
    assert_eq!(labels, names);

    let mut h = ClapHost::new(&r);
    let (mut p, params, _) = h.instantiate(&info.uri, &info.name, 48000.0, None).unwrap();
    assert!(p.is_dual_mono());
    // 27.6 ms at 48 kHz, whatever voice is chosen.
    assert_eq!(params.latency_samples(), Some(1326.0));
    assert!(params.set("1", 3.0));
    let (l, r) = run(&mut p, 0.1, 0.1, 4096);
    assert!(l.iter().chain(&r).all(|s| s.is_finite()));
    assert_eq!(params.latency_samples(), Some(1326.0));
    drop(p);
    h.collect();
    let _ = std::fs::remove_dir_all(&dir);
}

/// One plugin in two folders (bundled and an own copy): listed once, from
/// the first folder.
#[test]
fn a_plugin_found_twice_is_listed_once_from_the_first_folder() {
    let (dir, cache) = plugin_dir("twice");
    std::fs::create_dir_all(dir.join("second")).unwrap();
    std::fs::copy(test_library(), dir.join("second/copy.clap")).unwrap();
    let r = scan::scan(&[dir.join("second"), dir.join("plugins")], &cache);
    assert_eq!(r.plugins.len(), 2, "{:?}", r.plugins);
    let file = r.files.get(&uri(tp::STEREO_ID)).unwrap();
    assert!(file.ends_with("second/copy.clap"), "{file:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
