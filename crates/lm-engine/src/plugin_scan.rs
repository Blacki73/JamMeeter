//! Plugin scans in a helper process.
//!
//! A scan reads every installed plugin: LV2 every plugin description (tens
//! of MB in lilv), CLAP even loads every plugin library and creates every
//! plugin once. Done in the mixer's own process, that memory mostly stays
//! (libraries that cannot be unloaded, the allocator's arenas). So gui2
//! starts itself again with [`SCAN_ARG`]: that process scans, writes the
//! result as JSON into a file and exits; its memory is gone with it, and a
//! plugin crashing during the scan takes only the helper down.
//!
//! Without a registered helper ([`use_scan_process`]: tests, the headless
//! examples) the scan runs in this process as before.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use lm_protocol::PluginInfo;

/// First argument of the helper process: `<exe> --scan-plugins <lv2|clap> <out file>`.
pub const SCAN_ARG: &str = "--scan-plugins";

/// Environment variable carrying the language to the helper (its messages,
/// e.g. why a plugin does not fit, are translated when produced).
const LANG_ENV: &str = "LM_SCAN_LANG";

/// How often a crashed CLAP helper is restarted: each crash puts the file it
/// was loading onto the blocked list, the next run skips it.
const CLAP_ATTEMPTS: usize = 8;

static SCANNER: OnceLock<PathBuf> = OnceLock::new();

/// Scan in a helper process: `exe` (normally `std::env::current_exe()`)
/// must call [`child_main`] when started with [`SCAN_ARG`].
pub fn use_scan_process(exe: PathBuf) {
    let _ = SCANNER.set(exe);
}

/// Entry of the helper process; `args` are the ones after [`SCAN_ARG`].
/// Returns the exit code.
pub fn child_main(args: &[String]) -> i32 {
    let [format, out] = args else {
        eprintln!("usage: {SCAN_ARG} <lv2|clap> <out file>");
        return 2;
    };
    if let Some(lang) = std::env::var(LANG_ENV).ok().as_deref().and_then(lm_i18n::Lang::from_code) {
        lm_i18n::set(lang);
    }
    let json = match format.as_str() {
        "lv2" => serde_json::to_vec(&lm_host::Host::full_scan().catalog()),
        "clap" => {
            let cache = clap_cache();
            serde_json::to_vec(&lm_host::clap::scan::scan(&lm_host::clap::scan::default_dirs(), &cache))
        }
        other => {
            eprintln!("{SCAN_ARG}: unknown format {other:?}");
            return 2;
        }
    };
    let written = json.map_err(|e| e.to_string()).and_then(|bytes| {
        let tmp = PathBuf::from(format!("{out}.part"));
        std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, out)).map_err(|e| e.to_string())
    });
    match written {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{SCAN_ARG}: {out}: {e}");
            1
        }
    }
}

/// The CLAP scan cache (also used by the helper).
pub fn clap_cache() -> lm_host::clap::Cache {
    lm_host::clap::Cache::new(crate::persist::config_dir().join("plugin-cache"))
}

/// LV2: the catalog (from the helper if there is one) and a host that loads
/// plugin descriptions only when they are used. Blocking: call it on a
/// background thread.
pub fn scan_lv2() -> (lm_host::Host, Vec<PluginInfo>) {
    let catalog = SCANNER
        .get()
        .and_then(|exe| run_helper::<Vec<PluginInfo>>(exe, "lv2").map_err(|e| tracing::warn!("LV2 scan process: {e}")).ok())
        .unwrap_or_else(|| {
            // In this process: the full world only for the catalog.
            let full = lm_host::Host::full_scan();
            full.catalog()
        });
    let host = lm_host::Host::lazy();
    lm_host::release_free_memory();
    (host, catalog)
}

/// CLAP: the scan result (from the helper if there is one). A helper that
/// crashes is started again: the file it was loading is then skipped
/// (`clap-scanning` marker → blocked list). Blocking.
pub fn scan_clap() -> lm_host::clap::ScanResult {
    let Some(exe) = SCANNER.get() else {
        let r = lm_host::clap::scan::scan(&lm_host::clap::scan::default_dirs(), &clap_cache());
        lm_host::release_free_memory();
        return r;
    };
    for attempt in 1..=CLAP_ATTEMPTS {
        match run_helper::<lm_host::clap::ScanResult>(exe, "clap") {
            Ok(r) => return r,
            Err(e) => tracing::warn!("CLAP scan process (attempt {attempt}): {e}"),
        }
    }
    // Never in this process: what crashed the helper would crash the mixer.
    tracing::warn!(target: crate::STATUS, "CLAP: Scan abgebrochen, keine CLAP-Plugins");
    lm_host::clap::ScanResult::default()
}

/// Start the helper for `format`, wait for it, read its result.
fn run_helper<T: serde::de::DeserializeOwned>(exe: &Path, format: &str) -> Result<T, String> {
    let out = std::env::temp_dir().join(format!("jammeeter-scan-{}-{format}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let status = Command::new(exe)
        .arg(SCAN_ARG)
        .arg(format)
        .arg(&out)
        .env(LANG_ENV, lm_i18n::current().code())
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    let result = if status.success() {
        std::fs::read(&out)
            .map_err(|e| format!("{}: {e}", out.display()))
            .and_then(|b| serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", out.display())))
    } else {
        Err(format!("ended with {status}"))
    };
    let _ = std::fs::remove_file(&out);
    result
}
