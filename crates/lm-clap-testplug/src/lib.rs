//! CLAP test plugins for JAMMeeter's tests (`lm-host`, `make test-audio`).
//! Never shipped. Two plugins in one entry:
//!
//! - `org.jammeeter.test.gain` (stereo, 2 → 2) and
//! - `org.jammeeter.test.gain-mono` (mono, 1 → 1, the host runs it twice).
//!
//! Both multiply by a gain and report what a host needs to get right:
//!
//! | id | name     | kind                                        |
//! |----|----------|---------------------------------------------|
//! | 1  | Gain     | −60 … +12 dB, default 0                     |
//! | 2  | Polarity | stepped enum: 0 Normal, 1 Inverted          |
//! | 3  | Hidden   | `IS_HIDDEN`: a host must not show it        |
//! | 4  | Bypass   | `IS_BYPASS`: the host has its own on/off    |
//! | 5  | Nudge    | stepped 0/1: set to 1, the plugin itself    |
//! |    |          | sets Gain to −6 dB and reports it as an     |
//! |    |          | output event (what a plugin window does)    |
//!
//! Latency: [`LATENCY`] samples (reported only; the audio is not delayed).
//! State: the text `gain=<dB>;tag=<text>`, with a tag only the state
//! carries (`TAG_PARAM` is not a parameter), so a test can tell a restored
//! state from parameter values.

use std::ffi::CStr;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use clack_extensions::audio_ports::{
    AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts,
    PluginAudioPortsImpl,
};
use clack_extensions::latency::{HostLatency, PluginLatency, PluginLatencyImpl};
use clack_extensions::params::{
    ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginAudioProcessorParams,
    PluginMainThreadParams, PluginParams,
};
use clack_extensions::state::{PluginState, PluginStateImpl};
use clack_plugin::entry::prelude::*;
use clack_plugin::events::event_types::ParamValueEvent;
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use clack_plugin::utils::Cookie;

pub const STEREO_ID: &str = "org.jammeeter.test.gain";
pub const MONO_ID: &str = "org.jammeeter.test.gain-mono";
pub const LATENCY: u32 = 64;

pub const GAIN: u32 = 1;
pub const POLARITY: u32 = 2;
pub const HIDDEN: u32 = 3;
pub const BYPASS: u32 = 4;
pub const NUDGE: u32 = 5;
/// The value Nudge sets Gain to.
pub const NUDGE_DB: f64 = -6.0;

/// Values shared by the main thread (params, state) and the audio thread.
pub struct Shared {
    gain_db: AtomicU64,
    polarity: AtomicU64,
    nudge: AtomicU64,
    tag: Mutex<String>,
}

impl Shared {
    fn get(a: &AtomicU64) -> f64 {
        f64::from_bits(a.load(Ordering::Relaxed))
    }
    fn set(a: &AtomicU64, v: f64) {
        a.store(v.to_bits(), Ordering::Relaxed)
    }
    fn value(&self, id: u32) -> Option<f64> {
        Some(match id {
            GAIN => Self::get(&self.gain_db),
            POLARITY => Self::get(&self.polarity),
            NUDGE => Self::get(&self.nudge),
            HIDDEN | BYPASS => 0.0,
            _ => return None,
        })
    }
    fn apply(&self, id: u32, v: f64) {
        match id {
            GAIN => Self::set(&self.gain_db, v.clamp(-60.0, 12.0)),
            POLARITY => Self::set(&self.polarity, v.round().clamp(0.0, 1.0)),
            NUDGE => Self::set(&self.nudge, v.round().clamp(0.0, 1.0)),
            _ => {}
        }
    }
}

impl<'a> PluginShared<'a> for Shared {}

pub struct MainThread<'a> {
    shared: &'a Shared,
    channels: u32,
    host: HostMainThreadHandle<'a>,
}

impl<'a> PluginMainThread<'a, Shared> for MainThread<'a> {}

/// One plugin type for both variants; the channel count lives in the main
/// thread part.
pub struct GainPlugin;

impl Plugin for GainPlugin {
    type AudioProcessor<'a> = Processor<'a>;
    type Shared<'a> = Shared;
    type MainThread<'a> = MainThread<'a>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&Shared>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginParams>()
            .register::<PluginLatency>()
            .register::<PluginState>();
    }
}

pub struct Processor<'a> {
    shared: &'a Shared,
}

impl Processor<'_> {
    fn handle_events(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        for e in input {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() {
                if let Some(id) = p.param_id() {
                    self.shared.apply(id.get(), p.value());
                }
            }
        }
        // Nudge: the plugin changes a parameter itself and tells the host.
        if Shared::get(&self.shared.nudge) >= 0.5 {
            Shared::set(&self.shared.nudge, 0.0);
            Shared::set(&self.shared.gain_db, NUDGE_DB);
            let _ = output.try_push(ParamValueEvent::new(
                0,
                ClapId::new(GAIN),
                Pckn::match_all(),
                NUDGE_DB,
            ));
            let _ = output.try_push(ParamValueEvent::new(
                0,
                ClapId::new(NUDGE),
                Pckn::match_all(),
                0.0,
            ));
        }
    }
}

impl<'a> PluginAudioProcessor<'a, Shared, MainThread<'a>> for Processor<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        main_thread: &MainThread<'a>,
        shared: &'a Shared,
        _config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        // Like DPF: report the latency while being activated (allowed by
        // CLAP; a host must not take it as a restart request).
        if let Some(latency) = main_thread.host.get_extension::<HostLatency>() {
            latency.changed(&main_thread.host);
        }
        Ok(Self { shared })
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        self.handle_events(events.input, events.output);
        let mut g = 10f64.powf(Shared::get(&self.shared.gain_db) / 20.0) as f32;
        if Shared::get(&self.shared.polarity) >= 0.5 {
            g = -g;
        }
        for mut port in &mut audio {
            let Some(channels) = port.channels()?.into_f32() else {
                continue;
            };
            for pair in channels {
                match pair {
                    ChannelPair::InputOnly(_) => {}
                    ChannelPair::OutputOnly(out) => out.fill(0.0),
                    ChannelPair::InputOutput(input, out) => {
                        for (o, i) in out.iter_mut().zip(input) {
                            *o = i * g;
                        }
                    }
                    ChannelPair::InPlace(buf) => buf.iter_mut().for_each(|s| *s *= g),
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}

impl PluginAudioProcessorParams for Processor<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.handle_events(input, output);
    }
}

impl PluginAudioPortsImpl for MainThread<'_> {
    fn count(&self, _is_input: bool) -> u32 {
        1
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        if index != 0 {
            return;
        }
        writer.set(&AudioPortInfo {
            id: ClapId::new(0),
            name: if is_input { b"In" } else { b"Out" },
            channel_count: self.channels,
            flags: AudioPortFlags::IS_MAIN,
            port_type: Some(if self.channels == 1 {
                AudioPortType::MONO
            } else {
                AudioPortType::STEREO
            }),
            in_place_pair: None,
        });
    }
}

/// id, name, min, max, default, flags.
type ParamRow = (u32, &'static [u8], f64, f64, f64, ParamInfoFlags);

const PARAMS: [ParamRow; 5] = [
    (
        GAIN,
        b"Gain",
        -60.0,
        12.0,
        0.0,
        ParamInfoFlags::IS_AUTOMATABLE,
    ),
    (
        POLARITY,
        b"Polarity",
        0.0,
        1.0,
        0.0,
        ParamInfoFlags::IS_STEPPED.union(ParamInfoFlags::IS_ENUM),
    ),
    (HIDDEN, b"Hidden", 0.0, 1.0, 0.0, ParamInfoFlags::IS_HIDDEN),
    (
        BYPASS,
        b"Bypass",
        0.0,
        1.0,
        0.0,
        ParamInfoFlags::IS_STEPPED.union(ParamInfoFlags::IS_BYPASS),
    ),
    (NUDGE, b"Nudge", 0.0, 1.0, 0.0, ParamInfoFlags::IS_STEPPED),
];

impl PluginMainThreadParams for MainThread<'_> {
    fn count(&self) -> u32 {
        PARAMS.len() as u32
    }

    fn get_info(&self, index: u32, info: &mut ParamInfoWriter) {
        let Some(&(id, name, min, max, default, flags)) = PARAMS.get(index as usize) else {
            return;
        };
        info.set(&ParamInfo {
            id: ClapId::new(id),
            flags,
            cookie: Cookie::empty(),
            name,
            module: b"",
            min_value: min,
            max_value: max,
            default_value: default,
        });
    }

    fn get_value(&self, id: ClapId) -> Option<f64> {
        self.shared.value(id.get())
    }

    fn value_to_text(
        &self,
        id: ClapId,
        value: f64,
        writer: &mut ParamDisplayWriter,
    ) -> std::fmt::Result {
        use std::fmt::Write as _;
        match id.get() {
            GAIN => write!(writer, "{value:.1} dB"),
            POLARITY => writer.write_str(if value >= 0.5 { "Inverted" } else { "Normal" }),
            _ => write!(writer, "{value}"),
        }
    }

    fn text_to_value(&self, _id: ClapId, text: &CStr) -> Option<f64> {
        text.to_str().ok()?.trim_end_matches(" dB").parse().ok()
    }

    fn flush(&self, input: &InputEvents, _output: &mut OutputEvents) {
        for e in input {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() {
                if let Some(id) = p.param_id() {
                    self.shared.apply(id.get(), p.value());
                }
            }
        }
    }
}

impl PluginLatencyImpl for MainThread<'_> {
    fn get(&self) -> u32 {
        LATENCY
    }
}

impl PluginStateImpl for MainThread<'_> {
    fn save(&self, output: &mut OutputStream) -> Result<(), PluginError> {
        let tag = self
            .shared
            .tag
            .lock()
            .map(|t| t.clone())
            .unwrap_or_default();
        let text = format!("gain={};tag={tag}", Shared::get(&self.shared.gain_db));
        output
            .write_all(text.as_bytes())
            .map_err(|_| PluginError::Message("state write"))?;
        Ok(())
    }

    fn load(&self, input: &mut InputStream) -> Result<(), PluginError> {
        let mut text = String::new();
        input
            .read_to_string(&mut text)
            .map_err(|_| PluginError::Message("state read"))?;
        for part in text.split(';') {
            match part.split_once('=') {
                Some(("gain", v)) => self
                    .shared
                    .apply(GAIN, v.parse().map_err(|_| PluginError::Message("gain"))?),
                Some(("tag", v)) => {
                    *self
                        .shared
                        .tag
                        .lock()
                        .map_err(|_| PluginError::Message("tag"))? = v.to_string()
                }
                _ => return Err(PluginError::Message("bad state")),
            }
        }
        Ok(())
    }
}

/// Sets the state-only tag: for tests, through the state's text format.
pub fn state_with_tag(gain_db: f64, tag: &str) -> Vec<u8> {
    format!("gain={gain_db};tag={tag}").into_bytes()
}

pub struct Factory {
    stereo: PluginDescriptor,
    mono: PluginDescriptor,
}

impl PluginFactoryImpl for Factory {
    fn plugin_count(&self) -> u32 {
        2
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        match index {
            0 => Some(&self.stereo),
            1 => Some(&self.mono),
            _ => None,
        }
    }

    fn create_plugin<'a>(
        &'a self,
        host_info: HostInfo<'a>,
        plugin_id: &CStr,
    ) -> Option<PluginInstance<'a>> {
        let (descriptor, channels) = if Some(plugin_id) == self.stereo.id() {
            (&self.stereo, 2)
        } else if Some(plugin_id) == self.mono.id() {
            (&self.mono, 1)
        } else {
            return None;
        };
        Some(PluginInstance::new::<GainPlugin>(
            host_info,
            descriptor,
            |_host| {
                Ok(Shared {
                    gain_db: AtomicU64::new(0f64.to_bits()),
                    polarity: AtomicU64::new(0f64.to_bits()),
                    nudge: AtomicU64::new(0f64.to_bits()),
                    tag: Mutex::new(String::new()),
                })
            },
            move |host, shared| {
                Ok(MainThread {
                    shared,
                    channels,
                    host,
                })
            },
        ))
    }
}

pub struct TestEntry {
    factory: PluginFactoryWrapper<Factory>,
}

impl Entry for TestEntry {
    fn new(_bundle_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        use clack_plugin::plugin::features::{AUDIO_EFFECT, MONO, STEREO, UTILITY};
        Ok(Self {
            factory: PluginFactoryWrapper::new(Factory {
                stereo: PluginDescriptor::new(STEREO_ID, "Test Gain")
                    .with_vendor("JAMMeeter Tests")
                    .with_features([AUDIO_EFFECT, UTILITY, STEREO]),
                mono: PluginDescriptor::new(MONO_ID, "Test Gain Mono")
                    .with_vendor("JAMMeeter Tests")
                    .with_features([AUDIO_EFFECT, MONO]),
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.factory);
    }
}

clack_export_entry!(TestEntry);
