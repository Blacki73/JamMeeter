//! Single-node engine (`LM_ENGINE=mixer`): one `pw_filter` node `lm.engine`
//! does all mixing; virtual strips and B buses are `support.null-audio-sink`
//! adapters. See docs/PlanEngineEinzelnode.md.

pub mod dsp;
pub mod fx;
pub mod node;
pub mod spectrum;
