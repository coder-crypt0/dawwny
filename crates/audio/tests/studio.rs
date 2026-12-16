use dawwny_audio::{LiveEvent, Renderer, compile};
use dawwny_core::*;

fn test_project(id: &str) -> Project {
    let mut project = audition_project(studio_catalog().iter().find(|s| s.id == id).unwrap());
    project.tracks[0].patch.effects.clear();
    project.tracks[0].clips.clear();
    project
}
fn on(r: &mut Renderer, pitch: u8, velocity: f32) {
    r.live_event(LiveEvent::NoteOn {
        channel: 1,
        pitch,
        velocity,
    });
}
fn render(p: &Project, pitch: u8, velocity: f32, rate: u32) -> Vec<f32> {
    let mut r = Renderer::new(compile(p, rate).unwrap());
    on(&mut r, pitch, velocity);
    (0..rate / 4).map(|_| r.next_live_frame()[0]).collect()
}
fn power(s: &[f32]) -> f32 {
    s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32
}
#[test]
fn all_studio_sources_react_to_velocity_through_the_track_renderer() {
    for info in studio_catalog() {
        let p = test_project(&info.id);
        let soft = render(&p, info.audition_pitch, 0.28, 16000);
        let hard = render(&p, info.audition_pitch, 0.91, 16000);
        assert!(
            hard.iter().all(|x| x.is_finite() && x.abs() < 0.90),
            "{}",
            info.id
        );
        assert!(
            power(&hard) > power(&soft) * 1.5 && power(&soft) > 1e-10,
            "{}",
            info.id
        );
    }
}

#[test]
fn a_closed_hat_damps_only_the_open_hat_with_a_short_fade() {
    let p = test_project("studio.kit");
    let mut r = Renderer::new(compile(&p, 48000).unwrap());
    on(&mut r, 46, 0.9);
    for _ in 0..2400 {
        r.next_live_frame();
    }
    on(&mut r, 42, 0.0001);
    let after = (0..960).map(|_| r.next_live_frame()[0]).collect::<Vec<_>>();
    assert!(power(&after[..80]) > 1e-8);
    assert!(power(&after[350..]) < 1e-9);
    let mut detuned = p.clone();
    detuned.tracks[0].patch.synth.osc1.semitones = 12;
    assert_eq!(render(&p, 36, 0.9, 48000), render(&detuned, 36, 0.9, 48000));
}

#[test]
fn supersaw_keeps_the_played_note_in_the_centre_and_stereo_effects_fold_to_mono() {
    for id in ["studio.stack", "studio.arc"] {
        let mut p = audition_project(studio_catalog().iter().find(|s| s.id == id).unwrap());
        p.tracks[0].clips.clear();
        let mut r = Renderer::new(compile(&p, 48000).unwrap());
        on(&mut r, 69, 0.88);
        let mut mid = Vec::new();
        let mut sides = Vec::new();
        for _ in 0..48000 {
            let [l, r] = r.next_live_frame();
            mid.push(0.5 * (l + r));
            sides.push(0.5 * (l - r));
        }
        let strength = |hz: f32| {
            let (mut re, mut im) = (0., 0.);
            for (i, v) in mid.iter().enumerate() {
                let angle = std::f32::consts::TAU * hz * i as f32 / 48000.;
                re += v * angle.cos();
                im += v * angle.sin();
            }
            re.hypot(im)
        };
        assert!(strength(440.) > strength(415.3) * 10. && strength(440.) > strength(466.16) * 10.);
        assert!(power(&mid) > power(&sides) * 2. && power(&sides) > 1e-9);
    }
}

mod support;
#[test]
fn sampled_tail_follows_the_selected_program_and_missing_slots_do_not_fall_back() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("zones.sf2");
    support::bank(&path);
    let bank = dawwny_audio::load_sample_bank(&path).unwrap();
    assert!(dawwny_audio::sampled_studio_project(&bank).is_err());
    let mut p = support::project(&path);
    let tail = |p: &Project| Renderer::new(compile(p, 16000).unwrap()).tail_frames();
    let dry = tail(&p);
    p.tracks[0].patch.sample.as_mut().unwrap().program = 24;
    let extended = tail(&p);
    assert!((2599..=2601).contains(&dry), "{dry}");
    assert!((9599..=9601).contains(&extended), "{extended}");
    let wav = d.path().join("dry.wav");
    let stats = dawwny_audio::render_wav(&p, &wav, 16000).unwrap();
    // The last note finishes inside the bar, so only the 50 ms safety pad follows it.
    assert_eq!(stats.frames, 32800);
    assert_eq!(
        hound::WavReader::open(&wav).unwrap().duration() as u64,
        stats.frames
    );
}

#[test]
fn dense_sampled_arrangement_releases_events_but_keeps_its_tail() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("pulses.sf2");
    support::bank(&path);
    let mut p = support::project(&path);
    let mut lane = p.tracks.pop().unwrap();
    lane.patch.sample.as_mut().unwrap().program = 24;
    // Eight lanes, one key held in each at a time. More than 128 note-offs
    // fit inside this program's 500 ms decay, but no notes need stealing.
    for i in 0..8 {
        lane.id = format!("lane-{i}");
        lane.clips[0].id = format!("phrase-{i}");
        lane.clips[0].notes = (0..20)
            .map(|j| Note {
                id: format!("key-{i}-{j}"),
                pitch: 46 + j,
                start: f64::from(j) * 0.04,
                duration: 0.03,
                velocity: 0.3,
            })
            .collect();
        p.tracks.push(lane.clone());
    }
    let mut renderer = Renderer::new(compile(&p, 16_000).unwrap());
    for _ in 0..6_400 {
        renderer.next_frame();
    }
    assert_eq!(renderer.stolen_voices(), 0);
    let tail = (0..1_600)
        .map(|_| renderer.next_frame()[0].abs())
        .sum::<f32>();
    assert!(tail > 0.1, "sample release cut off: {tail}");
}
