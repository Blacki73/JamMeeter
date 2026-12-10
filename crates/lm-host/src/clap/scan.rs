//! Finding CLAP plugins (docs/PlanClapPlugins.md).
//!
//! CLAP tells a plugin's audio ports and parameters only once it is
//! instantiated, so the scan creates every plugin once (on the scan thread,
//! which is the main thread for those instances) and destroys it again.
//! Because a broken plugin can take the whole program down while that
//! happens, the scan
//!
//! - remembers its results per file (path, size, mtime) in `clap.json`, so
//!   only new or changed files are loaded again, and
//! - writes `clap-scanning` with the file's path before loading it: if the
//!   next start finds that marker, the file crashed us and goes onto the
//!   blocked list (`clap-blocked.json`) until it changes or the user asks
//!   for a new scan.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::path::{Path, PathBuf};

use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, PluginGui};
use clack_extensions::latency::PluginLatency;
use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_host::prelude::*;
use lm_protocol::{PluginFormat, PluginInfo};
use serde::{Deserialize, Serialize};

use super::params::{to_param_info, RawParam};
use super::{create_instance, Instance};
use crate::catalog::incompatibility;

pub const CACHE_FILE: &str = "clap.json";
pub const BLOCKED_FILE: &str = "clap-blocked.json";
pub const MARKER_FILE: &str = "clap-scanning";

/// Where CLAP plugins live, searched in this order:
/// 1. [`program_plugins_dir`]: `plugins/` next to the program (portable),
/// 2. `CLAP_PATH`,
/// 3. [`bundled_dir`]: the plugins installed with JAMMeeter,
/// 4. the standard places `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap`.
///
/// A plugin found twice counts where it is found first (see [`scan`]).
pub fn default_dirs() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let mut v: Vec<PathBuf> = Vec::new();
    v.extend(program_plugins_dir(exe.as_deref(), appimage.as_deref()));
    v.extend(
        std::env::var_os("CLAP_PATH")
            .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .unwrap_or_default(),
    );
    v.extend(exe.as_deref().and_then(bundled_dir));
    if let Some(home) = std::env::var_os("HOME") {
        v.push(Path::new(&home).join(".clap"));
    }
    v.push("/usr/lib/clap".into());
    v.push("/usr/local/lib/clap".into());
    v
}

/// `plugins/` in the program's folder, for a portable copy: next to the
/// binary, or for an AppImage next to the `.AppImage` file (`APPIMAGE`; the
/// binary itself lives in a read-only mount that changes on every start).
/// `None` when the folder does not exist.
pub fn program_plugins_dir(exe: Option<&Path>, appimage: Option<&Path>) -> Option<PathBuf> {
    let base = match appimage {
        Some(file) => file.parent()?,
        None => exe?.parent()?,
    };
    let dir = base.join("plugins");
    dir.is_dir().then_some(dir)
}

/// `<program>/../lib/clap`: the plugins installed with JAMMeeter (JAM Voice
/// Changer). `/usr/lib/clap` for the .deb, `~/.local/lib/clap` for
/// `make install-app`, inside the AppImage its own `usr/lib/clap`.
pub fn bundled_dir(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?.parent()?.join("lib/clap");
    dir.is_dir().then_some(dir)
}

/// Every `*.clap` file below `dirs` (recursively; a `.clap` directory is a
/// macOS bundle and not ours), each once: in the order of `dirs`, sorted
/// within each.
pub fn find_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let path = e.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                if depth < 8 {
                    walk(&path, depth + 1, out);
                }
            } else if path.extension().is_some_and(|x| x == "clap") {
                out.push(std::fs::canonicalize(&path).unwrap_or(path));
            }
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        let mut found = Vec::new();
        walk(d, 0, &mut found);
        found.sort();
        for f in found {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

/// A file's identity for the cache: changes when it is replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStamp {
    pub size: u64,
    pub mtime: i64,
}

impl FileStamp {
    pub fn of(path: &Path) -> Option<Self> {
        let m = std::fs::metadata(path).ok()?;
        let mtime = m
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Some(Self {
            size: m.len(),
            mtime,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheEntry {
    pub stamp: Option<FileStamp>,
    pub plugins: Vec<PluginInfo>,
}

/// What the scan found.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ScanResult {
    /// Every plugin, compatible or not, sorted by name.
    pub plugins: Vec<PluginInfo>,
    /// Plugin key (`clap:<id>`) → its file.
    pub files: BTreeMap<String, PathBuf>,
    /// Files skipped because they crashed an earlier scan.
    pub blocked: Vec<PathBuf>,
}

/// The cache folder's files. Pure data and file handling, so it is testable
/// without plugins.
pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(&self, name: &str) -> T {
        std::fs::read(self.dir.join(name))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) {
        let _ = std::fs::create_dir_all(&self.dir);
        let tmp = self.dir.join(format!("{name}.tmp"));
        if let Ok(bytes) = serde_json::to_vec_pretty(value) {
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, self.dir.join(name));
            }
        }
    }

    pub fn entries(&self) -> BTreeMap<PathBuf, CacheEntry> {
        self.read(CACHE_FILE)
    }

    pub fn save_entries(&self, e: &BTreeMap<PathBuf, CacheEntry>) {
        self.write(CACHE_FILE, e)
    }

    pub fn blocked(&self) -> BTreeMap<PathBuf, Option<FileStamp>> {
        self.read(BLOCKED_FILE)
    }

    pub fn save_blocked(&self, b: &BTreeMap<PathBuf, Option<FileStamp>>) {
        self.write(BLOCKED_FILE, b)
    }

    /// Before loading `file`.
    pub fn mark(&self, file: &Path) {
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(
            self.dir.join(MARKER_FILE),
            file.as_os_str().as_encoded_bytes(),
        );
    }

    /// After the file loaded (or failed) without crashing.
    pub fn unmark(&self) {
        let _ = std::fs::remove_file(self.dir.join(MARKER_FILE));
    }

    /// A marker left behind: the file it names crashed the last scan. It
    /// goes onto the blocked list; returns it.
    pub fn take_crashed(&self) -> Option<PathBuf> {
        let bytes = std::fs::read(self.dir.join(MARKER_FILE)).ok()?;
        self.unmark();
        // SAFETY: written by `mark` from an OsStr's encoded bytes.
        let path =
            PathBuf::from(unsafe { std::ffi::OsString::from_encoded_bytes_unchecked(bytes) });
        let mut blocked = self.blocked();
        blocked.insert(path.clone(), FileStamp::of(&path));
        self.save_blocked(&blocked);
        Some(path)
    }

    /// Forget everything (a new scan from scratch).
    pub fn clear(&self) {
        for f in [CACHE_FILE, BLOCKED_FILE, MARKER_FILE] {
            let _ = std::fs::remove_file(self.dir.join(f));
        }
    }
}

/// Scan `dirs`, reusing what `cache` knows. Slow for new files (each plugin
/// is loaded once); run it on its own thread.
pub fn scan(dirs: &[PathBuf], cache: &Cache) -> ScanResult {
    if let Some(crashed) = cache.take_crashed() {
        tracing::warn!(
            "CLAP: {} crashed the last scan and is skipped",
            crashed.display()
        );
    }
    let mut blocked_list = cache.blocked();
    let old = cache.entries();
    let mut entries = BTreeMap::new();
    let mut result = ScanResult::default();
    for file in find_files(dirs) {
        let stamp = FileStamp::of(&file);
        if let Some(b) = blocked_list.get(&file) {
            if *b == stamp {
                result.blocked.push(file);
                continue;
            }
            blocked_list.remove(&file); // changed since: try again
        }
        let entry = match old.get(&file) {
            Some(e) if e.stamp.is_some() && e.stamp == stamp => e.clone(),
            _ => {
                cache.mark(&file);
                let plugins = describe_file(&file);
                cache.unmark();
                CacheEntry { stamp, plugins }
            }
        };
        // The same plugin in two places (the bundled one and an own copy in
        // ~/.clap): the first directory wins, listed once.
        for p in &entry.plugins {
            if !result.files.contains_key(&p.uri) {
                result.files.insert(p.uri.clone(), file.clone());
                result.plugins.push(p.clone());
            }
        }
        entries.insert(file, entry);
    }
    cache.save_entries(&entries);
    cache.save_blocked(&blocked_list);
    result.plugins.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.uri.cmp(&b.uri))
    });
    result
}

/// Every plugin of one file. A file that does not load gives none.
pub fn describe_file(file: &Path) -> Vec<PluginInfo> {
    // SAFETY: loading a plugin library runs its code; that is what a scan is.
    let entry = match unsafe { PluginEntry::load(file) } {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!("CLAP: {} does not load: {e}", file.display());
            return Vec::new();
        }
    };
    let Some(factory) = entry.get_plugin_factory() else {
        return Vec::new();
    };
    let descriptors: Vec<(String, String, Option<String>, Vec<String>)> = factory
        .plugin_descriptors()
        .filter_map(|d| {
            let id = d.id()?.to_str().ok()?.to_string();
            let name = d
                .name()
                .and_then(|n| n.to_str().ok())
                .unwrap_or(&id)
                .to_string();
            let vendor = d
                .vendor()
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
                .filter(|v| !v.is_empty());
            let features = d
                .features()
                .filter_map(|f| f.to_str().ok().map(str::to_string))
                .collect();
            Some((id, name, vendor, features))
        })
        .collect();
    descriptors
        .into_iter()
        .map(|(id, name, vendor, features)| describe(&entry, &id, name, vendor, &features))
        .collect()
}

/// Display class from the plugin's features, like LV2's ("Reverb Plugin").
pub fn class_of(features: &[String]) -> String {
    const GENERIC: [&str; 11] = [
        "audio-effect",
        "instrument",
        "note-effect",
        "note-detector",
        "analyzer",
        "stereo",
        "mono",
        "surround",
        "ambisonic",
        "free-and-open-source",
        "utility",
    ];
    let pick = features
        .iter()
        .find(|f| !GENERIC.contains(&f.as_str()))
        .or_else(|| features.iter().find(|f| f.as_str() == "utility"));
    match pick {
        Some(f) => {
            let mut words: Vec<String> = f
                .split('-')
                .map(|w| {
                    let mut c = w.chars();
                    c.next()
                        .map(|first| first.to_uppercase().collect::<String>() + c.as_str())
                        .unwrap_or_default()
                })
                .collect();
            words.push("Plugin".into());
            words.join(" ")
        }
        None => "Plugin".into(),
    }
}

/// Load one plugin and read what the catalog shows. A plugin that fails to
/// instantiate is listed as incompatible with the reason.
fn describe(
    entry: &PluginEntry,
    id: &str,
    name: String,
    author: Option<String>,
    features: &[String],
) -> PluginInfo {
    let mut info = PluginInfo {
        uri: format!("{}{id}", PluginFormat::CLAP_PREFIX),
        name: name.clone(),
        author,
        class: class_of(features),
        compatible: false,
        reason: None,
        params: Vec::new(),
        reports_latency: false,
        ui: false,
        mono: false,
        format: PluginFormat::Clap,
    };
    let mut inst = match create_instance(entry, id, &name) {
        Ok(i) => i,
        Err(e) => {
            info.reason = Some(e);
            return info;
        }
    };
    let ports = main_ports(&mut inst);
    let instrument = features.iter().any(|f| f == "instrument")
        || !features
            .iter()
            .any(|f| f == "audio-effect" || f == "analyzer" || f == "utility");
    let (audio_in, audio_out) = match ports {
        Some(Ports {
            main_in,
            main_out,
            extra_in,
        }) => (main_in + extra_in, main_out),
        None => (0, 0),
    };
    info.reason = incompatibility(audio_in as usize, audio_out as usize, 0, instrument);
    info.compatible = info.reason.is_none();
    info.mono = (audio_in, audio_out) == (1, 1);
    info.params = read_params(&mut inst)
        .iter()
        .filter_map(|(raw, texts)| {
            to_param_info(raw, |v| {
                texts.iter().find(|(x, _)| *x == v).map(|(_, t)| t.clone())
            })
        })
        .collect();
    info.ui = has_x11_gui(&mut inst);
    let shared = inst.plugin_shared_handle();
    info.reports_latency = shared.get_extension::<PluginLatency>().is_some();
    info
}

/// Channel counts of the main ports; side inputs counted extra.
pub(crate) struct Ports {
    pub main_in: u32,
    pub main_out: u32,
    pub extra_in: u32,
}

pub(crate) fn main_ports(inst: &mut Instance) -> Option<Ports> {
    let ext = inst
        .plugin_shared_handle()
        .get_extension::<PluginAudioPorts>()?;
    let handle = inst.plugin_handle();
    let mut buf = AudioPortInfoBuffer::new();
    let mut side = |is_input: bool| -> (u32, u32) {
        let mut main = 0;
        let mut extra = 0;
        for i in 0..ext.count(&handle, is_input) {
            if let Some(p) = ext.get(&handle, i, is_input, &mut buf) {
                if i == 0 && (p.flags.contains(AudioPortFlags::IS_MAIN) || main == 0) && main == 0 {
                    main = p.channel_count;
                } else {
                    extra += p.channel_count;
                }
            }
        }
        (main, extra)
    };
    let (main_in, extra_in) = side(true);
    let (main_out, _) = side(false);
    Some(Ports {
        main_in,
        main_out,
        extra_in,
    })
}

/// Every parameter with, for stepped ones with few values, the plugin's
/// name for each value.
pub(crate) fn read_params(inst: &mut Instance) -> Vec<(RawParam, Vec<(f64, String)>)> {
    let Some(ext) = inst.plugin_shared_handle().get_extension::<PluginParams>() else {
        return Vec::new();
    };
    let handle = inst.plugin_handle();
    let mut buf = ParamInfoBuffer::new();
    let mut text = [0u8; 256];
    let mut out = Vec::new();
    for i in 0..ext.count(&handle) {
        let Some(p) = ext.get_info(&handle, i, &mut buf) else {
            continue;
        };
        let raw = RawParam {
            id: p.id.get(),
            name: String::from_utf8_lossy(p.name).into_owned(),
            module: String::from_utf8_lossy(p.module).into_owned(),
            min: p.min_value,
            max: p.max_value,
            default: p.default_value,
            stepped: p.flags.contains(ParamInfoFlags::IS_STEPPED),
            is_enum: p.flags.contains(ParamInfoFlags::IS_ENUM),
            hidden: p.flags.contains(ParamInfoFlags::IS_HIDDEN),
            readonly: p.flags.contains(ParamInfoFlags::IS_READONLY),
            bypass: p.flags.contains(ParamInfoFlags::IS_BYPASS),
        };
        let mut texts = Vec::new();
        if raw.stepped
            && raw.max - raw.min < super::params::MAX_CHOICES as f64
            && raw.min.is_finite()
        {
            let mut v = raw.min;
            while v <= raw.max {
                if let Ok(t) = ext.value_to_text(&handle, p.id, v, &mut text) {
                    texts.push((v, String::from_utf8_lossy(t).into_owned()));
                }
                v += 1.0;
            }
        }
        out.push((raw, texts));
    }
    out
}

/// The window kinds we can show: X11, embedded or floating.
pub(crate) fn has_x11_gui(inst: &mut Instance) -> bool {
    let Some(gui) = inst.plugin_shared_handle().get_extension::<PluginGui>() else {
        return false;
    };
    let handle = inst.plugin_handle();
    [false, true].into_iter().any(|floating| {
        gui.is_api_supported(
            &handle,
            GuiConfiguration {
                api_type: GuiApiType::X11,
                is_floating: floating,
            },
        )
    })
}

/// For error texts: a C string of the id.
pub(crate) fn c_id(id: &str) -> Result<CString, String> {
    CString::new(id).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_comes_from_the_first_specific_feature() {
        let f = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            class_of(&f(&["audio-effect", "stereo", "reverb"])),
            "Reverb Plugin"
        );
        assert_eq!(
            class_of(&f(&["audio-effect", "pitch-correction"])),
            "Pitch Correction Plugin"
        );
        assert_eq!(
            class_of(&f(&["audio-effect", "utility", "stereo"])),
            "Utility Plugin"
        );
        assert_eq!(class_of(&f(&["audio-effect"])), "Plugin");
    }

    #[test]
    fn crashed_files_are_blocked_until_they_change() {
        let dir = std::env::temp_dir().join(format!("lm-clap-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(plugins.join("sub")).unwrap();
        let bad = plugins.join("sub/bad.clap");
        std::fs::write(&bad, b"not a plugin").unwrap();
        std::fs::write(plugins.join("readme.txt"), b"x").unwrap();
        let cache = Cache::new(dir.join("cache"));

        // A scan that died while loading bad.clap leaves its marker.
        cache.mark(&std::fs::canonicalize(&bad).unwrap());
        let r = scan(std::slice::from_ref(&plugins), &cache);
        assert_eq!(r.blocked, vec![std::fs::canonicalize(&bad).unwrap()]);
        assert!(r.plugins.is_empty());
        assert!(!dir.join("cache").join(MARKER_FILE).exists());

        // Still blocked on the next scan …
        assert_eq!(
            scan(std::slice::from_ref(&plugins), &cache).blocked.len(),
            1
        );
        // … until the file changes: then it is loaded again (and, being no
        // plugin, gives nothing, but is cached as such).
        std::fs::write(&bad, b"not a plugin either, longer").unwrap();
        let r = scan(std::slice::from_ref(&plugins), &cache);
        assert!(r.blocked.is_empty());
        assert_eq!(cache.entries().len(), 1);

        // A new scan from scratch forgets both lists.
        cache.mark(&bad);
        cache.clear();
        assert!(cache.entries().is_empty() && cache.blocked().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_plugins_folder_next_to_the_program_or_the_appimage() {
        let dir = std::env::temp_dir().join(format!("lm-clap-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app/bin")).unwrap();
        std::fs::create_dir_all(dir.join("app/lib/clap")).unwrap();
        let exe = dir.join("app/bin/jammeeter");
        assert_eq!(
            program_plugins_dir(Some(&exe), None),
            None,
            "no folder, no entry"
        );
        std::fs::create_dir_all(dir.join("app/bin/plugins")).unwrap();
        assert_eq!(
            program_plugins_dir(Some(&exe), None),
            Some(dir.join("app/bin/plugins"))
        );
        assert_eq!(bundled_dir(&exe), Some(dir.join("app/lib/clap")));
        // AppImage: next to the .AppImage file, not in its mount.
        let image = dir.join("JAMMeeter.AppImage");
        assert_eq!(program_plugins_dir(Some(&exe), Some(&image)), None);
        std::fs::create_dir_all(dir.join("plugins")).unwrap();
        assert_eq!(
            program_plugins_dir(Some(&exe), Some(&image)),
            Some(dir.join("plugins"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_clap_files_recursively_once() {
        let dir = std::env::temp_dir().join(format!("lm-clap-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/b/x.clap"), b"").unwrap();
        std::fs::write(dir.join("y.clap"), b"").unwrap();
        std::fs::write(dir.join("z.so"), b"").unwrap();
        let found = find_files(&[dir.join("a"), dir.clone()]);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].ends_with("a/b/x.clap"),
            "the order of the directories: {found:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
