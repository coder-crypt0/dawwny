use dawwny_core::*;
use std::collections::HashSet;

#[test]
fn shelf_is_not_a_generated_matrix_and_every_phrase_is_playable() {
    let bank = studio_catalog();
    let mut roles = HashSet::new();
    let mut active = HashSet::new();
    let mut settings = HashSet::new();
    for info in bank {
        assert!(info.id.starts_with("studio."));
        assert!(active.insert(&info.id));
        assert!(!info.acoustic, "modeled sources are not recordings");
        let p = audition_project(info);
        validate(&p).unwrap();
        assert_eq!(p.length_bars, 2);
        assert_eq!(p.tracks.len(), 1);
        let t = &p.tracks[0];
        assert_eq!(t.instrument, Instrument::Synth);
        assert_eq!(t.patch, sound_preset(&info.id).unwrap().patch);
        assert!(settings.insert(serde_json::to_string(&t.patch).unwrap()));
        let notes = &t.clips[0].notes;
        assert!(notes.len() >= 6 && notes.iter().any(|n| n.velocity != notes[0].velocity));
        roles.insert(info.category.as_str());
    }
    assert_eq!(roles, SOUND_CATEGORIES.iter().copied().collect());
    assert_eq!(active.len(), 38);
    assert_eq!(sound_catalog().len(), bank.len() + 2310);
    for entry in &sound_catalog()[bank.len()..] {
        assert!(!active.contains(&entry.id));
        assert!(sound_preset(&entry.id).is_some());
    }
    validate(&studio_project()).unwrap();
}

#[test]
fn old_settings_need_no_model_or_expression_keys() {
    let patch = sound_preset("amber_keys").unwrap().patch;
    let json = serde_json::to_string(&patch).unwrap();
    for key in ["model", "key_tracking", "velocity_filter", "strike"] {
        assert!(!json.contains(&format!("\"{key}\":")));
    }
    assert_eq!(serde_json::from_str::<SynthPatch>(&json).unwrap(), patch);
    let p = studio_project();
    assert_eq!(
        serde_json::from_slice::<Project>(&serde_json::to_vec(&p).unwrap()).unwrap(),
        p
    );
    for field in ["key_tracking", "velocity_filter", "strike"] {
        let mut changed = serde_json::to_value(&p).unwrap();
        changed["tracks"][0]["patch"]["synth"][field] = 5.into();
        assert!(validate(&serde_json::from_value::<Project>(changed).unwrap()).is_err());
    }
}

#[test]
fn general_midi_tracks_keep_drums_and_approximate_their_families() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("studio.mid");
    for (id, source) in [
        ("studio.felt", VoiceModel::Felt),
        ("studio.upright", VoiceModel::Upright),
        ("studio.brushed", VoiceModel::BrushKit),
        ("studio.tine", VoiceModel::Tine),
        ("studio.nylon", VoiceModel::Nylon),
        ("studio.steel", VoiceModel::Steel),
        ("studio.finger", VoiceModel::FingerBass),
        ("studio.reed", VoiceModel::Reed),
        ("studio.bow", VoiceModel::Bow),
        ("studio.glass", VoiceModel::Glass),
        ("studio.kit", VoiceModel::Kit),
    ] {
        let p = audition_project(studio_catalog().iter().find(|s| s.id == id).unwrap());
        export_midi(&p, &path).unwrap();
        let classic = import_midi(&path).unwrap();
        let new = import_studio_midi(&path).unwrap();
        assert_eq!(
            classic.tracks[0].instrument == Instrument::Drums,
            source.is_kit()
        );
        assert_eq!(new.tracks[0].instrument, Instrument::Synth);
        assert_eq!(new.tracks[0].patch.synth.model, Some(source));
        let pitches = |p: &Project| {
            p.tracks[0].clips[0]
                .notes
                .iter()
                .map(|n| n.pitch)
                .collect::<Vec<_>>()
        };
        assert_eq!(pitches(&new), pitches(&classic));
    }
}
