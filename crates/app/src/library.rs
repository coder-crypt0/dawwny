use crate::design::{CONTROL_RADIUS, MEDIA_RADIUS, SURFACE_RADIUS, palette};
use crate::studio::{EditorTab, Studio};
use dawwny_core::{Instrument, Project, SoundInfo};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::{collections::BTreeSet, io::Write, path::PathBuf};

const ROW: f32 = 49.0;

pub struct LibraryState {
    query: String,
    category: String,
    only_favorites: bool,
    favorites: BTreeSet<String>,
    selected: Option<usize>,
    filtered: Vec<usize>,
    phrase: Option<Project>,
    error: Option<String>,
    unreadable_favorites: bool,
    file: PathBuf,
    focus_search: bool,
    reset_scroll: bool,
}

impl LibraryState {
    pub fn new(file: PathBuf) -> Self {
        let (favorites, error) = if file.exists() {
            let read = || -> anyhow::Result<_> {
                anyhow::ensure!(
                    std::fs::metadata(&file)?.len() <= 1024 * 1024,
                    "Favorites file is too large"
                );
                Ok(serde_json::from_slice::<BTreeSet<String>>(&std::fs::read(
                    &file,
                )?)?)
            };
            match read() {
                Ok(values) => (values, None),
                Err(e) => (
                    BTreeSet::new(),
                    Some(format!("Could not load favorites: {e}")),
                ),
            }
        } else {
            (BTreeSet::new(), None)
        };
        let mut state = Self {
            query: String::new(),
            category: String::new(),
            only_favorites: false,
            favorites,
            selected: None,
            filtered: Vec::new(),
            phrase: None,
            unreadable_favorites: error.is_some(),
            error,
            file,
            focus_search: false,
            reset_scroll: true,
        };
        state.filter();
        state
    }

    pub fn focus_search(&mut self) {
        self.focus_search = true;
    }

    fn select(&mut self, index: Option<usize>) {
        if self.selected != index {
            self.selected = index;
            self.phrase =
                index.map(|i| dawwny_core::audition_project(&dawwny_core::sound_catalog()[i]));
        }
    }

    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        // Studio entries are the catalog prefix. The older synth bank remains
        // addressable by ID and in existing favorites, never among search results by default.
        let source = if self.only_favorites {
            dawwny_core::sound_catalog()
        } else {
            dawwny_core::studio_catalog()
        };
        self.filtered = source
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if !self.category.is_empty() && s.category != self.category {
                    return false;
                }
                if self.only_favorites && !self.favorites.contains(&s.id) {
                    return false;
                }
                if terms.is_empty() {
                    return true;
                }
                let text = format!(
                    "{} {} {} {} {} {}",
                    s.name,
                    s.family,
                    s.category,
                    s.tags.join(" "),
                    s.description,
                    s.engine
                )
                .to_lowercase();
                terms.iter().all(|term| text.contains(term))
            })
            .map(|(i, _)| i)
            .collect();
        if self.selected.is_none_or(|i| !self.filtered.contains(&i)) {
            self.select(self.filtered.first().copied());
        }
        self.reset_scroll = true;
    }

    fn favorite(&mut self, id: &str) {
        // Never overwrite a favorites file we could not read or silently drop
        // IDs from a different version of the library.
        if self.unreadable_favorites {
            return;
        }
        let mut next = self.favorites.clone();
        if !next.remove(id) {
            next.insert(id.to_owned());
        }
        let result = (|| -> anyhow::Result<()> {
            let parent = self
                .file
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."));
            std::fs::create_dir_all(parent)?;
            let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
            temporary.write_all(&serde_json::to_vec(&next)?)?;
            temporary.as_file().sync_all()?;
            temporary.persist(&self.file)?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.favorites = next;
                self.error = None;
                if self.only_favorites {
                    self.filter();
                }
            }
            Err(e) => self.error = Some(format!("Favorites were not saved: {e}")),
        }
    }
}

impl Studio {
    /// Auditions never seek, stop, edit or finalize a take in the arrangement.
    fn preview_sound(&mut self, index: usize) {
        self.library.select(Some(index));
        if let Some(phrase) = self.library.phrase.clone() {
            self.start_preview(&phrase);
        }
    }

    pub(crate) fn start_preview(&mut self, phrase: &Project) -> bool {
        if self.recording() {
            self.fail("Finish recording before previewing a sound.".into());
            return false;
        }
        if self.audio.is_none() {
            self.fail(
                "Preview needs an audio device. Editing and WAV export remain available.".into(),
            );
            return false;
        }
        self.samples.clear_preview();
        let result = (|| -> anyhow::Result<()> {
            if let Some(preview) = &mut self.preview {
                preview.play_audition(phrase)?;
            } else {
                let mut preview = dawwny_audio::AudioEngine::new()?;
                preview.play_audition(phrase)?;
                self.preview = Some(preview);
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fail(format!("Preview failed: {e}"));
            return false;
        }
        true
    }

    pub fn stop_preview(&mut self) {
        self.samples.clear_preview();
        if let Some(preview) = &mut self.preview {
            preview.pause();
        }
    }

    pub fn preview_housekeeping(&mut self, ctx: &egui::Context) {
        if let Some(preview) = &self.preview {
            let visible = if self.samples.previewing.is_some() {
                self.samples.open
            } else {
                self.show_library
            };
            if preview.device_failed() {
                self.preview = None;
                self.samples.clear_preview();
                self.fail("The preview output device stopped.".into());
            } else if !preview.is_playing() {
                if preview.output_is_quiet() {
                    self.preview = None;
                    self.samples.clear_preview();
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(33));
                }
            } else {
                if !visible
                    || self.recording()
                    || self.samples.tail_finished(
                        preview.position_beats(),
                        preview.peak(),
                        std::time::Instant::now(),
                    )
                {
                    self.stop_preview();
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
    }

    pub fn load_sound(&mut self, id: &str) {
        let Some(preset) = dawwny_core::sound_preset(id) else {
            return;
        };
        if self.recording() {
            self.fail("Finish recording before replacing the instrument.".into());
            return;
        }
        self.stop_preview();
        if self.project.tracks.is_empty() {
            self.add_track(Instrument::Synth);
        }
        let track = self.selected_track;
        if self.project.tracks.get(track).is_none() {
            return;
        }
        self.edit(|project| {
            project.tracks[track].instrument = Instrument::Synth;
            project.tracks[track].patch = preset.patch;
        });
        self.tab = EditorTab::Sound;
    }

    pub fn library_panel(&mut self, ctx: &egui::Context) {
        let max_width = (ctx.content_rect().width() - 625.0).clamp(282.0, 388.0);
        let panel = egui::SidePanel::left("library")
            .default_width(322.0_f32.min(max_width))
            .width_range(282.0..=max_width)
            .resizable(true)
            .show_separator_line(false)
            .frame(egui::Frame::NONE);
        let amount = ctx.animate_bool_with_easing(
            egui::Id::new("library_open"),
            self.show_library,
            egui::emath::easing::cubic_in_out,
        );
        if amount <= 0.0 {
            return;
        }
        let mut draw = |ui: &mut egui::Ui| {
            egui::Frame::new()
                .fill(palette(ctx).surface)
                .corner_radius(SURFACE_RADIUS)
                .inner_margin(12)
                .outer_margin(egui::Margin {
                    left: 10,
                    right: 4,
                    top: 4,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.set_min_height(ui.available_height());
                    self.library_contents(ui);
                });
        };
        if amount >= 1.0 {
            panel.show(ctx, draw);
        } else {
            // Slide a full-width browser under the left edge; never compress
            // text or reflow the list into a few pixels mid-transition.
            let width = egui::containers::panel::PanelState::load(ctx, egui::Id::new("library"))
                .map_or(322.0, |s| s.rect.width())
                .min(max_width);
            egui::SidePanel::left("library_transition")
                .exact_width(width * amount)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let clip = ui.max_rect();
                    let rect = Rect::from_min_max(pos2(clip.right() - width, clip.top()), clip.max);
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    child.set_clip_rect(clip);
                    child.disable();
                    child.set_opacity(amount);
                    draw(&mut child);
                });
        }
    }

    fn library_contents(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui.ctx());
        let width = ui.available_width();
        let compact = ui.available_height() < 540.0;
        let mut preview = None;
        let mut load = None;
        let mut favorite = None;
        let mut selection = None;
        let active = self
            .preview
            .as_ref()
            .filter(|engine| self.samples.previewing.is_none() && engine.is_playing())
            .map(|e| e.position_beats());
        let can_preview = self.audio.is_some() && !self.recording();
        let recording = self.recording();

        ui.horizontal(|ui| {
            ui.heading("Sounds");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new("×")
                            .frame(false)
                            .min_size(vec2(28.0, 28.0)),
                    )
                    .on_hover_text("Hide Sounds (L)")
                    .clicked()
                {
                    self.show_library = false;
                }
                if ui
                    .button("Samples…")
                    .on_hover_text("Play recorded instruments from a local SF2 bank")
                    .clicked()
                {
                    self.samples.open = true;
                }
            });
        });
        let mut changed = false;
        ui.horizontal(|ui| {
            let half = (width - ui.spacing().item_spacing.x) * 0.5;
            for (value, label) in [(false, "Studio"), (true, "Favorites")] {
                let button =
                    egui::Button::new(label).selected(self.library.only_favorites == value);
                if ui.add_sized([half, 30.0], button).clicked()
                    && self.library.only_favorites != value
                {
                    self.library.only_favorites = value;
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            let clear = !self.library.query.is_empty();
            let search = ui.add_sized(
                [if clear { width - 46.0 } else { width }, 30.0],
                egui::TextEdit::singleline(&mut self.library.query)
                    .hint_text(if width >= 270.0 {
                        "Search instruments or tone"
                    } else {
                        "Search sounds"
                    })
                    .margin(egui::Margin::symmetric(9, 6))
                    .desired_width(f32::INFINITY),
            );
            changed |= search.changed();
            if self.library.focus_search && ui.is_enabled() {
                search.request_focus();
                self.library.focus_search = false;
            }
            if clear
                && ui
                    .add_sized([38.0, 30.0], egui::Button::new("×"))
                    .on_hover_text("Clear search")
                    .clicked()
            {
                self.library.query.clear();
                search.request_focus();
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("category")
                .width((width - 83.0).max(138.0))
                .selected_text(if self.library.category.is_empty() {
                    "All instruments"
                } else {
                    &self.library.category
                })
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut self.library.category,
                            String::new(),
                            "All instruments",
                        )
                        .changed();
                    for name in dawwny_core::SOUND_CATEGORIES {
                        changed |= ui
                            .selectable_value(&mut self.library.category, (*name).to_owned(), *name)
                            .changed();
                    }
                });
            if changed {
                self.stop_preview();
                self.library.filter();
            }
            let count = self.library.filtered.len();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let noun = if count == 1 { "sound" } else { "sounds" };
                ui.label(
                    egui::RichText::new(format!("{count} {noun}"))
                        .size(12.0)
                        .color(colors.muted),
                );
            });
        });
        ui.add_space(if compact { 0.0 } else { 4.0 });
        if let Some(error) = &self.library.error {
            ui.add(
                egui::Label::new(egui::RichText::new(error).small().color(colors.error)).truncate(),
            )
            .on_hover_text(error);
        }

        if self.library.filtered.is_empty() {
            ui.add_space(16.0);
            if self.library.only_favorites && self.library.favorites.is_empty() {
                ui.label(egui::RichText::new("No favorites yet").strong());
                ui.label(
                    egui::RichText::new("Star a sound in Studio to keep it here.")
                        .color(colors.muted),
                );
                if ui.button("Browse Studio").clicked() {
                    self.library.only_favorites = false;
                    self.library.query.clear();
                    self.library.category.clear();
                    self.library.filter();
                }
            } else {
                ui.label(egui::RichText::new("No sounds match").strong());
                if ui.button("Clear filters").clicked() {
                    self.library.query.clear();
                    self.library.category.clear();
                    self.library.filter();
                }
            }
            return;
        }

        let reserve = if compact { 114.0 } else { 185.0 };
        let list_height = (ui.available_height() - reserve).max(ROW);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("sound_results")
            .min_scrolled_height(ROW)
            .max_height(list_height)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.library.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let catalog = dawwny_core::sound_catalog();
        scroll.show_rows(ui, ROW, self.library.filtered.len(), |ui, rows| {
            for row in rows {
                let index = self.library.filtered[row];
                let info = &catalog[index];
                let selected = self.library.selected == Some(index);
                let starred = self.library.favorites.contains(&info.id);
                let flags = RowFlags {
                    selected,
                    starred,
                    playing: selected && active.is_some(),
                    can_preview,
                };
                match sound_row(ui, info, flags) {
                    Some(BrowserAction::Select) => selection = Some(index),
                    Some(BrowserAction::Use) => load = Some(index),
                    Some(BrowserAction::Star) => favorite = Some(index),
                    Some(BrowserAction::Preview) => preview = Some(index),
                    None => {}
                }
            }
        });
        ui.separator();
        if let Some(index) = self.library.selected {
            let info = &catalog[index];
            ui.add(
                egui::Label::new(egui::RichText::new(&info.name).size(16.0).strong()).truncate(),
            )
            .on_hover_text(&info.name);
            if !compact {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(info.engine)
                            .size(12.0)
                            .color(colors.muted),
                    )
                    .truncate(),
                );
                // Keep both controls anchored while switching between short and long descriptions.
                let mut description = egui::text::LayoutJob::simple(
                    info.description.clone(),
                    FontId::proportional(12.5),
                    colors.muted,
                    width,
                );
                description.wrap.max_rows = 2;
                let galley = ui.painter().layout_job(description);
                let (rect, response) = ui.allocate_exact_size(vec2(width, 31.0), Sense::hover());
                ui.painter().galley(rect.min, galley, colors.muted);
                response.on_hover_text(&info.description);
            }
            if let Some(phrase) = &self.library.phrase {
                phrase_strip(ui, phrase, active, compact);
            }
            ui.horizontal(|ui| {
                let button = if active.is_some() { "Stop" } else { "Preview" };
                let response = ui
                    .add_enabled(
                        can_preview,
                        egui::Button::new(button).min_size(vec2(85.0, 32.0)),
                    )
                    .on_disabled_hover_text(if recording {
                        "Finish recording first"
                    } else {
                        "An audio output is required for preview"
                    });
                if response.clicked() {
                    preview = Some(index);
                }
                let target = self.project.tracks.get(self.selected_track);
                let label = if target.is_some() {
                    "Use sound"
                } else {
                    "Add track"
                };
                let button =
                    egui::Button::new(egui::RichText::new(label).color(colors.bg).strong())
                        .fill(colors.accent)
                        .min_size(vec2(ui.available_width(), 32.0));
                let tooltip = target.map_or_else(
                    || "Create a new instrument track".to_owned(),
                    |t| format!("Replace the instrument on {}. Notes stay in place.", t.name),
                );
                if ui
                    .add_enabled(!recording, button)
                    .on_hover_text(tooltip)
                    .on_disabled_hover_text("Finish recording before changing instruments")
                    .clicked()
                {
                    load = Some(index);
                }
            });
        }
        if let Some(index) = favorite {
            let previous = self.library.selected;
            self.library.favorite(&catalog[index].id);
            if previous != self.library.selected {
                self.stop_preview();
            }
        }
        if let Some(index) = selection
            && self.library.selected != Some(index)
        {
            self.stop_preview();
            self.library.select(Some(index));
        }
        if let Some(index) = preview {
            if self.library.selected == Some(index) && active.is_some() {
                self.stop_preview();
            } else {
                self.preview_sound(index);
            }
        }
        if let Some(index) = load {
            self.library.select(Some(index));
            self.load_sound(&catalog[index].id);
        }
    }
}

struct RowFlags {
    selected: bool,
    starred: bool,
    playing: bool,
    can_preview: bool,
}
enum BrowserAction {
    Select,
    Use,
    Star,
    Preview,
}

fn sound_row(ui: &mut egui::Ui, info: &SoundInfo, flags: RowFlags) -> Option<BrowserAction> {
    let colors = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let id = ui.id().with(&info.id);
    let play_rect = Rect::from_min_size(rect.min, vec2(36.0, ROW));
    let star_rect = Rect::from_min_size(rect.right_top() - vec2(34.0, 0.0), vec2(34.0, ROW));
    let body = Rect::from_min_max(play_rect.right_top(), star_rect.left_bottom());
    let play = ui.interact(
        play_rect,
        id.with("play"),
        if flags.can_preview {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let name = ui.interact(body, id.with("name"), Sense::click());
    let star = ui.interact(star_rect, id.with("star"), Sense::click());
    let hovered = play.hovered() || name.hovered() || star.hovered();
    let hover = ui.ctx().animate_bool(id.with("hover"), hovered);
    let selected = ui.ctx().animate_bool(id.with("chosen"), flags.selected);
    let fill = colors
        .surface
        .lerp_to_gamma(colors.control, hover)
        .lerp_to_gamma(colors.selected, selected);
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    for control in [&play, &name, &star] {
        if control.has_focus() {
            painter.rect_stroke(
                control.rect.shrink(1.0),
                CONTROL_RADIUS,
                Stroke::new(1.2_f32, colors.accent),
                StrokeKind::Inside,
            );
        }
    }
    let center = play_rect.center();
    let ink = if !flags.can_preview {
        colors.muted.gamma_multiply(0.48)
    } else if play.hovered() || flags.playing || flags.selected {
        colors.accent
    } else {
        colors.muted
    };
    if flags.playing {
        painter.rect_filled(Rect::from_center_size(center, vec2(11.0, 11.0)), 2, ink);
    } else {
        painter.add(egui::Shape::convex_polygon(
            vec![
                center + vec2(-4.0, -6.0),
                center + vec2(6.0, 0.0),
                center + vec2(-4.0, 6.0),
            ],
            ink,
            Stroke::NONE,
        ));
    }
    let text = ui.painter_at(body.shrink2(vec2(2.0, 0.0)));
    text.text(
        body.left_center() + vec2(2.0, -9.0),
        Align2::LEFT_CENTER,
        &info.name,
        FontId::proportional(14.0),
        colors.text,
    );
    let detail = info.tags.iter().find(|tag| {
        tag.as_str() != "studio"
            && !tag.eq_ignore_ascii_case(&info.category)
            && !tag.eq_ignore_ascii_case(&info.name)
    });
    let subtitle = detail.map_or_else(
        || info.category.clone(),
        |tag| format!("{}  ·  {tag}", info.category),
    );
    text.text(
        body.left_center() + vec2(2.0, 10.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(12.0),
        colors.muted,
    );
    let center = star_rect.center();
    let points: [Pos2; 10] = std::array::from_fn(|i| {
        center
            + Vec2::angled(std::f32::consts::PI * (i as f32 / 5.0 - 0.5))
                * if i % 2 == 0 { 8.0 } else { 3.9 }
    });
    let star_ink = if flags.starred {
        colors.cycle
    } else if star.hovered() {
        colors.text
    } else {
        colors.muted
    };
    if flags.starred {
        // The star is concave. Triangulate each point rather than filling its convex hull.
        for i in 0..5 {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center,
                    points[(2 * i + 9) % 10],
                    points[2 * i],
                    points[(2 * i + 1) % 10],
                ],
                star_ink,
                Stroke::NONE,
            ));
        }
    }
    painter.add(egui::Shape::closed_line(
        points.to_vec(),
        Stroke::new(1.3_f32, star_ink),
    ));
    play.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            flags.can_preview,
            format!("Preview {}", info.name),
        )
    });
    name.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            flags.selected,
            &info.name,
        )
    });
    star.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            flags.starred,
            format!("Favorite {}", info.name),
        )
    });
    let tip = if !flags.can_preview {
        "Preview unavailable"
    } else if flags.playing {
        "Stop preview"
    } else {
        "Preview phrase"
    };
    if play.on_hover_text(tip).clicked() && flags.can_preview {
        return Some(BrowserAction::Preview);
    }
    if star
        .on_hover_text(if flags.starred {
            "Remove from favorites"
        } else {
            "Add to favorites"
        })
        .clicked()
    {
        return Some(BrowserAction::Star);
    }
    let name = name.on_hover_text(format!(
        "{}\n{}\nDouble-click to use this sound.",
        info.name, info.description
    ));
    if name.double_clicked() {
        Some(BrowserAction::Use)
    } else if name.clicked() {
        Some(BrowserAction::Select)
    } else {
        None
    }
}

/// Draw the audition's actual MIDI events, including its velocities and silent tail.
/// The cursor shares the preview transport's beat clock, not a UI timer.
fn phrase_strip(ui: &mut egui::Ui, phrase: &Project, beat: Option<f64>, compact: bool) {
    let Some(clip) = phrase.tracks.first().and_then(|t| t.clips.first()) else {
        return;
    };
    let duration = (phrase.length_bars as f32 * 4.0).max(1.0);
    let minimum = clip.notes.iter().map(|n| n.pitch).min().unwrap_or(0);
    let maximum = clip.notes.iter().map(|n| n.pitch).max().unwrap_or(minimum);
    let colors = palette(ui.ctx());
    let height = if compact { 31.0 } else { 46.0 };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, MEDIA_RADIUS, colors.field);
    let inner = rect.shrink2(vec2(8.0, 6.0));
    let x_for = |at: f64| inner.left() + inner.width() * (at as f32 / duration).clamp(0.0, 1.0);
    for tick in 1..duration as i32 {
        let x = x_for(f64::from(tick));
        let line = if tick % 4 == 0 {
            colors.major
        } else {
            colors.line
        };
        painter.line_segment(
            [pos2(x, inner.top()), pos2(x, inner.bottom())],
            Stroke::new(0.7_f32, line),
        );
    }
    for note in &clip.notes {
        let start = clip.start + note.start;
        let end = start + note.duration;
        let y = if maximum == minimum {
            inner.center().y
        } else {
            inner.bottom()
                - 1.5
                - (note.pitch - minimum) as f32 / (maximum - minimum) as f32
                    * (inner.height() - 3.0)
        };
        let active = beat.is_some_and(|b| start <= b && b < end);
        let color = if active {
            colors.cycle
        } else {
            colors.accent.gamma_multiply(0.48 + note.velocity * 0.52)
        };
        painter.rect_filled(
            Rect::from_center_size(
                pos2((x_for(start) + x_for(end)) * 0.5, y),
                vec2(
                    (x_for(end) - x_for(start) - 1.0).max(2.0),
                    if active { 3.5 } else { 2.5 },
                ),
            ),
            1,
            color,
        );
    }
    if let Some(b) = beat {
        let x = x_for(b);
        painter.line_segment(
            [pos2(x, rect.top() + 2.0), pos2(x, rect.bottom() - 2.0)],
            Stroke::new(1.3_f32, colors.text),
        );
    }
    response.on_hover_text(format!(
        "Preview phrase · {} notes · {:.0} BPM",
        clip.notes.len(),
        phrase.tempo
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_is_curated_and_legacy_favorites_stay_accessible() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("favorites.json");
        let legacy = "factory.dusk-wash.10";
        std::fs::write(
            &file,
            serde_json::to_vec(&[legacy, "unknown.user.preset"]).unwrap(),
        )
        .unwrap();
        let mut library = LibraryState::new(file.clone());
        assert_eq!(library.filtered.len(), dawwny_core::studio_catalog().len());
        assert!(!library.filtered.is_empty());
        let catalog = dawwny_core::sound_catalog();
        assert!(
            library
                .filtered
                .iter()
                .all(|&i| catalog[i].id.starts_with("studio."))
        );
        library.query = "NYLON guitar".into();
        library.filter();
        assert_eq!(catalog[library.selected.unwrap()].id, "studio.nylon");
        library.category = "Bass".into();
        library.filter();
        assert!(library.selected.is_none());
        assert!(library.phrase.is_none());
        library.category.clear();
        library.query.clear();
        library.favorite("studio.felt");
        library.only_favorites = true;
        library.filter();
        assert_eq!(library.filtered.len(), 2);
        assert!(library.filtered.iter().any(|&i| catalog[i].id == legacy));
        library.favorite("studio.felt");
        assert_eq!(catalog[library.selected.unwrap()].id, legacy);
        let saved = LibraryState::new(file);
        assert!(saved.favorites.contains(legacy));
        assert!(saved.favorites.contains("unknown.user.preset"));
    }

    #[test]
    fn invalid_favorites_are_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("favorites.json");
        std::fs::write(&file, b"not valid json").unwrap();
        let mut library = LibraryState::new(file.clone());
        library.favorite("studio.felt");
        assert!(library.error.is_some());
        assert_eq!(std::fs::read(&file).unwrap(), b"not valid json");
    }

    #[test]
    fn rendered_browser_double_click_applies_one_patch_at_both_window_sizes() {
        for (size, theme) in [
            (vec2(940.0, 580.0), egui::Theme::Light),
            (vec2(1440.0, 900.0), egui::Theme::Dark),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
            let original = app.project.clone();
            let ctx = egui::Context::default();
            crate::views::theme(&ctx);
            let render = |app: &mut Studio, time, events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        system_theme: Some(theme),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        app.header(ctx);
                        app.footer(ctx);
                        app.library_panel(ctx);
                    },
                )
            };
            let _ = render(&mut app, 0.0, vec![]);
            let frame = render(&mut app, 0.03, vec![]);
            let label = |name: &str| {
                frame
                    .shapes
                    .iter()
                    .find_map(|shape| {
                        if let egui::Shape::Text(t) = &shape.shape
                            && t.galley.text() == name
                        {
                            let rect = Rect::from_min_size(t.pos, t.galley.size());
                            assert!(
                                shape.clip_rect.expand(1.0).contains_rect(rect),
                                "{name} clipped at {size:?}"
                            );
                            Some(rect)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| panic!("Missing {name} at {size:?}"))
            };
            let point = label("Nylon fingerstyle").center();
            assert!(label("Use sound").top() > point.y);
            for (time, pressed) in [(0.1, true), (0.12, false), (0.2, true), (0.22, false)] {
                let _ = render(
                    &mut app,
                    time,
                    vec![
                        egui::Event::PointerMoved(point),
                        egui::Event::PointerButton {
                            pos: point,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
                if time < 0.2 {
                    assert_eq!(app.project, original);
                    assert!(app.pending.is_none());
                }
            }
            assert_eq!(
                app.project.tracks[0].patch.synth.model,
                Some(dawwny_core::VoiceModel::Nylon)
            );
            assert_eq!(app.project.tracks[0].clips, original.tracks[0].clips);
            assert_eq!(app.pending.as_ref(), Some(&original));
        }
    }
    #[test]
    fn browsing_does_not_move_transport_and_applying_is_undoable() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
        app.seek(3.25);
        let original = app.project.clone();
        let index = dawwny_core::studio_catalog()
            .iter()
            .position(|s| s.id == "studio.nylon")
            .unwrap();
        app.library.select(Some(index));
        dawwny_core::validate(app.library.phrase.as_ref().unwrap()).unwrap();
        app.preview_sound(index);
        assert_eq!(app.position(), 3.25);
        assert_eq!(app.project, original);
        assert!(app.pending.is_none());
        app.load_sound("studio.nylon");
        assert_eq!(app.project.tracks[0].clips, original.tracks[0].clips);
        assert_eq!(
            app.project.tracks[0].patch.synth.model,
            Some(dawwny_core::VoiceModel::Nylon)
        );
        assert!(app.commit());
        app.history(false);
        assert_eq!(app.project.tracks, original.tracks);
    }

    #[test]
    fn reopening_an_existing_session_never_replaces_its_instrument() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.json");
        let mut old = dawwny_core::demo_project();
        old.tracks[0].instrument = Instrument::Synth;
        old.tracks[0].patch = dawwny_core::sound_preset("factory.dusk-wash.10")
            .unwrap()
            .patch;
        dawwny_core::save_project(&path, &old).unwrap();
        let before = std::fs::read(&path).unwrap();
        let app = Studio::new(path.clone(), true).unwrap();
        assert_eq!(app.project.tracks, old.tracks);
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}
