//! The CLAP side: one mono effect (1 → 1; JAMMeeter runs a stereo channel
//! as dual mono, other hosts likewise or on a mono track).
//!
//! | id | name   | range                                  |
//! |----|--------|----------------------------------------|
//! | 1  | Voice  | stepped enum over [`VOICES`]           |
//! | 2  | Amount | 0 … 100 % wet, default 100             |
//! | 3  | Pitch  | −12 … +12 semitones on top of the voice |
//! | 4  | Output | −24 … +12 dB                           |
//!
//! Latency: the pitch shifter's (27.6 ms at 48 kHz), the same for every
//! voice. State: `voice=…;amount=…;pitch=…;output=…` (hosts that keep only
//! the state still get every value back).

use std::ffi::CStr;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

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
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use clack_plugin::utils::Cookie;

use crate::voice::{VoiceChanger, VOICES};

pub const PLUGIN_ID: &str = "org.jammeeter.voice-changer";
pub const PLUGIN_NAME: &str = "JAM Voice Changer";

pub const VOICE: u32 = 1;
pub const AMOUNT: u32 = 2;
pub const PITCH: u32 = 3;
pub const OUTPUT: u32 = 4;

/// id, name, min, max, default, flags.
type ParamRow = (u32, &'static [u8], f64, f64, f64, ParamInfoFlags);

const AUTOMATABLE: ParamInfoFlags = ParamInfoFlags::IS_AUTOMATABLE;

const PARAMS: [ParamRow; 4] = [
    (
        VOICE,
        b"Voice",
        0.0,
        (VOICES.len() - 1) as f64,
        0.0,
        ParamInfoFlags::IS_STEPPED
            .union(ParamInfoFlags::IS_ENUM)
            .union(AUTOMATABLE),
    ),
    (AMOUNT, b"Amount", 0.0, 100.0, 100.0, AUTOMATABLE),
    (PITCH, b"Pitch", -12.0, 12.0, 0.0, AUTOMATABLE),
    (OUTPUT, b"Output", -24.0, 12.0, 0.0, AUTOMATABLE),
];

fn range(id: u32) -> Option<(f64, f64, f64)> {
    PARAMS.iter().find(|p| p.0 == id).map(|p| (p.2, p.3, p.4))
}

/// Values shared by the main thread (params, state) and the audio thread.
pub struct Shared {
    values: [AtomicU64; 4],
    latency: AtomicU32,
}

impl Shared {
    fn new() -> Self {
        let values = PARAMS.map(|p| AtomicU64::new(p.4.to_bits()));
        Self {
            values,
            latency: AtomicU32::new(0),
        }
    }

    pub fn value(&self, id: u32) -> Option<f64> {
        let i = PARAMS.iter().position(|p| p.0 == id)?;
        Some(f64::from_bits(self.values[i].load(Ordering::Relaxed)))
    }

    pub fn apply(&self, id: u32, v: f64) {
        let (Some(i), Some((min, max, _))) = (PARAMS.iter().position(|p| p.0 == id), range(id))
        else {
            return;
        };
        if !v.is_finite() {
            return;
        }
        let mut v = v.clamp(min, max);
        if id == VOICE {
            v = v.round();
        }
        self.values[i].store(v.to_bits(), Ordering::Relaxed);
    }

    fn handle(&self, input: &InputEvents) {
        for e in input {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() {
                if let Some(id) = p.param_id() {
                    self.apply(id.get(), p.value());
                }
            }
        }
    }

    fn save(&self) -> String {
        let get = |id| self.value(id).unwrap_or_default();
        format!(
            "voice={};amount={};pitch={};output={}",
            get(VOICE),
            get(AMOUNT),
            get(PITCH),
            get(OUTPUT)
        )
    }

    /// Unknown keys are ignored (newer versions may add some).
    fn load(&self, text: &str) -> Result<(), PluginError> {
        for part in text.split(';').filter(|p| !p.is_empty()) {
            let (key, v) = part
                .split_once('=')
                .ok_or(PluginError::Message("bad state"))?;
            let v: f64 = v
                .parse()
                .map_err(|_| PluginError::Message("bad state value"))?;
            match key {
                "voice" => self.apply(VOICE, v),
                "amount" => self.apply(AMOUNT, v),
                "pitch" => self.apply(PITCH, v),
                "output" => self.apply(OUTPUT, v),
                _ => {}
            }
        }
        Ok(())
    }
}

impl<'a> PluginShared<'a> for Shared {}

pub struct MainThread<'a> {
    shared: &'a Shared,
    host: HostMainThreadHandle<'a>,
}

impl<'a> PluginMainThread<'a, Shared> for MainThread<'a> {}

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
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
    voice: Box<VoiceChanger>,
}

impl Processor<'_> {
    fn sync(&mut self) {
        let get = |id| self.shared.value(id).unwrap_or_default();
        self.voice.set_voice(get(VOICE) as usize);
        self.voice.amount = (get(AMOUNT) / 100.0) as f32;
        self.voice.pitch = get(PITCH) as f32;
        self.voice.output_db = get(OUTPUT) as f32;
    }
}

impl<'a> PluginAudioProcessor<'a, Shared, MainThread<'a>> for Processor<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        main_thread: &MainThread<'a>,
        shared: &'a Shared,
        config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let voice = Box::new(VoiceChanger::new(config.sample_rate as f32));
        // The latency depends on the sample rate, known only now; CLAP lets
        // a plugin report it while being activated.
        if shared.latency.swap(voice.latency(), Ordering::Relaxed) != voice.latency() {
            if let Some(latency) = main_thread.host.get_extension::<HostLatency>() {
                latency.changed(&main_thread.host);
            }
        }
        let mut p = Self { shared, voice };
        p.sync();
        Ok(p)
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        self.shared.handle(events.input);
        self.sync();
        let voice = &mut self.voice;
        for mut port in &mut audio {
            let Some(channels) = port.channels()?.into_f32() else {
                continue;
            };
            // Mono: the first channel only.
            if let Some(pair) = channels.into_iter().next() {
                match pair {
                    ChannelPair::InputOnly(_) => {}
                    ChannelPair::OutputOnly(out) => out.fill(0.0),
                    ChannelPair::InputOutput(input, out) => {
                        for (o, i) in out.iter_mut().zip(input) {
                            *o = voice.process(*i);
                        }
                    }
                    ChannelPair::InPlace(buf) => {
                        buf.iter_mut().for_each(|s| *s = voice.process(*s))
                    }
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}

impl PluginAudioProcessorParams for Processor<'_> {
    fn flush(&mut self, input: &InputEvents, _output: &mut OutputEvents) {
        self.shared.handle(input);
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
            channel_count: 1,
            flags: AudioPortFlags::IS_MAIN,
            port_type: Some(AudioPortType::MONO),
            in_place_pair: None,
        });
    }
}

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
            VOICE => {
                let i = (value.round().max(0.0) as usize).min(VOICES.len() - 1);
                writer.write_str(VOICES[i].name)
            }
            AMOUNT => write!(writer, "{value:.0} %"),
            PITCH => write!(writer, "{value:+.1} st"),
            OUTPUT => write!(writer, "{value:+.1} dB"),
            _ => write!(writer, "{value}"),
        }
    }

    fn text_to_value(&self, id: ClapId, text: &CStr) -> Option<f64> {
        let text = text.to_str().ok()?.trim();
        if id.get() == VOICE {
            if let Some(i) = VOICES
                .iter()
                .position(|v| v.name.eq_ignore_ascii_case(text))
            {
                return Some(i as f64);
            }
        }
        let number = text.trim_end_matches(|c: char| c.is_alphabetic() || c == '%' || c == ' ');
        number.parse().ok()
    }

    fn flush(&self, input: &InputEvents, _output: &mut OutputEvents) {
        self.shared.handle(input);
    }
}

impl PluginLatencyImpl for MainThread<'_> {
    fn get(&self) -> u32 {
        self.shared.latency.load(Ordering::Relaxed)
    }
}

impl PluginStateImpl for MainThread<'_> {
    fn save(&self, output: &mut OutputStream) -> Result<(), PluginError> {
        output
            .write_all(self.shared.save().as_bytes())
            .map_err(|_| PluginError::Message("state write"))
    }

    fn load(&self, input: &mut InputStream) -> Result<(), PluginError> {
        let mut text = String::new();
        input
            .read_to_string(&mut text)
            .map_err(|_| PluginError::Message("state read"))?;
        self.shared.load(&text)
    }
}

pub struct Factory {
    descriptor: PluginDescriptor,
}

impl PluginFactoryImpl for Factory {
    fn plugin_count(&self) -> u32 {
        1
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        (index == 0).then_some(&self.descriptor)
    }

    fn create_plugin<'a>(
        &'a self,
        host_info: HostInfo<'a>,
        plugin_id: &CStr,
    ) -> Option<PluginInstance<'a>> {
        if Some(plugin_id) != self.descriptor.id() {
            return None;
        }
        Some(PluginInstance::new::<VoicePlugin>(
            host_info,
            &self.descriptor,
            |_host| Ok(Shared::new()),
            |host, shared| Ok(MainThread { shared, host }),
        ))
    }
}

pub struct VoiceEntry {
    factory: PluginFactoryWrapper<Factory>,
}

impl Entry for VoiceEntry {
    fn new(_bundle_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        use clack_plugin::plugin::features::{AUDIO_EFFECT, MONO, PITCH_SHIFTER};
        Ok(Self {
            factory: PluginFactoryWrapper::new(Factory {
                descriptor: PluginDescriptor::new(PLUGIN_ID, PLUGIN_NAME)
                    .with_vendor("JAMMeeter")
                    .with_url("https://github.com/Blacki73/JamMeeter")
                    .with_version(env!("CARGO_PKG_VERSION"))
                    .with_description("Changes a voice: mouse, dark lord, hell lord, cyborg, sponge, fairground announcer, walkie-talkie, radio.")
                    .with_features([AUDIO_EFFECT, PITCH_SHIFTER, MONO]),
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.factory);
    }
}

clack_export_entry!(VoiceEntry);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_clamped_and_the_voice_is_whole() {
        let s = Shared::new();
        assert_eq!(s.value(VOICE), Some(0.0));
        assert_eq!(s.value(AMOUNT), Some(100.0));
        s.apply(VOICE, 2.6);
        s.apply(AMOUNT, 140.0);
        s.apply(PITCH, -30.0);
        s.apply(OUTPUT, f64::NAN);
        assert_eq!(s.value(VOICE), Some(3.0));
        assert_eq!(s.value(AMOUNT), Some(100.0));
        assert_eq!(s.value(PITCH), Some(-12.0));
        assert_eq!(s.value(OUTPUT), Some(0.0));
        s.apply(VOICE, 99.0);
        assert_eq!(s.value(VOICE), Some((VOICES.len() - 1) as f64));
    }

    #[test]
    fn the_state_round_trips_and_ignores_unknown_keys() {
        let a = Shared::new();
        a.apply(VOICE, 5.0);
        a.apply(AMOUNT, 60.0);
        a.apply(PITCH, 1.5);
        a.apply(OUTPUT, -3.0);
        let b = Shared::new();
        b.load(&format!("{};future=1", a.save())).unwrap();
        for id in [VOICE, AMOUNT, PITCH, OUTPUT] {
            assert_eq!(a.value(id), b.value(id));
        }
        assert!(b.load("voice=x").is_err());
    }
}
