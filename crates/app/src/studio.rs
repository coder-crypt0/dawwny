use dawwny_audio::AudioEngine;
use dawwny_core::{Clip, Instrument, Note, Project, SessionStore, SynthPatch, Track};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

pub(crate) const READY_STATUS: &str = "Ready · Space to play";

#[derive(Clone, Copy, PartialEq)]
pub enum EditorTab {
    Piano,
    Sound,
    Mixer,
}

pub struct Studio {
    pub project: Project,
    pub store: SessionStore,
    pub audio: Option<AudioEngine>,
    pub selected_track: usize,
    pub selected_clip: usize,
    pub selected_section: Option<usize>,
    pub show_sections: bool,
    pub tab: EditorTab,
    pub editor_expanded: bool,
    pub looped: bool,
    pub playhead: f64,
    pub keyboard: crate::keyboard::KeyboardState,
    pub samples: crate::samples::SampleLibrary,
    pub recording: crate::recording::RecordingState,
    pub zoom: f32,
    pub fit_timeline: bool,
    pub piano_zoom: f32,
    pub grid: f64,
    pub note_length: f64,
    pub note_velocity: f32,
    pub status: String,
    pub error: bool,
    pub show_agents: bool,
    pub show_library: bool,
    pub appearance: crate::design::Appearance,
    pub library: crate::library::LibraryState,
    pub preview: Option<AudioEngine>,
    pub show_help: bool,
    pub show_about: bool,
    pub pending: Option<Project>,
    pub conflict: bool,
    pub undo: Vec<Project>,
    pub redo: Vec<Project>,
    last_edit: Instant,
    last_poll: Instant,
    last_modified: Option<std::time::SystemTime>,
    pub export_job: Option<mpsc::Receiver<Result<String, String>>>,
    pub clip_drag: Option<(usize, usize, f64, egui::Pos2)>,
    pub note_drag: Option<(usize, Note, egui::Pos2)>,
    pub last_external_revision: Option<u64>,
    #[cfg(feature = "capture")]
    capture_frame: u32,
}

impl Studio {
    pub fn new(path: PathBuf, no_audio: bool) -> anyhow::Result<Self> {
        let store = SessionStore::new(path);
        let project = store.initialize(&dawwny_core::studio_project())?;
        let (audio, status, error) = if no_audio {
            (None, "Audio disabled for this session".into(), false)
        } else {
            match AudioEngine::new() {
                Ok(engine) => (Some(engine), READY_STATUS.into(), false),
                Err(e) => (
                    None,
                    format!("Audio device unavailable: {e}. Editing and export still work."),
                    true,
                ),
            }
        };
        let last_modified = std::fs::metadata(store.path())
            .and_then(|m| m.modified())
            .ok();
        let library =
            crate::library::LibraryState::new(store.path().with_file_name(".dawwny-library.json"));
        Ok(Self {
            project,
            store,
            audio,
            selected_track: 0,
            selected_clip: 0,
            selected_section: None,
            show_sections: false,
            tab: EditorTab::Piano,
            editor_expanded: false,
            looped: true,
            playhead: 0.0,
            keyboard: crate::keyboard::KeyboardState::default(),
            samples: crate::samples::SampleLibrary::default(),
            recording: crate::recording::RecordingState::default(),
            zoom: 1.0,
            fit_timeline: true,
            piano_zoom: 1.0,
            grid: 0.25,
            note_length: 0.5,
            note_velocity: 0.75,
            status,
            error,
            show_agents: false,
            show_library: true,
            appearance: crate::design::Appearance::default(),
            library,
            preview: None,
            show_help: false,
            show_about: false,
            pending: None,
            conflict: false,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: Instant::now(),
            last_poll: Instant::now(),
            last_modified,
            export_job: None,
            clip_drag: None,
            note_drag: None,
            last_external_revision: None,
            #[cfg(feature = "capture")]
            capture_frame: 0,
        })
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Project)) {
        let mut draft = self.project.clone();
        change(&mut draft);
        if draft == self.project {
            return;
        }
        if let Err(e) = dawwny_core::validate(&draft) {
            self.fail(e.to_string());
            return;
        }
        if self.pending.is_none() {
            self.pending = Some(self.project.clone());
        }
        self.project = draft;
        self.last_edit = Instant::now();
        self.status = "Editing · autosave pending".into();
        self.error = false;
        self.sync_audio();
    }

    pub fn commit(&mut self) -> bool {
        if self.pending.is_none() {
            return !self.conflict;
        }
        if self.conflict {
            return false;
        }
        match self.store.replace(self.project.revision, &self.project) {
            Ok(saved) => {
                if let Some(previous) = self.pending.take() {
                    self.undo.push(previous);
                    if self.undo.len() > 32 {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                }
                self.project = saved;
                self.last_modified = std::fs::metadata(self.store.path())
                    .and_then(|m| m.modified())
                    .ok();
                self.status = format!("Saved locally · revision {}", self.project.revision);
                self.error = false;
                self.sync_audio();
                true
            }
            Err(e) => {
                self.conflict = true;
                self.fail(format!(
                    "Save failed: {e}. Save a copy or reload the session."
                ));
                false
            }
        }
    }

    pub fn fail(&mut self, message: String) {
        self.status = message;
        self.error = true;
    }
    pub fn stop(&mut self) {
        self.finish_recording();
        self.playhead = 0.0;
        self.keyboard.held.fill(None);
        self.stop_preview();
        if let Some(a) = &mut self.audio
            && let Err(e) = a.stop()
        {
            self.status = format!("Stop failed: {e}");
            self.error = true;
        }
    }
    pub fn playing(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| a.is_playing())
    }
    pub fn position(&self) -> f64 {
        self.audio
            .as_ref()
            .map_or(self.playhead, |a| a.position_beats())
    }
    pub fn toggle_play(&mut self) {
        self.stop_preview();
        if self.playing() {
            self.finish_recording();
            if let Some(audio) = &mut self.audio {
                audio.pause();
            }
            return;
        }
        if !self.commit() {
            return;
        }
        if let Some(a) = &mut self.audio {
            if let Err(e) = a.play(&self.project, self.looped) {
                self.fail(format!("Playback failed: {e}"));
            }
        } else {
            self.fail(
                "No audio output. Restart with an available audio device; WAV export is available."
                    .into(),
            );
        }
    }
    pub fn sync_audio(&mut self) {
        if self
            .recording
            .take
            .as_ref()
            .is_some_and(|take| !take.matches_track(self.project.tracks.get(self.selected_track)))
        {
            self.finish_recording();
        }
        if let Some(audio) = &mut self.audio
            && let Err(e) = audio.update_project(&self.project, self.selected_track)
        {
            self.fail(format!("Audio update failed: {e}"));
        }
    }
    pub fn toggle_metronome(&mut self) {
        self.edit(|project| project.metronome.enabled = !project.metronome.enabled);
    }
    pub fn seek(&mut self, beat: f64) {
        self.finish_recording();
        if !beat.is_finite() {
            return;
        }
        self.playhead = beat.clamp(0.0, self.project.length_bars as f64 * 4.0);
        self.sync_audio();
        if let Some(audio) = &mut self.audio
            && let Err(e) = audio.seek_beats(self.playhead)
        {
            self.fail(format!("Seek failed: {e}"));
        }
    }

    pub fn history(&mut self, redo: bool) {
        self.finish_recording();
        if !self.commit() {
            return;
        }
        let snapshot = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(snapshot) = snapshot {
            match self.store.replace(self.project.revision, &snapshot) {
                Ok(saved) => {
                    if redo {
                        self.undo.push(self.project.clone());
                    } else {
                        self.redo.push(self.project.clone());
                    }
                    self.project = saved;
                    self.clamp_selection();
                    self.status = if redo { "Edit restored" } else { "Edit undone" }.into();
                    self.error = false;
                    self.sync_audio();
                }
                Err(e) => {
                    if redo {
                        self.redo.push(snapshot);
                    } else {
                        self.undo.push(snapshot);
                    }
                    self.fail(e.to_string());
                }
            }
        }
    }

    pub fn reload(&mut self) {
        match self.store.load() {
            Ok(p) => {
                self.stop();
                self.project = p;
                self.pending = None;
                self.conflict = false;
                self.undo.clear();
                self.redo.clear();
                self.clamp_selection();
                self.status = "Loaded current session from disk".into();
                self.error = false;
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn open(&mut self) {
        self.finish_recording();
        if !self.commit() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Project or MIDI", &["json", "mid", "midi"])
            .pick_file()
        {
            let imported = path.extension().is_some_and(|x| x == "mid" || x == "midi");
            let result = if imported {
                dawwny_core::import_studio_midi(&path)
            } else {
                dawwny_core::load_project(&path)
            };
            match result {
                Ok(p) => {
                    if imported {
                        self.new_document(p);
                    } else {
                        self.stop();
                        self.project = p;
                        self.store = SessionStore::new(path);
                        self.pending = None;
                        self.conflict = false;
                        self.undo.clear();
                        self.redo.clear();
                        self.selected_track = 0;
                        self.selected_clip = 0;
                        self.status = "Session opened".into();
                        self.error = false;
                    }
                }
                Err(e) => self.fail(format!("Could not open file: {e}")),
            }
        }
    }

    pub fn new_document(&mut self, mut project: Project) {
        self.finish_recording();
        if !self.commit() {
            return;
        }
        project.id = dawwny_core::new_id();
        project.revision = 0;
        let parent = self
            .store
            .path()
            .parent()
            .unwrap_or(std::path::Path::new("sessions"));
        let store = SessionStore::new(parent.join(format!("{}.dawwny.json", project.id)));
        match store.initialize(&project) {
            Ok(p) => {
                self.stop();
                self.project = p;
                self.store = store;
                self.pending = None;
                self.conflict = false;
                self.undo.clear();
                self.redo.clear();
                self.selected_track = 0;
                self.selected_clip = 0;
                self.status = "New local session created".into();
                self.error = false;
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn save_as(&mut self) {
        self.finish_recording();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("dawwny project", &["json"])
            .set_file_name(format!("{}.dawwny.json", self.project.name))
            .save_file()
        {
            // The active session must always go through revision-checked writes.
            if path == self.store.path() {
                self.commit();
                return;
            }
            if path.exists() {
                self.fail("Choose a new filename for the copy. Open an existing session to edit it with revision protection.".into());
                return;
            }
            match dawwny_core::save_project(&path, &self.project) {
                Ok(()) => {
                    self.stop();
                    self.store = SessionStore::new(path);
                    self.pending = None;
                    self.conflict = false;
                    self.undo.clear();
                    self.redo.clear();
                    self.status = "Saved project copy".into();
                    self.error = false;
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
    }

    pub fn export(&mut self, wav: bool) {
        self.finish_recording();
        if self.export_job.is_some() || !self.commit() {
            return;
        }
        let ext = if wav { "wav" } else { "mid" };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Export", &[ext])
            .set_file_name(format!("{}.{}", self.project.name, ext))
            .save_file()
        {
            let project = self.project.clone();
            let (sender, receiver) = mpsc::channel();
            self.export_job = Some(receiver);
            self.status = format!("Rendering {}…", ext.to_uppercase());
            self.error = false;
            std::thread::spawn(move || {
                let result = if wav {
                    dawwny_audio::render_wav(&project, &path, 48000).map(|_| ())
                } else {
                    dawwny_core::export_midi(&project, &path)
                };
                let _ = sender.send(
                    result
                        .map(|()| format!("Exported {}", path.display()))
                        .map_err(|e| e.to_string()),
                );
            });
        }
    }

    pub fn add_track(&mut self, instrument: Instrument) {
        let colors = [
            [165, 144, 230],
            [83, 180, 181],
            [223, 161, 91],
            [130, 176, 235],
            [207, 119, 151],
        ];
        let i = self.project.tracks.len();
        let preset = dawwny_core::starter_preset(instrument);
        let track = Track {
            id: dawwny_core::new_id(),
            name: format!("{} {}", crate::views::instrument_name(instrument), i + 1),
            color: colors[i % colors.len()],
            instrument: if preset.is_some() {
                Instrument::Synth
            } else {
                instrument
            },
            gain: 0.65,
            pan: 0.0,
            mute: false,
            solo: false,
            patch: preset.map_or_else(SynthPatch::default, |p| p.patch),
            clips: vec![],
        };
        self.edit(|p| p.tracks.push(track));
        self.selected_track = i.min(self.project.tracks.len().saturating_sub(1));
        self.selected_clip = 0;
    }

    pub fn add_clip(&mut self, track: usize, start: f64) {
        let length = 4.0f64.min(self.project.length_bars as f64 * 4.0 - start);
        if length <= 0.0 {
            return;
        }
        let clip = Clip {
            id: dawwny_core::new_id(),
            name: "New phrase".into(),
            start,
            length,
            notes: vec![],
        };
        self.edit(|p| p.tracks[track].clips.push(clip));
        self.selected_track = track;
        self.selected_clip = self.project.tracks[track].clips.len().saturating_sub(1);
        self.tab = EditorTab::Piano;
    }

    pub fn transform_clip(&mut self, transpose: Option<i8>) {
        let ti = self.selected_track;
        let ci = self.selected_clip;
        let Some(track) = self.project.tracks.get(ti) else {
            return;
        };
        let Some(clip) = track.clips.get(ci) else {
            return;
        };
        let command = if let Some(semitones) = transpose {
            dawwny_core::Command::TransposeClip {
                track_id: track.id.clone(),
                clip_id: clip.id.clone(),
                semitones,
            }
        } else {
            dawwny_core::Command::QuantizeClip {
                track_id: track.id.clone(),
                clip_id: clip.id.clone(),
                grid: self.grid,
            }
        };
        match dawwny_core::apply_commands(&self.project, &[command]) {
            Ok(project) => {
                self.edit(|p| p.tracks[ti].clips[ci] = project.tracks[ti].clips[ci].clone())
            }
            Err(error) => self.fail(format!("Clip edit rejected: {error}")),
        }
    }

    pub fn duplicate_clip(&mut self) {
        let ti = self.selected_track;
        let ci = self.selected_clip;
        if let Some(mut c) = self
            .project
            .tracks
            .get(ti)
            .and_then(|t| t.clips.get(ci))
            .cloned()
        {
            c.start += c.length;
            let required_bars = ((c.start + c.length) / 4.0).ceil() as u32;
            if required_bars > 256 {
                self.fail("The duplicate would exceed the 256-bar session limit. Move the clip earlier before duplicating it.".into());
                return;
            }
            c.id = dawwny_core::new_id();
            for n in &mut c.notes {
                n.id = dawwny_core::new_id();
            }
            let new_index = self.project.tracks[ti].clips.len();
            self.edit(|p| {
                p.length_bars = p.length_bars.max(required_bars);
                p.tracks[ti].clips.push(c);
            });
            if self.project.tracks[ti].clips.len() == new_index + 1 {
                self.selected_clip = new_index;
                self.note_drag = None;
                self.clip_drag = None;
            }
        }
    }

    pub fn clamp_selection(&mut self) {
        if self
            .selected_section
            .is_some_and(|index| index >= self.project.sections.len())
        {
            self.selected_section = None;
        }
        self.selected_track = self
            .selected_track
            .min(self.project.tracks.len().saturating_sub(1));
        self.selected_clip = self.selected_clip.min(
            self.project
                .tracks
                .get(self.selected_track)
                .map_or(0, |t| t.clips.len().saturating_sub(1)),
        );
    }

    fn housekeeping(&mut self, ctx: &egui::Context) {
        self.collect_recording();
        if self.recording()
            && (!self.playing() || self.position() >= self.project.length_bars as f64 * 4.0)
        {
            self.finish_recording();
        }
        if let Some(audio) = &mut self.audio {
            audio.collect_retired();
        }
        if self.audio.as_ref().is_some_and(|a| a.device_failed()) && !self.error {
            self.fail(
                "The audio output device stopped. Check the device and restart the studio to reconnect."
                    .into(),
            );
        }
        if self.pending.is_some()
            && !self.conflict
            && self.last_edit.elapsed() > Duration::from_millis(300)
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.commit();
        }
        if self.last_poll.elapsed() > Duration::from_millis(750)
            && self.pending.is_none()
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.last_poll = Instant::now();
            let modified = std::fs::metadata(self.store.path())
                .and_then(|m| m.modified())
                .ok();
            if modified != self.last_modified {
                self.last_modified = modified;
                match self.store.load() {
                    Ok(p) if p != self.project => {
                        self.last_external_revision = Some(p.revision);
                        self.project = p;
                        self.undo.clear();
                        self.redo.clear();
                        self.clip_drag = None;
                        self.note_drag = None;
                        self.clamp_selection();
                        self.status = format!(
                            "External edit received · revision {}",
                            self.project.revision
                        );
                        self.error = false;
                        self.finish_recording();
                        self.sync_audio();
                    }
                    Err(e) => self.fail(format!("Session update rejected: {e}")),
                    _ => {}
                }
            }
        }
        if let Some(receiver) = &self.export_job {
            match receiver.try_recv() {
                Ok(Ok(message)) => {
                    self.status = message;
                    self.error = false;
                    self.export_job = None;
                }
                Ok(Err(error)) => {
                    self.fail(error);
                    self.export_job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.fail("Export worker stopped unexpectedly".into());
                    self.export_job = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        ctx.request_repaint_after(
            if self.playing() || self.audio.as_ref().is_some_and(|a| a.is_monitoring()) {
                Duration::from_millis(33)
            } else if self.pending.is_some() || self.export_job.is_some() || self.samples.loading()
            {
                Duration::from_millis(100)
            } else {
                Duration::from_millis(750)
            },
        );
    }
}

impl eframe::App for Studio {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.housekeeping(ctx);
        self.sample_housekeeping();
        self.keyboard_input(ctx);
        #[cfg(feature = "capture")]
        if let Ok(path) = std::env::var("DAWWNY_SCREENSHOT_PATH") {
            self.capture_frame += 1;
            ctx.request_repaint_after(Duration::from_millis(50));
            if self.capture_frame == 20 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let capture = ctx.input(|i| {
                i.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(capture) = capture {
                let bytes: Vec<u8> = capture
                    .pixels
                    .iter()
                    .flat_map(|color| color.to_array())
                    .collect();
                match image::save_buffer(
                    path,
                    &bytes,
                    capture.size[0] as u32,
                    capture.size[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.fail(format!("Screenshot failed: {e}")),
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.export_job.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.fail("An export is still running. Close the studio after it finishes.".into());
            } else {
                self.finish_recording();
                if !self.commit() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        if !ctx.wants_keyboard_input()
            && !self.keyboard.open
            && ctx.input(|i| i.key_pressed(egui::Key::L))
        {
            self.show_library = !self.show_library;
            if self.show_library && ctx.content_rect().width() < 1300.0 {
                self.show_agents = false;
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
            self.show_library = true;
            if ctx.content_rect().width() < 1300.0 {
                self.show_agents = false;
            }
            self.library.focus_search();
        }
        self.preview_housekeeping(ctx);
        if !ctx.wants_keyboard_input()
            && !self.keyboard.open
            && ctx.input(|i| i.key_pressed(egui::Key::C))
        {
            self.toggle_cycle();
        }
        if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)) {
            self.commit();
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::M)
        }) {
            self.toggle_metronome();
        }
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::D))
        {
            self.duplicate_clip();
        }
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z))
        {
            self.history(false);
        }
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Y))
        {
            self.history(true);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::O)) {
            self.open();
        }
        if !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(egui::Key::R) && i.modifiers.is_none())
        {
            self.toggle_recording();
        }
        self.header(ctx);
        self.footer(ctx);
        if self.show_agents {
            self.agent_panel(ctx);
        }
        self.library_panel(ctx);
        self.editor(ctx);
        if !self.editor_expanded {
            self.arrangement(ctx);
        }
        self.keyboard_window(ctx);
        self.sample_window(ctx);
        self.sections_window(ctx);
        self.about_window(ctx);
        if self.show_help {
            egui::Window::new("Studio guide").open(&mut self.show_help).resizable(false).show(ctx,|ui|{
                ui.label("Space — play / pause     Ctrl+S — save     Ctrl+Z / Ctrl+Y — undo / redo");
                ui.label("L toggles Sounds. Ctrl+F opens search. Preview plays a phrase; double-click to apply.");
                ui.label("Double-click an empty track lane to create a clip. Drag a clip to move it.");
                ui.label("Select a clip, then click the piano grid to add a note. Drag notes to move them.");
                ui.label("Right-click a note to edit its length, velocity, pitch, or delete it. Sound controls edit the selected track.");
                ui.label("Edits autosave locally. Click or drag the ruler to seek. Space pauses and resumes. Ctrl+K opens musical typing.");
                ui.separator();
                ui.label("Double-click a section above the ruler to select and cycle it. C enables or disables cycle.");
                ui.label("Use Sections to edit arrangement markers. Samples imports local SF2 instruments.");
                ui.label("R records Keys or MIDI to a new clip. The Notes menu in Piano roll quantizes and transposes performances.");
                ui.label("Click / Ctrl+Shift+M toggles the metronome. Right-click Click to set its level. The cue is not exported.");
                ui.label("Audio recording, automation and VST3 hosting are planned.");
            });
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.finish_recording();
        self.commit();
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_edits_undo_redo_and_agent_conflicts_preserve_data() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
        app.edit(|p| p.tempo = 100.0);
        assert!(app.commit());
        app.history(false);
        assert_eq!(app.project.tempo, 92.0);
        app.history(true);
        assert_eq!(app.project.tempo, 100.0);
        app.edit(|p| p.name = "Unsaved local idea".into());
        app.store
            .transact(
                app.project.revision,
                &[dawwny_core::Command::SetTempo { tempo: 108.0 }],
            )
            .unwrap();
        assert!(!app.commit());
        assert!(app.conflict);
        assert_eq!(app.project.name, "Unsaved local idea");
        assert_eq!(app.store.load().unwrap().tempo, 108.0);
        app.reload();
        assert_eq!(app.project.tempo, 108.0);
        assert!(!app.conflict);
    }
    #[test]
    fn editor_renders_each_tab_for_empty_and_populated_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
        let ctx = egui::Context::default();
        crate::views::theme(&ctx);
        app.load_sound("factory.dusk-wash.10");
        for width in [940.0, 1440.0, 1920.0] {
            for tab in [EditorTab::Piano, EditorTab::Sound, EditorTab::Mixer] {
                app.tab = tab;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 850.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        app.header(ctx);
                        app.footer(ctx);
                        app.library_panel(ctx);
                        app.editor(ctx);
                        app.arrangement(ctx);
                    },
                );
                assert!(!output.shapes.is_empty());
            }
        }
        app.new_document(Project::default());
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.header(ctx);
            app.editor(ctx);
            app.arrangement(ctx);
        });
        app.add_track(Instrument::Keys);
        app.add_clip(0, 0.0);
        assert!(app.commit());
        assert_eq!(app.store.load().unwrap().tracks[0].clips.len(), 1);
    }
}
