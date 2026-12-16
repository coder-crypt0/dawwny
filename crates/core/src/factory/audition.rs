//! Short, reproducible audition phrases in the part of the keyboard each
//! instrument is designed for. Preview never borrows or edits a user clip.
use crate::{
    Clip, Instrument, Note, Project, SoundInfo, Track, VoiceModel, demo_project, sound_preset,
};

/// A re-voicing, not a migration. Never called on an existing session.
pub fn studio_project() -> Project {
    let mut p = demo_project();
    let parts = [
        ("studio.felt", "Felt piano", 0.59),
        ("studio.hush", "Hush", 0.26),
        ("studio.finger", "Finger bass", 0.63),
        ("studio.kit", "Pocket kit", 0.73),
        ("studio.brushed", "Damped hats", 0.49),
        ("studio.nylon", "Nylon answer", 0.52),
    ];
    for (track, (id, name, gain)) in p.tracks.iter_mut().zip(parts) {
        track.patch = sound_preset(id).expect("Studio starter preset").patch;
        track.name = name.into();
        track.instrument = Instrument::Synth;
        track.gain = gain;
    }
    p
}

/// Build an isolated two-bar performance. The caller supplies a catalog entry.
pub fn audition_project(info: &SoundInfo) -> Project {
    let preset = sound_preset(&info.id).expect("Catalog preset exists");
    let mut notes = vec![];
    let mut add = |pitch, start, duration, velocity| {
        notes.push(Note {
            id: format!("preview-note-{}", notes.len()),
            pitch,
            start,
            duration,
            velocity,
        });
    };
    // Entry pitches are roots, not pitch shifts written into the sound.
    let p = info.audition_pitch;
    let mut gain = 0.7;
    if preset.patch.synth.model.is_some_and(VoiceModel::is_kit) {
        for beat in 0..8 {
            let t = beat as f64;
            add(42, t, 0.12, 0.62);
            add(
                if beat == 3 || beat == 7 { 46 } else { 42 },
                t + 0.53,
                0.18,
                0.4,
            );
            if beat % 2 == 1 {
                if beat == 7 && preset.patch.synth.model == Some(VoiceModel::BrushKit) {
                    add(40, t + 0.015, 0.55, 0.84);
                } else {
                    add(38, t + 0.015, 0.19, 0.78);
                }
            }
        }
        for (t, v) in [
            (0.0, 0.91),
            (1.76, 0.52),
            (2.5, 0.79),
            (4.0, 0.87),
            (4.77, 0.61),
            (6.5, 0.8),
        ] {
            add(36, t, 0.26, v);
        }
        add(38, 3.72, 0.11, 0.27);
        add(39, 5.02, 0.12, 0.69);
        add(37, 7.75, 0.12, 0.52);
    } else {
        match info.category.as_str() {
            "Bass" => {
                for (offset, t, length, v) in [
                    (0, 0.0, 1.22, 0.85),
                    (0, 1.52, 0.24, 0.42),
                    (7, 2.0, 0.39, 0.68),
                    (12, 2.78, 0.57, 0.74),
                    (10, 3.56, 0.32, 0.52),
                    (5, 4.0, 1.24, 0.81),
                    (7, 5.53, 0.34, 0.57),
                    (0, 6.0, 1.43, 0.83),
                ] {
                    add(p + offset, t, length, v);
                }
            }
            "Percussive" => {
                for (t, v) in [
                    (0.0, 0.7),
                    (0.53, 0.39),
                    (1.0, 0.84),
                    (1.76, 0.48),
                    (2.5, 0.83),
                    (3.0, 0.71),
                    (4.0, 0.95),
                    (4.53, 0.57),
                    (5.0, 0.9),
                    (6.0, 0.74),
                    (6.53, 0.43),
                    (7.0, 0.8),
                ] {
                    add(p, t, 0.2, v);
                }
            }
            "Pad" | "Texture" | "Strings" | "Motion"
                if info.id != "studio.pizz" && info.id != "studio.skip" =>
            {
                gain = 0.54;
                for (t, intervals) in [(0.0, [0, 7, 10]), (4.0, [3, 7, 12])] {
                    for (i, offset) in intervals.into_iter().enumerate() {
                        add(
                            p + offset,
                            t + 0.022 * i as f64,
                            3.45,
                            0.65 - i as f32 * 0.06,
                        );
                    }
                }
            }
            "Keys" | "Organ" | "Brass" => {
                gain = 0.58;
                for (t, chord, length, intensity) in [
                    (0.0, [0, 3, 7, 10], 1.4, 0.72),
                    (1.78, [0, 3, 7, 10], 0.79, 0.45),
                    (3.04, [0, 2, 7, 10], 0.65, 0.64),
                    (4.0, [3, 7, 10, 14], 1.55, 0.77),
                    (6.52, [0, 3, 7, 10], 1.06, 0.57),
                ] {
                    for (i, offset) in chord.into_iter().enumerate() {
                        add(
                            p + offset,
                            t + 0.018 * i as f64,
                            length,
                            intensity - i as f32 * 0.038,
                        );
                    }
                }
            }
            "Pluck" | "Motion" | "Strings" => {
                for (offset, t, length, v) in [
                    (0, 0.0, 1.85, 0.8),
                    (7, 0.52, 0.85, 0.58),
                    (10, 1.01, 0.81, 0.73),
                    (14, 1.54, 0.43, 0.56),
                    (12, 2.01, 1.25, 0.84),
                    (7, 2.78, 0.55, 0.48),
                    (3, 3.46, 0.44, 0.64),
                    (5, 4.0, 1.73, 0.72),
                    (12, 4.54, 0.83, 0.52),
                    (15, 5.01, 0.69, 0.76),
                    (14, 5.56, 0.36, 0.44),
                    (7, 6.0, 0.45, 0.61),
                    (0, 6.55, 1.13, 0.78),
                ] {
                    add(p + offset, t, length, v);
                }
            }
            _ => {
                for (offset, t, length, v) in [
                    (0, 0.0, 0.85, 0.5),
                    (0, 1.05, 0.43, 0.85),
                    (3, 1.55, 0.34, 0.63),
                    (7, 2.0, 1.33, 0.76),
                    (10, 3.53, 0.33, 0.48),
                    (12, 4.0, 0.9, 0.82),
                    (10, 5.02, 0.43, 0.55),
                    (7, 5.53, 0.36, 0.61),
                    (3, 6.0, 0.43, 0.58),
                    (0, 6.56, 1.05, 0.7),
                ] {
                    add(p + offset, t, length, v);
                }
            }
        }
    }
    // Fixed, audition-only trims from integrated loudness measurements on the
    // rendered phrases. No compression, look-ahead or edits to the user's mix.
    let trim_db = match info.id.as_str() {
        "studio.felt" | "studio.bridge" => -1.25,
        "studio.upright" => -1.0,
        "studio.bass-pick" => -1.75,
        "studio.stack" => 4.25,
        "studio.arc" => 5.0,
        "studio.organ" | "studio.sub" | "studio.tine" | "studio.finger" => -1.5,
        "studio.nylon" | "studio.horn" => -1.0,
        "studio.bow" => 1.0,
        "studio.mute" => 3.0,
        "studio.music-box" | "studio.pendulum" | "studio.cello" | "studio.glass"
        | "studio.poly" | "studio.solo" => 1.5,
        "studio.kit" | "studio.pizz" | "studio.pluck" => 2.5,
        "studio.bass-snap" | "studio.bell" | "studio.skip" => 3.5,
        "studio.hush" | "studio.horizon" | "studio.grain" | "studio.brushed"
        | "studio.room-kit" | "studio.choir" | "studio.brass" => 4.5,
        "studio.paper" | "studio.bloom" => 6.0,
        _ => 0.0,
    };
    // Divide the gain between track and master so neither control exceeds unity.
    let trim = 10.0_f32.powf(trim_db / 40.0);
    gain *= trim;
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    Project {
        name: format!("Preview {}", info.name),
        tempo: 112.0,
        length_bars: 2,
        master_gain: 0.68 * trim,
        tracks: vec![Track {
            id: "preview-track".into(),
            name: preset.name,
            color: [145, 172, 215],
            instrument: Instrument::Synth,
            gain,
            pan: 0.0,
            mute: false,
            solo: false,
            patch: preset.patch,
            clips: vec![Clip {
                id: "preview-clip".into(),
                name: "Audition".into(),
                start: 0.0,
                length: 8.0,
                notes,
            }],
        }],
        ..Default::default()
    }
}
