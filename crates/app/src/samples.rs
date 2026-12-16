use crate::studio::{EditorTab, Studio};
use dawwny_audio::{SampleBank, SamplePreset, load_sample_bank};
use dawwny_core::{Instrument, Project, SampleInstrument, SynthPatch};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, mpsc},
};

/// Offer only the known optional installation beside the working directory.
/// Merely opening Samples does not read any SF2 data or change the project.
fn installed_bank(root: &Path) -> Option<PathBuf> {
    if !root.is_absolute() {
        return None;
    }
    #[cfg(windows)]
    if !matches!(root.components().next(), Some(std::path::Component::Prefix(p))
        if matches!(p.kind(),std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return None;
    }
    let directory = root.canonicalize().ok()?.join("sample-banks");
    if !directory.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let file = directory.join("GeneralUser-GS.sf2");
    if !file.symlink_metadata().ok()?.is_file() || file.canonicalize().ok()? != file {
        return None;
    }
    Some(file)
}

/// Names supplement bank-provided preset names when a bank follows the GM map.
/// Other banks stay searchable by name and bank/program, without guessing their family.
fn gm_name(bank: u16, program: u8) -> &'static str {
    if bank == 128 {
        return "drums kit percussion";
    }
    if bank != 0 {
        return "";
    }
    match program {
        0..=7 => "piano keys",
        8..=15 => "mallet chromatic percussion",
        16..=23 => "organ keys",
        24..=31 => "guitar",
        32..=39 => "bass",
        40..=47 => "strings",
        48..=51 => "strings ensemble",
        52..=55 => "choir ensemble",
        56..=63 => "brass",
        64..=71 => "reed woodwind",
        72..=79 => "pipe woodwind",
        80..=87 => "synth lead",
        88..=95 => "synth pad",
        96..=103 => "synth effects",
        104..=111 => "world",
        112..=119 => "percussion",
        _ => "sound effects",
    }
}

// Each shortcut opens its own GM family and selects a good starting sound.
// Program numbers are zero-based. The percussion bank has its own mapping.
const SHORTCUTS: [(&str, (u16, u8)); 5] = [
    ("Piano", (0, 0)),
    ("Guitar", (0, 24)),
    ("Bass", (0, 33)),
    ("Strings", (0, 48)),
    ("Drums", (128, 0)),
];

fn is_general_user(bank: &SampleBank) -> bool {
    bank.file.file_name().is_some_and(|name| {
        name.to_string_lossy()
            .eq_ignore_ascii_case("GeneralUser-GS.sf2")
    }) || bank.name.to_ascii_lowercase().contains("generaluser")
}

fn in_group(p: &SamplePreset, group: Option<(u16, u8)>) -> bool {
    match group {
        None => true,
        Some((128, 0)) => p.bank == 128,
        // GS mirrors its drum programs at 120. Keep the mirror accessible
        // under All, never in melodic groups or twice in the Drums list.
        Some(_) if matches!(p.bank, 120 | 128) => false,
        Some((0, 0)) => p.program <= 7,
        Some((0, 24)) => (24..=31).contains(&p.program),
        Some((0, 33)) => (32..=39).contains(&p.program),
        Some((0, 48)) => matches!(p.program,40..=46 | 48..=51),
        _ => false,
    }
}

fn matches_preset(p: &SamplePreset, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = format!(
        "{} {} {} {:03}",
        p.name.to_lowercase(),
        gm_name(p.bank, p.program),
        p.bank,
        p.program
    );
    query.split_whitespace().all(|term| text.contains(term))
}

fn sample_slot(bank: &SampleBank, preset: (u16, u8)) -> SampleInstrument {
    SampleInstrument {
        file: bank.file.to_string_lossy().into_owned(),
        bank: preset.0,
        program: preset.1,
    }
}

/// Use the Studio phrases only as MIDI performances. Playback itself goes through
/// the chosen SF2 slot, without a synthesizer layer or the audition preset's FX.
fn sample_audition(bank: &SampleBank, preset: (u16, u8)) -> Option<Project> {
    let source = bank
        .presets
        .iter()
        .find(|p| (p.bank, p.program) == preset)?;
    let id = if source.bank == 128 || (source.bank == 120 && is_general_user(bank)) {
        "studio.kit"
    } else {
        match source.program {
            0..=7 | 16..=23 => "studio.felt",
            8..=15 => "studio.glass",
            24..=31 => "studio.nylon",
            32..=39 => "studio.finger",
            45 => "studio.pizz",
            40..=55 => "studio.bow",
            88..=95 => "studio.hush",
            _ => "studio.solo",
        }
    };
    let info = dawwny_core::studio_catalog().iter().find(|s| s.id == id)?;
    let mut phrase = dawwny_core::audition_project(info);
    let track = phrase.tracks.first_mut()?;
    track.instrument = Instrument::Sampler;
    track.patch = SynthPatch {
        reverb: 0.0,
        delay: 0.0,
        sample: Some(sample_slot(bank, preset)),
        ..Default::default()
    };
    Some(phrase)
}
#[derive(Default)]
pub struct SampleLibrary {
    pub open: bool,
    pub previewing: Option<(u16, u8)>,
    quiet_since: Option<std::time::Instant>,
    pub bank: Option<Arc<SampleBank>>,
    query: String,
    group: Option<(u16, u8)>,
    reveal_selection: bool,
    selected: Option<(u16, u8)>,
    requested: Option<PathBuf>,
    installed: OnceLock<Option<PathBuf>>,
    observed: Option<SampleInstrument>,
    job: Option<mpsc::Receiver<Result<Arc<SampleBank>, String>>>,
    error: Option<String>,
}
impl SampleLibrary {
    pub fn clear_preview(&mut self) {
        self.previewing = None;
        self.quiet_since = None;
    }

    /// A bank may advertise a long release even if this preset ended much earlier.
    /// Wait through short gaps; only an SF2 audition may finish this way. DSP rounds
    /// the last frame to the sample clock, so allow < 0.0001 beat of rounding.
    pub fn tail_finished(&mut self, beat: f64, peak: f32, now: std::time::Instant) -> bool {
        if self.previewing.is_none() || beat < 8.0 - 0.0001 || peak > 0.00001 {
            self.quiet_since = None;
            return false;
        }
        let since = *self.quiet_since.get_or_insert(now);
        now.saturating_duration_since(since) >= std::time::Duration::from_millis(300)
    }

    pub fn request(&mut self, file: PathBuf) {
        self.requested = Some(file.clone());
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(load_sample_bank(&file).map_err(|e| format!("{e:#}")));
        });
    }
    pub fn poll(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        match job.try_recv() {
            Ok(Ok(bank)) => {
                self.selected = self
                    .observed
                    .as_ref()
                    .filter(|s| std::path::Path::new(&s.file) == bank.file)
                    .map(|s| (s.bank, s.program))
                    .or_else(|| bank.presets.first().map(|p| (p.bank, p.program)));
                self.bank = Some(bank);
                self.query.clear();
                self.group = None;
                self.reveal_selection = true;
                self.job = None;
            }
            Ok(Err(e)) => {
                self.error = Some(e);
                self.job = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("Sample loader stopped unexpectedly".into());
                self.job = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    pub fn loading(&self) -> bool {
        self.job.is_some()
    }
}
impl Studio {
    pub fn sample_housekeeping(&mut self) {
        if self.samples.loading() && self.samples.previewing.is_some() {
            self.stop_preview();
        }
        self.samples.poll();
        let sample = self
            .project
            .tracks
            .get(self.selected_track)
            .filter(|t| t.instrument == Instrument::Sampler)
            .and_then(|t| t.patch.sample.as_ref())
            .cloned();
        if sample != self.samples.observed {
            self.samples.observed = sample.clone();
            if let Some(sample) = sample {
                let slot = (sample.bank, sample.program);
                if self.samples.selected != Some(slot) {
                    self.samples.selected = Some(slot);
                    self.samples.query.clear();
                    self.samples.group = None;
                    self.samples.reveal_selection = true;
                }
                let path = PathBuf::from(&sample.file);
                if self.samples.requested.as_ref() != Some(&path) {
                    self.samples.request(path);
                }
            }
        }
    }
    pub fn load_sample(&mut self, bank: Arc<SampleBank>, preset: (u16, u8)) {
        if self.recording() {
            self.fail("Finish recording before changing instruments.".into());
            return;
        }
        if !bank.presets.iter().any(|p| (p.bank, p.program) == preset) {
            self.fail("Choose an existing sample preset".into());
            return;
        }
        self.stop_preview();
        if self.project.tracks.is_empty() {
            self.add_track(Instrument::Synth);
        }
        let ti = self.selected_track;
        let sample = sample_slot(&bank, preset);
        self.edit(|p| {
            p.tracks[ti].instrument = Instrument::Sampler;
            p.tracks[ti].patch.sample = Some(sample);
        });
        self.tab = EditorTab::Sound;
    }
    pub fn sample_window(&mut self, ctx: &egui::Context) {
        if !self.samples.open {
            return;
        }
        let mut open = true;
        let mut import = false;
        let mut quick_open = None;
        let installed = self
            .samples
            .installed
            .get_or_init(|| {
                std::env::current_dir()
                    .ok()
                    .and_then(|dir| installed_bank(&dir))
            })
            .clone();
        let mut open_demo = false;
        let mut apply = None;
        let mut audition = None;
        let mut stop = false;
        let mut play_keys = false;
        let recording = self.recording();
        let loading = self.samples.loading();
        let can_preview = self.audio.is_some() && !recording && !loading;
        let colors = crate::design::palette(ctx);
        let modal_height = ctx.content_rect().height();
        // Keep the bottom action in place during search and show whole preset rows.
        let max_list_height = ((modal_height - 344.0) / 36.0).floor().clamp(4.0, 10.0) * 36.0 - 6.0;
        let bank = self.samples.bank.clone();

        egui::Window::new("Sample instruments")
            .open(&mut open)
            .default_width(550.0)
            .default_pos(egui::pos2((ctx.content_rect().width() - 565.0)*0.5, ((modal_height - max_list_height - 264.0)*0.5).max(12.0)))
            .min_width(420.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(file) = &installed
                        && bank.as_ref().is_none_or(|bank| bank.file != *file)
                        && ui.add_enabled(!loading, egui::Button::new("Open GeneralUser GS"))
                            .on_hover_text(file.display().to_string()).clicked()
                    {
                        quick_open = Some(file.clone());
                    }
                    if ui.add_enabled(!loading, egui::Button::new("Import SoundFont…"))
                        .on_hover_text("Choose a local .sf2 file").clicked()
                    {
                        import = true;
                    }
                    if ui.button("Musical typing").clicked() {
                        play_keys = true;
                    }
                    if let Some(bank) = &bank
                        && [(0,0), (0,48), (0,33), (128,0), (0,24)].iter().all(|slot|
                            bank.presets.iter().any(|p| (p.bank,p.program) == *slot))
                        && ui.add_enabled(!loading && !recording, egui::Button::new("Open sampled demo"))
                            .on_hover_text("Save this session, then open Velvet Dawn in a new project using this SoundFont")
                            .clicked()
                    {
                        open_demo = true;
                    }
                    if loading {
                        ui.spinner();
                        ui.label("Loading samples…");
                    }
                });
                if let Some(error) = &self.samples.error {
                    ui.add(egui::Label::new(egui::RichText::new(error).color(colors.error)).truncate()).on_hover_text(error);
                }
                let Some(bank) = &bank else {
                    if !loading {
                        ui.add_space(12.0);
                        ui.label("Choose an SF2 bank to play recorded instruments. Preview a preset, then apply it to the selected track.");
                    }
                    return;
                };
                ui.separator();
                ui.horizontal(|ui| {
                    let label = format!("{} presets  ·  {:.1} MiB", bank.presets.len(), bank.storage_bytes as f64/1048576.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width() - 165.0, 25.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(&bank.name).size(17.0).strong()).truncate())
                                .on_hover_text(bank.file.display().to_string());
                        }
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(label).small().color(colors.muted));
                    });
                });
                let mut changed = ui.add(egui::TextEdit::singleline(&mut self.samples.query)
                    .hint_text("Search name, GM family or program")
                    .margin(egui::Margin::symmetric(9, 6))
                    .desired_width(f32::INFINITY)
                ).changed();

                // Only show GM shortcut names on the known GeneralUser bank. Arbitrary
                // imported SoundFonts are allowed to use a different instrument map.
                if is_general_user(bank) {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().button_padding.x = 9.0;
                        if ui.selectable_label(self.samples.group.is_none(), "All").clicked() {
                            self.samples.group = None;
                            self.samples.query.clear();
                            changed = true;
                        }
                        for (label, slot) in SHORTCUTS {
                            if let Some(p) = bank.presets.iter().find(|p|(p.bank,p.program) == slot)
                                && ui.selectable_label(self.samples.group == Some(slot), label).on_hover_text(&p.name).clicked()
                            {
                                self.samples.query.clear();
                                self.samples.selected = Some(slot);
                                self.samples.group = Some(slot);
                                changed = true;
                            }
                        }
                    });
                }
                let query = self.samples.query.to_lowercase();
                let rows: Vec<_> = bank.presets.iter().filter(|p|
                    in_group(p,self.samples.group) && matches_preset(p, &query)
                ).collect();
                if changed {
                    stop = true;
                }
                if !rows.iter().any(|p| Some((p.bank,p.program)) == self.samples.selected) {
                    self.samples.selected = rows.first().map(|p|(p.bank,p.program));
                }

                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(("sample_presets", &bank.file))
                    .auto_shrink([false, false])
                    .max_height(max_list_height);
                let row_h = 30.0;
                if std::mem::take(&mut self.samples.reveal_selection) || changed {
                    let row = rows.iter().position(|p|Some((p.bank,p.program)) == self.samples.selected)
                        .unwrap_or(0).saturating_sub(1) as f32;
                    scroll = scroll.vertical_scroll_offset(row * (row_h + ui.spacing().item_spacing.y));
                }
                scroll.show_rows(ui, row_h, rows.len(), |ui, range| {
                    if rows.is_empty() {
                        ui.label("No matching presets.");
                    }
                    for p in &rows[range] {
                        let slot = (p.bank, p.program);
                        let selected = self.samples.selected == Some(slot);
                        let playing = self.samples.previewing == Some(slot);
                        ui.push_id(slot, |ui| {
                            ui.horizontal(|ui| {
                                let label = if playing { "Stop" } else { "Preview" };
                                if ui.add_enabled(can_preview, egui::Button::new(label).min_size(egui::vec2(80.0,row_h)))
                                    .on_hover_text("Play the SoundFont without changing the track")
                                    .on_disabled_hover_text(if recording { "Finish recording first" } else { "Preview requires a loaded bank and an audio output" })
                                    .clicked()
                                {
                                    self.samples.selected = Some(slot);
                                    if playing { stop = true; } else { audition = Some(slot); }
                                }
                                let bank_name = if p.bank == 128 { "Kit".to_owned() } else {format!("Bank {}",p.bank)};
                                let slot_label = egui::RichText::new(format!("{bank_name}  /  {:03}",p.program)).small().color(colors.muted);
                                let button = egui::Button::selectable(selected,&p.name).right_text(slot_label).truncate();
                                let name = ui.add_sized([ui.available_width(), row_h], button)
                                    .on_hover_text(format!("{}\nDouble-click to apply",p.name));
                                if name.clicked() {
                                    self.samples.selected = Some(slot);
                                    stop |= !playing;
                                }
                                if name.double_clicked() && !loading && !recording {
                                    apply = Some(slot);
                                }
                            });
                        });
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let target = self.project.tracks.get(self.selected_track);
                    let label = target.map_or("Add track", |_| "Use sample");
                    let button = egui::Button::new(egui::RichText::new(label).strong().color(colors.bg)).fill(colors.accent);
                    if ui.add_enabled(!recording && !loading && self.samples.selected.is_some(), button)
                        .on_hover_text("Replace the instrument and keep all notes, mix settings and effects")
                        .on_disabled_hover_text(if recording { "Finish recording first" } else { "Choose a preset" })
                        .clicked()
                    {
                        apply = self.samples.selected;
                    }
                    if let Some(slot) = self.samples.selected
                        && let Some(p) = rows.iter().find(|p| (p.bank, p.program) == slot)
                    {
                        let label = target.map_or_else(|| p.name.clone(), |t| format!("{} on {}", p.name,t.name));
                        ui.add(egui::Label::new(egui::RichText::new(&label).color(colors.muted)).truncate())
                            .on_hover_text(label);
                    }
                });
            });

        self.samples.open = open;
        if !open {
            self.samples.installed.take();
        }
        if self.samples.previewing.is_some() && (stop || !open || import || quick_open.is_some()) {
            self.stop_preview();
        }
        if play_keys {
            self.keyboard.open = true;
        }
        if let Some(file) = quick_open {
            let current = std::env::current_dir()
                .ok()
                .and_then(|dir| installed_bank(&dir));
            if current.as_ref() == Some(&file) {
                self.samples.request(file);
            } else {
                self.samples.installed.take();
                self.samples.error = Some("The local bank moved. Choose a SoundFont file.".into());
            }
        }
        if import
            && let Some(file) = rfd::FileDialog::new()
                .add_filter("SoundFont sample bank", &["sf2"])
                .pick_file()
        {
            self.samples.request(file);
        }
        if let Some(bank) = bank {
            if open_demo {
                match dawwny_audio::sampled_studio_project(&bank) {
                    Ok(project) => {
                        let previous = self.store.path().to_owned();
                        self.new_document(project);
                        if previous != self.store.path() {
                            self.samples.open = false;
                            self.samples.installed.take();
                        }
                    }
                    Err(e) => self.samples.error = Some(format!("Cannot open sampled demo: {e:#}")),
                }
            } else if let Some(slot) = apply {
                self.load_sample(bank, slot);
            } else if let Some(slot) = audition
                && let Some(phrase) = sample_audition(&bank, slot)
                && self.start_preview(&phrase)
            {
                self.samples.previewing = Some(slot);
            }
        }
    }
}
#[cfg(test)]
#[path = "../../audio/tests/support/mod.rs"]
mod support;
#[cfg(test)]
mod tests {

    use super::support;
    use super::*;
    #[test]
    fn gm_shortcuts_select_only_their_own_family() {
        let slot = |bank, program| SamplePreset {
            name: String::new(),
            bank,
            program,
        };
        for (_, group) in SHORTCUTS {
            assert!(in_group(&slot(group.0, group.1), Some(group)));
        }
        assert!(!in_group(&slot(0, 23), Some((0, 24))));
        assert!(!in_group(&slot(0, 32), Some((0, 24))));
        assert!(in_group(&slot(8, 26), Some((0, 24))));
        assert!(!in_group(&slot(128, 0), Some((0, 0))));
        assert!(!in_group(&slot(120, 24), Some((0, 24))));
        assert!(!in_group(&slot(120, 24), Some((128, 0))));
        assert!(in_group(&slot(120, 24), None));
        assert!(in_group(&slot(128, 25), Some((128, 0))));
    }

    #[test]
    fn preview_tail_requires_a_finished_phrase_and_continuous_silence() {
        let mut samples = SampleLibrary::default();
        let start = std::time::Instant::now();
        let at = |millis| start + std::time::Duration::from_millis(millis);
        assert!(!samples.tail_finished(8.0, 0.0, at(0)));
        assert!(!samples.tail_finished(8.0, 0.0, at(500)));
        samples.previewing = Some((0, 24));
        assert!(!samples.tail_finished(7.9, 0.0, at(600)));
        assert!(!samples.tail_finished(8.0, 0.0, at(990)));
        assert!(!samples.tail_finished(8.0, 0.002, at(1200)));
        assert!(!samples.tail_finished(8.0, 0.0, at(1210)));
        assert!(!samples.tail_finished(8.0, 0.0, at(1509)));
        assert!(samples.tail_finished(8.0, 0.0, at(1510)));
        samples.clear_preview();
        assert!(!samples.tail_finished(8.0, 0.0, at(2000)));
    }

    #[test]
    fn sample_phrases_render_the_requested_slot_without_changing_the_song() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sf2");
        support::bank(&path);
        let bank = load_sample_bank(&path).unwrap();
        let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
        let original = app.project.clone();
        assert!(sample_audition(&bank, (0, 36)).is_none());
        for (slot, family) in [((0, 0), "piano"), ((0, 24), "guitar"), ((128, 0), "drums")] {
            let p = bank
                .presets
                .iter()
                .find(|p| (p.bank, p.program) == slot)
                .unwrap();
            assert!(matches_preset(p, family));
            assert!(matches_preset(p, &format!("test {:03}", slot.1)));
            assert!(!matches_preset(p, "unlisted"));
            let phrase = sample_audition(&bank, slot).unwrap();
            let t = &phrase.tracks[0];
            assert_eq!(t.instrument, Instrument::Sampler);
            assert_eq!(t.patch.sample.as_ref().unwrap(), &sample_slot(&bank, slot));
            assert!(t.patch.effects.is_empty() && t.patch.synth.model.is_none());
            dawwny_core::validate(&phrase).unwrap();
            let mut synth =
                dawwny_audio::Renderer::new(dawwny_audio::compile(&phrase, 48000).unwrap());
            let mut peak = 0.0f32;
            for _ in 0..4096 {
                for v in synth.next_frame() {
                    assert!(v.is_finite());
                    peak = peak.max(v.abs());
                }
            }
            assert!(peak > 0.0001, "silent SF2 slot {slot:?}");
            assert!(!app.start_preview(&phrase));
            assert!(app.preview.is_none());
            assert_eq!(app.project, original);
            assert!(app.pending.is_none());
        }
    }
    #[test]
    fn installed_bank_is_optional_and_uses_the_regular_importer() {
        let root = tempfile::tempdir().unwrap();
        assert!(installed_bank(root.path()).is_none());
        assert!(installed_bank(Path::new(".")).is_none());
        let dir = root.path().join("sample-banks");
        std::fs::create_dir(&dir).unwrap();
        support::bank(&dir.join("other.sf2"));
        assert!(installed_bank(root.path()).is_none());
        let path = dir.join("GeneralUser-GS.sf2");
        support::bank(&path);
        let file = installed_bank(root.path()).unwrap();
        assert_eq!(file, path.canonicalize().unwrap());
        let mut library = SampleLibrary::default();
        library.installed.set(Some(file.clone())).unwrap();
        assert!(!library.loading() && library.bank.is_none());
        library.request(file);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while library.loading() && std::time::Instant::now() < deadline {
            library.poll();
            std::thread::yield_now();
        }
        assert!(library.error.is_none(), "{:?}", library.error);
        assert_eq!(library.bank.unwrap().file, path.canonicalize().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn installed_bank_does_not_follow_links_to_external_assets() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("sample-banks");
        std::fs::create_dir(&dir).unwrap();
        let elsewhere = root.path().join("other.sf2");
        support::bank(&elsewhere);
        std::os::unix::fs::symlink(&elsewhere, dir.join("GeneralUser-GS.sf2")).unwrap();
        assert!(installed_bank(root.path()).is_none());
    }

    #[test]
    fn importing_and_selecting_a_sample_preserves_the_composition_and_undo() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.sf2");
        support::bank(&file);
        let bank = load_sample_bank(&file).unwrap();
        let mut studio = Studio::new(dir.path().join("session.json"), true).unwrap();
        studio.new_document(support::project(&file));
        let before = studio.project.clone();
        studio.samples.bank = Some(bank.clone());
        studio.samples.open = true;
        studio.load_sample(bank, (0, 24));
        assert_eq!(studio.project.tracks[0].clips, before.tracks[0].clips);
        assert_eq!(
            studio.project.tracks[0]
                .patch
                .sample
                .as_ref()
                .unwrap()
                .program,
            24
        );
        assert!(studio.commit());
        studio.history(false);
        assert_eq!(studio.project.tracks, before.tracks);
        let ctx = egui::Context::default();
        crate::views::theme(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| studio.sample_window(ctx));
        assert!(!output.shapes.is_empty());
    }
}
