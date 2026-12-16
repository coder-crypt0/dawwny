//! Versioned musical document shared by the native UI, audio engine, and agents.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
mod commands;
mod factory;
pub use factory::{
    SOUND_CATEGORIES, SoundInfo, audition_project, sound_catalog, sound_preset, starter_preset,
    studio_catalog, studio_project,
};
mod demo;
mod midi;
mod paths;
mod sound;
mod storage;
mod validation;
pub use commands::apply_commands;
pub use demo::demo_project;
pub use midi::{export_midi, import_midi, import_studio_midi};
pub use paths::default_data_directory;
pub use sound::{
    CustomSynth, Effect, EffectSlot, FilterMode, Oscillator, SoundPreset, VoiceModel, Waveform,
    sound_presets,
};
pub use storage::{SessionStore, load_project, new_id, save_project};
pub use validation::validate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub revision: u64,
    pub tempo: f64,
    pub length_bars: u32,
    pub master_gain: f32,
    #[serde(default)]
    pub metronome: MetronomeSettings,
    pub tracks: Vec<Track>,
    pub sections: Vec<Section>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<CycleRange>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct MetronomeSettings {
    pub enabled: bool,
    /// Monitor level, independent of track mute/solo; follows master gain.
    pub gain: f32,
}

impl Default for MetronomeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            gain: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub gain: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub patch: SynthPatch,
    pub clips: Vec<Clip>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Instrument {
    Keys,
    Pad,
    Bass,
    Lead,
    Drums,
    Synth,
    Sampler,
}

/// External SF2 samples stay outside the project and executable.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SampleInstrument {
    pub file: String,
    pub bank: u16,
    /// Zero-based MIDI program, 0–127. Bank 128 is percussion.
    pub program: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SynthPatch {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub cutoff: f32,
    pub reverb: f32,
    pub delay: f32,
    #[serde(default)]
    pub synth: CustomSynth,
    #[serde(default)]
    pub effects: Vec<EffectSlot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<SampleInstrument>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub start: f64,
    pub length: f64,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: String,
    pub pitch: u8,
    pub start: f64,
    pub duration: f64,
    pub velocity: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CycleRange {
    pub start: f64,
    /// Exclusive end in quarter-note beats.
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub name: String,
    pub start_bar: u32,
    pub length_bars: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    SetTempo {
        tempo: f64,
    },
    RenameProject {
        name: String,
    },
    SetLength {
        length_bars: u32,
    },
    SetSections {
        sections: Vec<Section>,
    },
    SetCycleRange {
        range: Option<CycleRange>,
    },
    SetMasterGain {
        gain: f32,
    },
    SetMetronome {
        enabled: bool,
        /// Omit to preserve the current click level.
        gain: Option<f32>,
    },
    AddTrack {
        track: Track,
    },
    RemoveTrack {
        track_id: String,
    },
    /// Load a stock Dawn synth preset onto a track, preserving its notes and mix.
    ApplySoundPreset {
        track_id: String,
        preset_id: String,
    },
    SetSampleInstrument {
        track_id: String,
        sample: SampleInstrument,
    },
    UpdateTrack {
        track_id: String,
        name: Option<String>,
        gain: Option<f32>,
        pan: Option<f32>,
        mute: Option<bool>,
        solo: Option<bool>,
        instrument: Option<Instrument>,
        patch: Option<SynthPatch>,
    },
    AddClip {
        track_id: String,
        clip: Clip,
    },
    RemoveClip {
        track_id: String,
        clip_id: String,
    },
    SetClip {
        track_id: String,
        clip: Clip,
    },
    QuantizeClip {
        track_id: String,
        clip_id: String,
        grid: f64,
    },
    TransposeClip {
        track_id: String,
        clip_id: String,
        semitones: i8,
    },
    AddNotes {
        track_id: String,
        clip_id: String,
        notes: Vec<Note>,
    },
    RemoveNote {
        track_id: String,
        clip_id: String,
        note_id: String,
    },
}

impl Default for SynthPatch {
    fn default() -> Self {
        Self {
            attack: 0.008,
            decay: 0.25,
            sustain: 0.55,
            release: 0.35,
            cutoff: 8000.0,
            reverb: 0.18,
            delay: 0.0,
            synth: CustomSynth::default(),
            effects: Vec::new(),
            sample: None,
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        Self {
            schema_version: 1,
            id: "session".into(),
            name: "Untitled session".into(),
            revision: 0,
            tempo: 92.0,
            length_bars: 16,
            master_gain: 0.7,
            metronome: MetronomeSettings::default(),
            tracks: Vec::new(),
            sections: Vec::new(),
            cycle: None,
        }
    }
}

impl Section {
    pub fn cycle_range(&self) -> CycleRange {
        CycleRange {
            start: self.start_bar as f64 * 4.0,
            end: (self.start_bar as f64 + self.length_bars as f64) * 4.0,
        }
    }
}
