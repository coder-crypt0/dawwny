//! Render the same phrases the studio previews. Includes four matched MIDI
//! comparisons with the previous bank and a standalone, editable starter project.
use anyhow::{Result, ensure};
use dawwny_audio::{load_sample_bank, render_wav, sampled_studio_project};
use dawwny_core::{
    Project, audition_project, demo_project, export_midi, save_project, sound_preset,
    studio_catalog, studio_project,
};
use std::path::Path;

fn render(p: &Project, path: &Path) -> Result<()> {
    let stats = render_wav(p, path, 48_000)?;
    ensure!(
        stats.stolen_voices == 0,
        "voice stealing: {}",
        path.display()
    );
    ensure!(
        stats.peak.is_finite() && (0.001..0.9).contains(&stats.peak),
        "check {} peak: {}",
        path.display(),
        stats.peak
    );
    println!("{}, {}, {:.5}", path.display(), stats.frames, stats.peak);
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dir = Path::new("artifacts/studio");
    std::fs::create_dir_all(dir)?;
    while let Some(option) = args.next() {
        ensure!(option == "--soundfont", "Use --soundfont <bank.sf2>");
        let path = args
            .next()
            .ok_or_else(|| anyhow::anyhow!("Missing bank path"))?;
        let bank = load_sample_bank(&Path::new(&path).canonicalize()?)?;
        let sampled = sampled_studio_project(&bank)?;
        render(&sampled, &dir.join("velvet-dawn-sampled.wav"))?;
        save_project(&dir.join("velvet-dawn-sampled.dawwny.json"), &sampled)?;
    }
    let original = demo_project();
    let starter = studio_project();
    render(&starter, &dir.join("velvet-dawn-studio.wav"))?;
    export_midi(&starter, &dir.join("velvet-dawn-studio.mid"))?;
    save_project(&dir.join("velvet-dawn-studio.dawwny.json"), &starter)?;
    for info in studio_catalog() {
        let project = audition_project(info);
        render(&project, &dir.join(format!("{}.wav", info.id)))?;
        let mut before = project.clone();
        let track = &mut before.tracks[0];
        match info.id.as_str() {
            "studio.kit" => {
                track.instrument = original.tracks[3].instrument;
                track.patch = original.tracks[3].patch.clone();
            }
            "studio.felt" => track.patch = sound_preset("amber_keys").unwrap().patch,
            "studio.finger" => track.patch = sound_preset("copper_bass").unwrap().patch,
            "studio.nylon" => track.patch = sound_preset("velvet_pluck").unwrap().patch,
            _ => continue,
        }
        ensure!(
            before.tracks[0].clips == project.tracks[0].clips,
            "MIDI changed"
        );
        render(&before, &dir.join(format!("before-{}.wav", info.id)))?;
    }
    Ok(())
}
