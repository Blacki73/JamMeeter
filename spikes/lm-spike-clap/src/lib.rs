//! Phase-0-Test-CLAP-Plugin: Stereo-Verstärkung.
//!
//! Parameter 0 = Verstärkung (linear, Standard 1.0), gesetzt über `ParamValueEvent`.
//! Genug, um mit `clack-host` Laden, Aktivieren, Verarbeiten und Parameter-Events
//! zu prüfen, ohne von installierten CLAP-Plugins abzuhängen.

use clack_plugin::events::event_types::ParamValueEvent;
use clack_plugin::prelude::*;

pub const PLUGIN_ID: &str = "de.linuxmeeter.spike.gain";
pub const PARAM_GAIN: u32 = 0;

pub struct SpikeGain;

impl Plugin for SpikeGain {
    type AudioProcessor<'a> = SpikeGainProcessor;
    type Shared<'a> = ();
    type MainThread<'a> = ();
}

impl DefaultPluginFactory for SpikeGain {
    fn get_descriptor() -> PluginDescriptor {
        PluginDescriptor::new(PLUGIN_ID, "LinuxMeeter Spike Gain")
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<Self::Shared<'_>, PluginError> {
        Ok(())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        _shared: &'a Self::Shared<'a>,
    ) -> Result<Self::MainThread<'a>, PluginError> {
        Ok(())
    }
}

pub struct SpikeGainProcessor {
    gain: f32,
}

impl<'a> PluginAudioProcessor<'a, (), ()> for SpikeGainProcessor {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &(),
        _shared: &'a (),
        _audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        Ok(Self { gain: 1.0 })
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        // Vereinfachung für den Spike: Events gelten ab Blockanfang (nicht sample-genau).
        for event in events.input {
            if let Some(ev) = event.as_event::<ParamValueEvent>() {
                if ev.param_id().map(|id| id.get()) == Some(PARAM_GAIN) {
                    self.gain = ev.value() as f32;
                }
            }
        }

        let gain = self.gain;
        for mut port_pair in &mut audio {
            let Some(channel_pairs) = port_pair.channels()?.into_f32() else {
                continue;
            };
            for channel_pair in channel_pairs {
                match channel_pair {
                    ChannelPair::InputOnly(_) => {}
                    ChannelPair::OutputOnly(buf) => buf.fill(0.0),
                    ChannelPair::InputOutput(input, output) => {
                        for (i, o) in input.iter().zip(output) {
                            *o = i * gain;
                        }
                    }
                    ChannelPair::InPlace(buf) => {
                        for s in buf {
                            *s *= gain;
                        }
                    }
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}

clack_export_entry!(SinglePluginEntry<SpikeGain>);
