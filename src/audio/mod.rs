pub mod playback;
pub mod waveform;

pub use playback::PlaybackSystem;
pub use waveform::generate_waveform;

use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

#[derive(Serialize, Deserialize)]
pub struct Cue {
    pub id: usize,
    pub name: String,
    pub note: String,
    pub path: PathBuf,
    #[serde(skip)]
    pub waveform: Option<WaveformData>,
    #[serde(skip)]
    pub loading_waveform: bool,
    #[serde(skip)]
    pub duration: Duration,
    #[serde(skip)]
    pub playhead_pos: Duration,
    #[serde(skip)]
    pub resume_after_seek: bool,
    #[serde(skip)]
    pub playhead_active: bool,
    pub start: Duration,
    pub end: Option<Duration>,
    pub volume: f32,
    pub loop_count: u32,
    pub infinite_loop: bool,
    #[serde(default)]
    pub gain_db: f32,
}

#[derive(Serialize, Deserialize)]
pub struct CueGroup {
    pub id: usize,
    pub name: String,
    pub note: String,
    pub cues: Vec<Cue>,
    #[serde(skip)]
    pub collapsed: bool,
}

#[derive(Serialize, Deserialize)]
pub enum CueEntry {
    Single(Cue),
    Group(CueGroup),
}

impl CueEntry {
    /// Returns the entry's id (cue id or group id).
    pub fn entry_id(&self) -> usize {
        match self {
            CueEntry::Single(cue) => cue.id,
            CueEntry::Group(group) => group.id,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WaveformData {
    pub channels: u16,
    pub data: Vec<Vec<f32>>,
    pub duration: Duration,
}
