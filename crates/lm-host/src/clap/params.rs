//! CLAP parameters: how they appear in the FX window ([`to_param_info`]) and
//! how values cross between the engine thread and the RT thread
//! ([`ClapParams`]), like LV2 control ports do (`crate::Params`).
//!
//! A CLAP parameter is identified by a stable numeric id; it travels as text
//! (`"12"`) in `ParamInfo::symbol`, so profiles and commands stay as they are.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use lm_protocol::{ParamChoice, ParamInfo, ParamKind};

use crate::ring::ByteRing;

/// Stepped parameters with at most this many values become a list when the
/// plugin names every value.
pub const MAX_CHOICES: usize = 64;

/// One parameter as the plugin describes it (plain data from `params.get_info`).
#[derive(Debug, Clone, PartialEq)]
pub struct RawParam {
    pub id: u32,
    pub name: String,
    /// Module path ("Filter/Cutoff" style), may be empty.
    pub module: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub stepped: bool,
    pub is_enum: bool,
    pub hidden: bool,
    pub readonly: bool,
    pub bypass: bool,
}

/// How a parameter is shown, or `None` when it is not shown at all: hidden,
/// read-only (meters), the plugin's bypass (the slot has its own on/off).
/// `text(value)` asks the plugin how it names a value (enums).
pub fn to_param_info(p: &RawParam, text: impl Fn(f64) -> Option<String>) -> Option<ParamInfo> {
    if p.hidden
        || p.readonly
        || p.bypass
        || !(p.min.is_finite() && p.max.is_finite())
        || p.max < p.min
    {
        return None;
    }
    let name = if p.module.is_empty() {
        p.name.clone()
    } else {
        format!("{} / {}", p.module.trim_end_matches('/'), p.name)
    };
    let steps = if p.stepped {
        (p.max - p.min).round() as usize + 1
    } else {
        0
    };
    let mut choices = Vec::new();
    let kind = if p.stepped && p.min == 0.0 && p.max == 1.0 && !p.is_enum {
        ParamKind::Toggle
    } else if p.stepped && steps <= MAX_CHOICES && (p.is_enum || p.max - p.min <= 1.0) {
        choices = (0..steps)
            .map(|k| p.min + k as f64)
            .map(|v| {
                text(v).map(|label| ParamChoice {
                    value: v as f32,
                    label,
                })
            })
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        if choices.is_empty() {
            ParamKind::Int
        } else {
            ParamKind::Enum
        }
    } else if p.stepped {
        ParamKind::Int
    } else {
        ParamKind::Float
    };
    Some(ParamInfo {
        symbol: p.id.to_string(),
        name,
        min: p.min as f32,
        max: p.max as f32,
        default: p.default.clamp(p.min, p.max) as f32,
        kind,
        choices,
        unit: None,
    })
}

/// Values shared between the engine thread (writer of user changes, reader
/// of plugin changes) and the RT thread.
pub(crate) struct Controls {
    /// Parameter ids, in the plugin's order.
    pub ids: Vec<u32>,
    /// `(id, index)` sorted by id, for events coming back from the plugin.
    pub by_id: Vec<(u32, usize)>,
    pub symbols: HashMap<String, usize>,
    /// f64 bits of each value.
    pub values: Vec<AtomicU64>,
    /// Latency the plugin reports (samples, f32 bits); NaN = none.
    pub latency: AtomicU32,
    /// Plugin → engine: values the plugin changed itself (its window,
    /// automation inside the plugin): `(index, f64 bytes)`.
    pub from_plugin: ByteRing,
}

impl Controls {
    pub fn new(params: &[(u32, f64)]) -> Self {
        let mut by_id: Vec<(u32, usize)> = params
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, i))
            .collect();
        by_id.sort_unstable();
        Self {
            ids: params.iter().map(|(id, _)| *id).collect(),
            by_id,
            symbols: params
                .iter()
                .enumerate()
                .map(|(i, (id, _))| (id.to_string(), i))
                .collect(),
            values: params
                .iter()
                .map(|(_, v)| AtomicU64::new(v.to_bits()))
                .collect(),
            latency: AtomicU32::new(f32::NAN.to_bits()),
            from_plugin: ByteRing::new(16 * 1024),
        }
    }

    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.by_id
            .binary_search_by_key(&id, |(i, _)| *i)
            .ok()
            .map(|k| self.by_id[k].1)
    }
}

/// Engine-side handle to a CLAP plugin's parameters.
#[derive(Clone)]
pub struct ClapParams(pub(crate) Arc<Controls>);

impl ClapParams {
    /// Set a parameter by its id as text; false for an unknown one. Reaches
    /// the plugin with its next run.
    pub fn set(&self, symbol: &str, value: f32) -> bool {
        match self.0.symbols.get(symbol) {
            Some(&i) => {
                self.0.values[i].store(f64::from(value).to_bits(), Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn get(&self, symbol: &str) -> Option<f32> {
        self.0
            .symbols
            .get(symbol)
            .map(|&i| f64::from_bits(self.0.values[i].load(Ordering::Relaxed)) as f32)
    }

    /// Latency (samples) the plugin reported when it was activated.
    pub fn latency_samples(&self) -> Option<f32> {
        let v = f32::from_bits(self.0.latency.load(Ordering::Relaxed));
        (v.is_finite() && v >= 0.0).then_some(v)
    }

    /// Values the plugin changed itself since the last call (its window),
    /// as `(symbol, value)`; the last change of each parameter only.
    pub fn take_plugin_writes(&self) -> Vec<(String, f32)> {
        let mut out: Vec<(String, f32)> = Vec::new();
        let mut buf = [0u8; 8];
        while let Some((i, 8)) = self.0.from_plugin.read(&mut buf) {
            let Some(&id) = self.0.ids.get(i as usize) else {
                continue;
            };
            let v = f64::from_ne_bytes(buf) as f32;
            let symbol = id.to_string();
            match out.iter_mut().find(|(s, _)| *s == symbol) {
                Some(e) => e.1 = v,
                None => out.push((symbol, v)),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: u32, min: f64, max: f64, stepped: bool) -> RawParam {
        RawParam {
            id,
            name: "P".into(),
            module: String::new(),
            min,
            max,
            default: min,
            stepped,
            is_enum: false,
            hidden: false,
            readonly: false,
            bypass: false,
        }
    }

    #[test]
    fn kinds_follow_the_flags() {
        let none = |_| None;
        assert_eq!(
            to_param_info(&raw(1, -60.0, 12.0, false), none)
                .unwrap()
                .kind,
            ParamKind::Float
        );
        assert_eq!(
            to_param_info(&raw(2, 0.0, 1.0, true), none).unwrap().kind,
            ParamKind::Toggle
        );
        assert_eq!(
            to_param_info(&raw(3, 0.0, 10.0, true), none).unwrap().kind,
            ParamKind::Int
        );
        let mut e = raw(4, 0.0, 2.0, true);
        e.is_enum = true;
        let names = ["Low", "Mid", "High"];
        let info = to_param_info(&e, |v| Some(names[v as usize].to_string())).unwrap();
        assert_eq!(info.kind, ParamKind::Enum);
        assert_eq!(
            info.choices
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            names
        );
        // An enum without names is still usable as a number.
        assert_eq!(to_param_info(&e, none).unwrap().kind, ParamKind::Int);
        // A 0/1 enum with names is a list, not a switch.
        let mut b = raw(5, 0.0, 1.0, true);
        b.is_enum = true;
        assert_eq!(
            to_param_info(&b, |v| Some(format!("{v}"))).unwrap().kind,
            ParamKind::Enum
        );
    }

    #[test]
    fn hidden_readonly_and_bypass_are_not_shown() {
        for f in [
            |p: &mut RawParam| p.hidden = true,
            |p: &mut RawParam| p.readonly = true,
            |p: &mut RawParam| p.bypass = true,
        ] {
            let mut p = raw(1, 0.0, 1.0, false);
            f(&mut p);
            assert!(to_param_info(&p, |_| None).is_none());
        }
    }

    #[test]
    fn symbol_is_the_id_and_module_prefixes_the_name() {
        let mut p = raw(4711, 0.0, 1.0, false);
        p.module = "Filter/".into();
        p.name = "Cutoff".into();
        p.default = 5.0; // outside the range: clamped
        let info = to_param_info(&p, |_| None).unwrap();
        assert_eq!(info.symbol, "4711");
        assert_eq!(info.name, "Filter / Cutoff");
        assert_eq!(info.default, 1.0);
    }

    #[test]
    fn values_cross_by_symbol_and_plugin_writes_keep_the_last() {
        let c = Arc::new(Controls::new(&[(7, 0.0), (3, 1.0)]));
        let p = ClapParams(c.clone());
        assert!(p.set("3", 0.25));
        assert!(!p.set("99", 1.0));
        assert_eq!(p.get("3"), Some(0.25));
        assert_eq!(c.index_of(7), Some(0));
        assert_eq!(c.index_of(3), Some(1));
        assert_eq!(c.index_of(5), None);
        c.from_plugin.write(0, &[&1.5f64.to_ne_bytes()]);
        c.from_plugin.write(0, &[&2.5f64.to_ne_bytes()]);
        c.from_plugin.write(1, &[&(-1.0f64).to_ne_bytes()]);
        assert_eq!(
            p.take_plugin_writes(),
            vec![("7".to_string(), 2.5), ("3".to_string(), -1.0)]
        );
        assert!(p.take_plugin_writes().is_empty());
    }
}
