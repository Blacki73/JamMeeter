#[derive(Debug, Clone)]
pub struct StripState {
    pub id: u32,
    pub label: String,
    pub gain_db: f32,
    pub mute: bool,
    pub solo: bool,
}

impl StripState {
    pub fn new(id: u32, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            gain_db: 0.0,
            mute: false,
            solo: false,
        }
    }
}
