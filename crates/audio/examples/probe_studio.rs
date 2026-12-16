//! Exercise every register, soft/loud strikes, stacked notes, and General MIDI
//! drums using the production renderer. This is an engineering check, not a
//! claim that every timbre or range will suit every piece.
use anyhow::{Result, ensure};
use dawwny_audio::{Renderer, compile};
use dawwny_core::{Note, Project, VoiceModel, audition_project, studio_catalog};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

const RATE: u32 = 48_000;

fn probe(
    p: &mut Project,
    pitches: &[u8],
    velocity: f32,
    out: &mut impl Write,
    id: &str,
) -> Result<()> {
    let clip = &mut p.tracks[0].clips[0];
    clip.notes = pitches
        .iter()
        .enumerate()
        .map(|(i, &pitch)| Note {
            id: format!("note-{i}"),
            pitch,
            velocity,
            start: 0.0,
            duration: 1.5,
        })
        .collect();
    let mut r = Renderer::new(compile(p, RATE)?);
    let mut count = 0.;
    let (mut peak, mut sum, mut square, mut delta) = (0.0_f64, 0., 0., 0.0_f64);
    let mut last = [0.; 2];
    // A full second includes the principal strike and the start of note-off.
    for _ in 0..RATE {
        for (i, sample) in r.next_frame().into_iter().enumerate() {
            let x = sample as f64;
            ensure!(x.is_finite(), "non-finite output from {id}");
            peak = peak.max(x.abs());
            sum += x;
            square += x * x;
            delta = delta.max((x - last[i]).abs());
            last[i] = x;
            count += 1.;
        }
    }
    let rms = (square / count).sqrt();
    let dc = sum / count;
    ensure!(
        rms > 0.000001 && peak < 0.89 && dc.abs() < 0.005 && r.stolen_voices() == 0,
        "{id} {pitches:?} v={velocity} peak={peak} rms={rms} dc={dc}"
    );
    writeln!(
        out,
        "{id},{},{},{velocity:.2},{peak:.7},{rms:.7},{dc:.7},{delta:.7}",
        pitches[0],
        pitches.len()
    )?;
    Ok(())
}

fn main() -> Result<()> {
    let dir = Path::new("artifacts/studio");
    std::fs::create_dir_all(dir)?;
    let mut file = BufWriter::new(File::create(dir.join("probes.csv"))?);
    writeln!(file, "id,root,voices,velocity,peak,rms,dc,largest_step")?;
    let mut count = 0;
    for info in studio_catalog() {
        let mut project = audition_project(info);
        project.master_gain = 0.67;
        project.tracks[0].gain = 0.67;
        let root = info.audition_pitch;
        let kit = project.tracks[0]
            .patch
            .synth
            .model
            .is_some_and(VoiceModel::is_kit);
        let pitches = if kit {
            (35..=81).collect::<Vec<_>>()
        } else {
            vec![root - 12, root, root + 12]
        };
        for key in pitches {
            for velocity in [0.25, 0.65, 1.0] {
                probe(&mut project, &[key], velocity, &mut file, &info.id)?;
                count += 1;
            }
        }
        let chord = if kit {
            [36, 38, 42, 49]
        } else {
            [root, root + 3, root + 7, root + 10]
        };
        probe(&mut project, &chord, 0.91, &mut file, &info.id)?;
        count += 1;
    }
    file.flush()?;
    println!(
        "PASS {count} rendered probes at {RATE} Hz across {} instruments",
        studio_catalog().len()
    );
    Ok(())
}
