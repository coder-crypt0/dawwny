//! Hand-voiced instruments. Each entry is one complete patch, not a cross product
//! of a waveform, an arbitrary detune and a selection of effects.
use super::{SoundInfo, slot};
use crate::{
    Effect, FilterMode, Instrument, Oscillator, SoundPreset, SynthPatch, VoiceModel, Waveform,
};
use VoiceModel::*;
use Waveform::*;

pub(super) struct Entry {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    tags: &'static str,
    description: &'static str,
    pitch: u8,
    voice: fn() -> Patch,
}
impl Entry {
    pub(super) fn info(&self) -> SoundInfo {
        let patch = (self.voice)().0;
        let model = patch.synth.model;
        SoundInfo {
            id: self.id.into(),
            name: self.name.into(),
            category: self.category.into(),
            family: model.map_or("Dawn", VoiceModel::name).into(),
            tags: std::iter::once("studio")
                .chain(self.tags.split_whitespace())
                .map(str::to_owned)
                .collect(),
            description: self.description.into(),
            audition_pitch: self.pitch,
            engine: if model.is_some() {
                "Dawn · Modeled"
            } else {
                "Dawn · Synth"
            },
            acoustic: false,
        }
    }
}
pub(super) fn preset(id: &str) -> Option<SoundPreset> {
    let entry = ENTRIES.iter().find(|e| e.id == id)?;
    Some(SoundPreset {
        id: entry.id.into(),
        name: entry.name.into(),
        description: entry.description.into(),
        patch: (entry.voice)().0,
    })
}
/// New tracks only. Existing documents still select the original renderers by enum.
pub fn starter_preset(role: Instrument) -> Option<SoundPreset> {
    preset(match role {
        Instrument::Keys => "studio.felt",
        Instrument::Pad => "studio.hush",
        Instrument::Bass => "studio.finger",
        Instrument::Lead => "studio.solo",
        Instrument::Drums => "studio.kit",
        Instrument::Synth => "studio.poly",
        Instrument::Sampler => return None,
    })
}

struct Patch(SynthPatch);
fn synth(waveform: Waveform, level: f32, cutoff: f32, adsr: [f32; 4]) -> Patch {
    let [attack, decay, sustain, release] = adsr;
    let mut p = SynthPatch {
        attack,
        decay,
        sustain,
        release,
        cutoff,
        reverb: 0.0,
        delay: 0.0,
        ..Default::default()
    };
    let s = &mut p.synth;
    s.osc1 = Oscillator {
        waveform,
        level,
        ..Default::default()
    };
    s.osc2 = Oscillator {
        waveform: Sine,
        level: 0.0,
        ..Default::default()
    };
    s.sub_level = 0.0;
    s.filter_env = 0.0;
    s.resonance = 0.06;
    Patch(p)
}
fn model(source: VoiceModel, level: f32, cutoff: f32, adsr: [f32; 4]) -> Patch {
    let mut p = synth(Sine, level, cutoff, adsr);
    p.0.synth.model = Some(source);
    p
}
impl Patch {
    fn layer(mut self, waveform: Waveform, level: f32, semitones: i32, detune_cents: f32) -> Self {
        self.0.synth.osc2 = Oscillator {
            waveform,
            level,
            semitones,
            detune_cents,
            pulse_width: 0.5,
        };
        self
    }
    fn touch(mut self, key: f32, velocity: f32, strike: f32) -> Self {
        self.0.synth.key_tracking = key;
        self.0.synth.velocity_filter = velocity;
        self.0.synth.strike = strike;
        self
    }
    fn filter(mut self, env: f32, resonance: f32) -> Self {
        self.0.synth.filter_env = env;
        self.0.synth.resonance = resonance;
        self
    }
    fn mode(mut self, mode: FilterMode) -> Self {
        self.0.synth.filter_mode = mode;
        self
    }
    fn width(mut self, width: f32) -> Self {
        self.0.synth.osc1.pulse_width = width;
        self
    }
    fn noise(mut self, level: f32) -> Self {
        self.0.synth.noise_level = level;
        self
    }
    fn motion(mut self, hz: f32, filter: f32, pitch: f32) -> Self {
        let s = &mut self.0.synth;
        s.lfo_rate = hz;
        s.lfo_filter = filter;
        s.lfo_pitch = pitch;
        self
    }
    fn fx(mut self, effect: Effect) -> Self {
        self.0.effects.push(slot(effect));
        self
    }
    fn room(self, size: f32, decay: f32, damping: f32, mix: f32) -> Self {
        self.fx(Effect::Reverb {
            size,
            decay,
            damping,
            mix,
        })
    }
    fn tape(self, beats: f32, feedback: f32, mix: f32) -> Self {
        self.fx(Effect::Echo {
            beats,
            feedback,
            damping: 0.58,
            ping_pong: true,
            mix,
        })
    }
    fn drift(self, rate: f32, depth: f32, mix: f32) -> Self {
        self.fx(Effect::Chorus { rate, depth, mix })
    }
    fn warm(self, drive: f32, tone: f32, mix: f32) -> Self {
        self.fx(Effect::Drive { drive, tone, mix })
    }
}
macro_rules! entry {
    ($id:literal, $name:literal, $category:literal, $pitch:literal, $tags:literal, $description:literal, $patch:expr) => {
        Entry {
            id: concat!("studio.", $id),
            name: $name,
            category: $category,
            pitch: $pitch,
            tags: $tags,
            description: $description,
            voice: || $patch,
        }
    };
}
// Each source is auditioned in its useful register. Pitched layers use unison,
// octaves, or the near-pure third harmonic (19 semitones + 1.955 cents).
pub(super) const ENTRIES: &[Entry] = &[
    entry!(
        "felt",
        "Felt piano",
        "Keys",
        60,
        "piano soft hammer intimate",
        "Soft hammers, close strings. Dig in to bring out the upper partials.",
        model(Felt, 0.95, 4650.0, [0.0054, 1.04, 0.78, 0.385])
            .touch(0.34, 1.35, 0.38)
            .room(0.28, 1.25, 0.61, 0.115)
    ),
    entry!(
        "nylon",
        "Nylon fingerstyle",
        "Pluck",
        57,
        "guitar nylon fingerstyle warm",
        "A rounded finger attack with a short, woody body. Try broken chords.",
        model(Nylon, 0.96, 5200.0, [0.002, 0.96, 0.73, 0.17])
            .touch(0.45, 1.2, 0.62)
            .room(0.18, 0.8, 0.58, 0.09)
    ),
    entry!(
        "finger",
        "Finger bass",
        "Bass",
        36,
        "bass guitar finger electric dry",
        "String noise on the front edge, then a steady low fundamental. No stereo processing.",
        model(FingerBass, 0.96, 3100.0, [0.002, 0.7, 0.82, 0.105])
            .touch(0.36, 1.15, 0.7)
            .warm(1.32, 4600.0, 0.13)
    ),
    entry!(
        "tine",
        "Tine electric",
        "Keys",
        60,
        "electric piano ep keys tine soul",
        "A narrow tine strike over a round sustain. Hard notes get a little bite.",
        model(Tine, 0.9, 7100.0, [0.0025, 0.84, 0.73, 0.33])
            .touch(0.22, 1.5, 0.42)
            .warm(1.72, 6400.0, 0.12)
            .drift(0.23, 0.26, 0.1)
    ),
    entry!(
        "kit",
        "Pocket kit",
        "Percussive",
        36,
        "drums kick snare hats crisp kit clap",
        "Kick 36, snare 38, clap 39. Play 42 and 46 for closed and open hats.",
        model(Kit, 1.0, 15900.0, [0.001, 0.15, 0.95, 0.48])
            .touch(0.0, 0.48, 0.08)
            .warm(1.34, 12800.0, 0.13)
    ),
    entry!(
        "steel",
        "Steel six",
        "Pluck",
        57,
        "guitar steel acoustic picked",
        "Picked steel strings, a bright attack and a longer ring than Nylon.",
        model(Steel, 0.92, 7600.0, [0.0015, 1.2, 0.77, 0.26])
            .touch(0.31, 1.42, 0.64)
            .room(0.35, 1.13, 0.48, 0.14)
    ),
    entry!(
        "hush",
        "Hush",
        "Pad",
        53,
        "warm sustained analog dark chords",
        "A low triangle and a quiet upper saw. The slow filter bloom leaves space for a vocal.",
        synth(Triangle, 0.55, 1050.0, [0.46, 1.3, 0.76, 1.7])
            .layer(Saw, 0.22, 12, 2.1)
            .touch(0.53, 1.2, 0.0)
            .filter(0.84, 0.18)
            .motion(0.16, 0.28, 0.0)
            .drift(0.19, 0.39, 0.14)
            .room(0.72, 2.8, 0.6, 0.2)
    ),
    entry!(
        "glass",
        "Struck glass",
        "Bell",
        69,
        "mallet celesta glass clear",
        "A clear pitch beneath a short, inharmonic shimmer. Let the last note hang.",
        model(Glass, 0.91, 5600.0, [0.0033, 1.23, 0.52, 0.58])
            .touch(0.11, 1.04, 0.07)
            .room(0.43, 1.85, 0.54, 0.16)
    ),
    entry!(
        "reed",
        "Single reed",
        "Lead",
        62,
        "woodwind clarinet breath solo",
        "Breath grows into a hollow reed tone. Stronger notes open the filter.",
        model(Reed, 0.87, 4100.0, [0.037, 0.18, 0.91, 0.135])
            .touch(0.56, 1.7, 0.35)
            .room(0.32, 1.12, 0.64, 0.105)
    ),
    entry!(
        "bow",
        "Chamber bow",
        "Strings",
        55,
        "ensemble bowed violin viola strings sustained",
        "A measured bow attack, voiced for close harmonies in the middle register.",
        model(Bow, 0.86, 5900.0, [0.098, 0.26, 0.86, 0.32])
            .touch(0.46, 1.5, 0.2)
            .room(0.55, 1.9, 0.5, 0.16)
    ),
    entry!(
        "sub",
        "Mono sub",
        "Bass",
        36,
        "sub sine clean low bass dry",
        "A centered sine with a quiet octave for small speakers. No chorus, no detune.",
        synth(Sine, 0.76, 750.0, [0.006, 0.18, 0.83, 0.07])
            .layer(Sine, 0.1, 12, 0.0)
            .touch(0.76, 0.6, 0.34)
            .warm(1.8, 1800.0, 0.18)
    ),
    entry!(
        "solo",
        "Ribbon lead",
        "Lead",
        65,
        "synth velvet solo singing lead",
        "Rounded triangle with a quiet octave. A restrained vibrato helps long notes sing.",
        synth(Triangle, 0.67, 1900.0, [0.018, 0.29, 0.76, 0.19])
            .layer(Sine, 0.14, 12, 0.0)
            .touch(0.71, 1.7, 0.46)
            .motion(4.75, 0.1, 0.036)
            .tape(0.75, 0.23, 0.12)
            .room(0.32, 1.1, 0.6, 0.08)
    ),
    entry!(
        "poly",
        "Open circuit",
        "Keys",
        60,
        "analog poly synth chords bright",
        "Saw and pulse in unison. A quick filter accent gives short chords definition.",
        synth(Saw, 0.52, 1565.0, [0.009, 0.38, 0.52, 0.24])
            .layer(Pulse, 0.17, 0, 2.4)
            .touch(0.59, 1.32, 0.67)
            .filter(0.61, 0.19)
            .drift(0.25, 0.27, 0.13)
    ),
    entry!(
        "upright",
        "Parlour upright",
        "Keys",
        60,
        "piano saloon bright clear hammer",
        "A brighter piano with an upper string and a little room around it.",
        model(Upright, 0.88, 7600.0, [0.0023, 0.72, 0.48, 0.19])
            .layer(Sine, 0.072, 12, 1.1)
            .touch(0.47, 0.9, 0.63)
            .fx(Effect::Equalizer {
                low_db: -1.8,
                mid_db: 1.6,
                high_db: 1.2
            })
            .room(0.34, 1.36, 0.38, 0.13)
    ),
    entry!(
        "mute",
        "Palm mute",
        "Pluck",
        52,
        "guitar muted tight pop staccato",
        "Short, damped steel-string strokes. Leave a gap between hits.",
        model(Steel, 1.0, 2150.0, [0.0017, 0.165, 0.025, 0.077])
            .touch(0.52, 1.8, 1.5)
            .filter(-0.3, 0.15)
            .warm(1.46, 3800.0, 0.17)
    ),
    entry!(
        "pluck",
        "Dotted wire",
        "Pluck",
        64,
        "synth dancing arpeggio echo",
        "A tuned pulse and sine with a dotted-eighth answer across the stereo field.",
        synth(Pulse, 0.30, 980.0, [0.0038, 0.34, 0.028, 0.16])
            .width(0.43)
            .layer(Sine, 0.31, 0, 0.0)
            .touch(0.57, 1.25, 0.85)
            .filter(0.76, 0.19)
            .tape(0.75, 0.29, 0.2)
    ),
    entry!(
        "bass-snap",
        "Rubber bass",
        "Bass",
        36,
        "synth rubber funk staccato mono",
        "An octave pulse snaps shut over a firm triangle fundamental.",
        synth(Triangle, 0.65, 685.0, [0.002, 0.19, 0.43, 0.08])
            .layer(Pulse, 0.15, 12, 0.0)
            .touch(0.58, 2.0, 2.4)
            .filter(0.5, 0.42)
            .warm(1.68, 2900.0, 0.24)
    ),
    entry!(
        "bass-pick",
        "Picked bass",
        "Bass",
        36,
        "picked electric rock bass attack",
        "A brighter upper layer traces the pick without detuning the low end.",
        model(FingerBass, 0.92, 4400.0, [0.0015, 0.28, 0.57, 0.075])
            .layer(Triangle, 0.058, 12, 0.0)
            .touch(0.62, 1.4, 0.8)
            .filter(0.38, 0.18)
            .warm(1.93, 2900.0, 0.235)
    ),
    entry!(
        "horn",
        "Muted horn",
        "Brass",
        55,
        "soft brass muted mellow",
        "A compact pulse blends with a sine as the filter opens. Good in short answers.",
        synth(Pulse, 0.195, 930.0, [0.085, 0.29, 0.67, 0.185])
            .width(0.38)
            .layer(Sine, 0.38, 0, 0.0)
            .touch(0.8, 1.75, 0.14)
            .filter(1.03, 0.14)
            .motion(4.74, 0.038, 0.021)
            .room(0.24, 0.86, 0.62, 0.09)
    ),
    entry!(
        "brass",
        "Section swell",
        "Brass",
        53,
        "cinematic horns layered brass",
        "A bowed edge under a brass-like saw swell. Use slow, separated chords.",
        model(Bow, 0.76, 1490.0, [0.21, 0.33, 0.76, 0.29])
            .layer(Saw, 0.31, 0, -1.65)
            .touch(0.85, 2.24, 0.0)
            .filter(1.26, 0.21)
            .room(0.64, 1.85, 0.61, 0.16)
    ),
    entry!(
        "organ",
        "Two drawbars",
        "Organ",
        60,
        "sine church organ clean sustained",
        "Two stable drawbars, a fundamental and its third harmonic, with a light room.",
        synth(Sine, 0.49, 5800.0, [0.006, 0.08, 0.92, 0.078])
            .layer(Sine, 0.21, 19, 1.955)
            .touch(0.58, 0.76, 0.65)
            .room(0.42, 1.48, 0.45, 0.12)
    ),
    entry!(
        "rotor",
        "Rotary organ",
        "Organ",
        60,
        "rotary electric organ gospel",
        "A bright octave and a slow rotary shimmer. The fundamental stays still.",
        synth(Triangle, 0.48, 2300.0, [0.008, 0.13, 0.88, 0.095])
            .layer(Sine, 0.23, 12, 0.0)
            .touch(0.46, 0.9, 0.48)
            .motion(0.92, 0.48, 0.0)
            .warm(1.74, 4900.0, 0.18)
            .drift(1.06, 0.41, 0.2)
    ),
    entry!(
        "bridge",
        "Bridge solo",
        "Lead",
        60,
        "guitar electric lead tape picked",
        "Picked string into a warm amplifier, with a short echo behind the note.",
        model(Steel, 0.71, 3450.0, [0.003, 1.34, 0.75, 0.24])
            .layer(Triangle, 0.15, 0, 0.0)
            .touch(0.62, 1.64, 0.9)
            .warm(2.8, 3250.0, 0.27)
            .tape(0.5, 0.24, 0.115)
    ),
    entry!(
        "cello",
        "Low bow",
        "Strings",
        43,
        "cello bass strings bowed solo",
        "A low bowed voice with a restrained octave and a dry middle register.",
        model(Bow, 0.91, 3500.0, [0.067, 0.27, 0.82, 0.21])
            .layer(Sine, 0.09, 12, 0.0)
            .touch(0.44, 1.5, 0.34)
            .fx(Effect::Equalizer {
                low_db: 1.0,
                mid_db: -0.8,
                high_db: -1.4
            })
            .room(0.32, 1.2, 0.66, 0.095)
    ),
    entry!(
        "pizz",
        "Pizzicato",
        "Strings",
        55,
        "pizzicato plucked strings staccato",
        "A dry pluck, gently reinforced by the octave. Let repeated notes bounce.",
        model(Nylon, 0.86, 2700.0, [0.0024, 0.28, 0.065, 0.115])
            .layer(Sine, 0.11, 12, 0.0)
            .touch(0.65, 1.4, 1.65)
            .room(0.38, 0.92, 0.45, 0.14)
    ),
    entry!(
        "brushed",
        "Damped kit",
        "Percussive",
        38,
        "drums hats snare kit brush muted dry",
        "A brush sweep, damped shells and a soft top end for a close groove.",
        model(BrushKit, 0.98, 8300.0, [0.002, 0.29, 0.55, 0.32])
            .touch(0.0, 0.9, 0.32)
            .fx(Effect::Equalizer {
                low_db: -0.5,
                mid_db: 0.7,
                high_db: -1.5
            })
    ),
    entry!(
        "room-kit",
        "Live room kit",
        "Percussive",
        42,
        "drums hats clap live kit room",
        "Wide overhead reflections around a dry centre. Try ghost snares between backbeats.",
        model(Kit, 0.98, 14800.0, [0.001, 0.26, 0.88, 0.73])
            .touch(0.0, 0.72, 0.21)
            .room(0.4, 0.88, 0.49, 0.19)
    ),
    entry!(
        "music-box",
        "Music box",
        "Bell",
        72,
        "celesta toy chime short mallet",
        "A quick tine and an octave chime, deliberately small and close.",
        model(Tine, 0.84, 2750.0, [0.0057, 0.39, 0.039, 0.22])
            .layer(Sine, 0.145, 12, 0.0)
            .touch(0.13, 0.78, 0.21)
            .room(0.22, 0.96, 0.53, 0.12)
    ),
    entry!(
        "bell",
        "Distant bell",
        "Bell",
        64,
        "carillon bell echo ambient",
        "A glass strike opens into a slowly decaying stereo answer.",
        model(Glass, 0.82, 4030.0, [0.009, 1.6, 0.29, 1.25])
            .layer(Sine, 0.077, 19, 1.955)
            .touch(0.19, 1.47, 0.13)
            .tape(1.5, 0.26, 0.15)
            .room(0.79, 3.65, 0.55, 0.21)
    ),
    entry!(
        "choir",
        "Reed choir",
        "Pad",
        55,
        "woodwind organ choir airy sustained",
        "Breath and an octave sine fade up together. Leave long spaces between changes.",
        model(Reed, 0.64, 2600.0, [0.42, 0.77, 0.78, 0.93])
            .layer(Sine, 0.15, 12, 0.0)
            .touch(0.6, 1.1, 0.0)
            .motion(0.13, 0.2, 0.0)
            .drift(0.31, 0.29, 0.16)
            .room(0.68, 2.6, 0.6, 0.18)
    ),
    entry!(
        "grain",
        "Held light",
        "Pad",
        57,
        "synth analog warm bright layered",
        "Two lightly spread saws behind a dark, slowly opening filter.",
        synth(Saw, 0.39, 870.0, [0.23, 1.15, 0.77, 1.18])
            .layer(Saw, 0.28, 0, -3.15)
            .touch(0.74, 1.36, 0.0)
            .filter(1.04, 0.19)
            .motion(0.22, 0.43, 0.0)
            .room(0.64, 2.6, 0.59, 0.22)
    ),
    entry!(
        "pendulum",
        "Pendulum",
        "Motion",
        55,
        "rhythm pulse movement filter animated",
        "Hold a low chord. A two-hertz sweep brings its upper harmonics in and out.",
        synth(Pulse, 0.37, 1080.0, [0.032, 0.42, 0.74, 0.55])
            .width(0.27)
            .layer(Triangle, 0.18, 0, 0.0)
            .touch(0.71, 1.48, 0.6)
            .filter(0.22, 0.31)
            .motion(2.0, 1.36, 0.0)
            .tape(0.75, 0.2, 0.095)
    ),
    entry!(
        "skip",
        "Skipping stones",
        "Motion",
        60,
        "mallet repeating echo syncopated",
        "A quiet second stroke answers each pluck. Try a sparse offbeat line.",
        model(Nylon, 0.86, 4700.0, [0.003, 0.46, 0.11, 0.27])
            .layer(Sine, 0.14, 19, 1.955)
            .touch(0.59, 1.6, 0.86)
            .tape(0.75, 0.44, 0.25)
            .room(0.3, 1.36, 0.54, 0.12)
    ),
    entry!(
        "stack",
        "Sevenfold",
        "Lead",
        62,
        "edm pop supersaw stack drop lead unison",
        "Seven saws around a firm centre. A short filter attack softens into the held note.",
        synth(Supersaw, 0.75, 2100.0, [0.011, 0.33, 0.76, 0.135])
            .layer(Sine, 0.20, 0, 0.0)
            .touch(0.38, 1.1, 0.38)
            .filter(0.45, 0.11)
            .drift(0.35, 0.32, 0.145)
            .tape(0.75, 0.23, 0.095)
            .room(0.46, 1.15, 0.53, 0.11)
    ),
    entry!(
        "arc",
        "Wide arc",
        "Pad",
        53,
        "edm pop supersaw stack drop chords pad unison",
        "A slow-opening saw stack with a warm centre. Leave the low octave to the bass.",
        synth(Supersaw, 0.83, 1390.0, [0.145, 0.85, 0.78, 0.64])
            .layer(Triangle, 0.16, 12, 0.0)
            .touch(0.56, 1.26, 0.0)
            .filter(0.84, 0.09)
            .motion(0.16, 0.25, 0.0)
            .drift(0.31, 0.52, 0.23)
            .room(0.76, 2.44, 0.52, 0.2)
    ),
    entry!(
        "paper",
        "Paper air",
        "Texture",
        62,
        "noise bandpass breath airy ambient",
        "A thin band of noise moves around a pitched reed. Place it behind the melody.",
        model(Reed, 0.92, 810.0, [0.23, 0.61, 0.81, 1.06])
            .noise(0.125)
            .touch(0.86, 1.06, 0.0)
            .filter(0.32, 0.36)
            .mode(FilterMode::BandPass)
            .motion(0.19, 0.62, 0.0)
            .room(0.71, 3.1, 0.54, 0.19)
    ),
    entry!(
        "bloom",
        "Reverse bloom",
        "Texture",
        57,
        "slow soft reverse swell glass",
        "The swell hides the glass attack, exposing a soft octave as it fades.",
        model(Glass, 0.92, 5800.0, [0.54, 1.04, 0.31, 1.28])
            .layer(Triangle, 0.32, 12, 0.0)
            .touch(0.43, 1.44, 0.0)
            .drift(0.28, 0.34, 0.17)
            .room(0.84, 3.54, 0.57, 0.24)
    ),
    entry!(
        "horizon",
        "Low horizon",
        "Texture",
        50,
        "cinematic dark suspense drone strings",
        "Low bowed harmonics drift above a quiet saw. Hold open intervals for a dark bed.",
        model(Bow, 0.72, 950.0, [0.67, 1.32, 0.8, 1.59])
            .layer(Saw, 0.18, 12, -1.1)
            .noise(0.012)
            .touch(0.52, 1.2, 0.0)
            .filter(0.66, 0.24)
            .motion(0.082, 0.81, 0.0)
            .room(0.78, 3.43, 0.7, 0.21)
    ),
];
