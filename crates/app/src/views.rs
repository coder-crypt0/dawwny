use crate::studio::{EditorTab, READY_STATUS, Studio};
use dawwny_core::{Instrument, Note, Project};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use crate::design::*;

pub fn theme(ctx: &egui::Context) {
    // Bind semantic roles to both styles once; switching the OS theme also updates custom paint.
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let colors = Palette::for_theme(mode);
        let mut style = mode.default_style();
        style.visuals.panel_fill = colors.bg;
        style.visuals.window_fill = colors.panel;
        style.visuals.extreme_bg_color = colors.field;
        style.visuals.override_text_color = Some(colors.text);
        style.visuals.selection.bg_fill = colors.selected;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent);
        style.visuals.widgets.inactive.bg_fill = colors.control;
        style.visuals.widgets.inactive.weak_bg_fill = colors.control;
        style.visuals.widgets.hovered.bg_fill = colors.hover;
        style.visuals.widgets.active.bg_fill = colors.selected;
        style.visuals.weak_text_color = Some(colors.muted);
        style.visuals.widgets.hovered.weak_bg_fill = colors.hover;
        style.visuals.widgets.active.weak_bg_fill = colors.selected;
        style.visuals.widgets.open.weak_bg_fill = colors.selected;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, colors.muted);
        style.visuals.hyperlink_color = colors.accent;
        style.visuals.warn_fg_color = colors.cycle;
        style.visuals.error_fg_color = colors.error;
        style.spacing.interact_size = Vec2::new(38.0, 30.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(21.0));
        style.visuals.window_corner_radius = egui::CornerRadius::same(WINDOW_RADIUS);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(SURFACE_RADIUS);
        for widget in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
            widget.bg_stroke = Stroke::NONE;
        }
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, colors.line);
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(11.0, 6.0);
        style.visuals.slider_trailing_fill = true;
        ctx.set_style_of(mode, style);
    }
    // Use the user's installed interface font; no proprietary font is redistributed.
    if cfg!(windows)
        && let Ok(windows) = std::env::var("WINDIR")
        && let Ok(bytes) = std::fs::read(std::path::Path::new(&windows).join("Fonts/segoeui.ttf"))
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("system-ui".into(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "system-ui".into());
        ctx.set_fonts(fonts);
    }
}
pub fn instrument_name(i: Instrument) -> &'static str {
    match i {
        Instrument::Synth => "Dawn synth",
        Instrument::Keys => "Keys",
        Instrument::Pad => "Pad",
        Instrument::Bass => "Bass",
        Instrument::Lead => "Lead",
        Instrument::Drums => "Drums",
        Instrument::Sampler => "Sample instrument",
    }
}
fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn voice_name<'a>(
    track: &dawwny_core::Track,
    bank: Option<&'a dawwny_audio::SampleBank>,
) -> std::borrow::Cow<'a, str> {
    if track.instrument == Instrument::Sampler
        && let Some(sample) = &track.patch.sample
    {
        if let Some(preset) = bank
            .filter(|b| b.file == std::path::Path::new(&sample.file))
            .and_then(|bank| {
                bank.presets
                    .iter()
                    .find(|p| p.bank == sample.bank && p.program == sample.program)
            })
            && !preset.name.eq_ignore_ascii_case(&track.name)
        {
            return std::borrow::Cow::Borrowed(&preset.name);
        }
        return format!("SF2 · {} / {:03}", sample.bank, sample.program).into();
    }
    if track.instrument == Instrument::Synth
        && let Some(model) = track.patch.synth.model
    {
        if track.name.eq_ignore_ascii_case(model.name()) {
            "Dawn · Modeled".into()
        } else {
            model.name().into()
        }
    } else {
        instrument_name(track.instrument).into()
    }
}

fn single_line(painter: &egui::Painter, at: Pos2, text: &str, width: f32, size: f32, ink: Color32) {
    if width < size {
        return;
    }
    let mut job =
        egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(size), ink, width);
    job.wrap.max_rows = 1;
    let galley = painter.layout_job(job);
    painter.galley(at - Vec2::new(0.0, galley.size().y * 0.5), galley, ink);
}

fn caption(ui: &mut egui::Ui, s: &str) {
    let colors = palette(ui.ctx());
    ui.label(egui::RichText::new(s).size(12.0).color(colors.muted));
}
fn note_name(n: u8) -> String {
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", names[n as usize % 12], n as i16 / 12 - 1)
}

impl Studio {
    pub fn header(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ctx.content_rect().width() < 1100.0 { ui.spacing_mut().button_padding.x = 6.0; ui.spacing_mut().item_spacing.x = 5.0; }
                    ui.allocate_ui_with_layout(
                        Vec2::new(if ctx.content_rect().width() < 1100.0 { 148.0 } else { 210.0 }, 54.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.label(
                                egui::RichText::new("dawwny")
                                    .size(19.0)
                                    .color(colors.accent)
                                    .strong(),
                            );
                            let mut title_job = egui::text::LayoutJob::simple(self.project.name.clone(), FontId::proportional(14.0), colors.text, ui.available_width() - 44.0);
                            title_job.wrap.max_rows = 1;
                            let title = ui.painter().layout_job(title_job);
                            let chevron = egui::Atom::custom(ui.id().with("project_chevron"), Vec2::new(10.0, 10.0));
                            let menu = ui.menu_button((title, chevron), |ui| {
                                if ui.button("New session").clicked() {
                                    self.new_document(Project::default());
                                    ui.close();
                                }
                                if ui.button("Open project / MIDI…    Ctrl+O").clicked() {
                                    self.open();
                                    ui.close();
                                }
                                if ui.button("Save    Ctrl+S").clicked() {
                                    self.commit();
                                    ui.close();
                                }
                                if ui.button("Save a copy…").clicked() {
                                    self.save_as();
                                    ui.close();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        !self.undo.is_empty() || self.pending.is_some(),
                                        egui::Button::new("Undo    Ctrl+Z"),
                                    )
                                    .clicked()
                                {
                                    self.history(false);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        !self.redo.is_empty(),
                                        egui::Button::new("Redo    Ctrl+Y"),
                                    )
                                    .clicked()
                                {
                                    self.history(true);
                                    ui.close();
                                }
                                ui.separator();
                                let mut bars = self.project.length_bars;
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut bars)
                                            .range(1..=256)
                                            .prefix("Length: ")
                                            .suffix(" bars"),
                                    )
                                    .changed()
                                {
                                    self.edit(|p| p.length_bars = bars);
                                }
                                ui.label("Time signature: 4 / 4");
                                if ui.button("Open Velvet Dawn demo").clicked() {
                                    self.new_document(dawwny_core::studio_project());
                                    ui.close();
                                }
                                if self.appearance.menu(ui) {
                                    self.appearance.apply(ctx);
                                    if let Err(e) = dawwny_core::default_data_directory()
                                        .and_then(|dir| self.appearance.save(&dir.join("appearance.json")))
                                    {
                                        self.fail(format!("Appearance changed but could not be saved: {e}"));
                                    }
                                }
                                if ui.button("Studio guide").clicked() {
                                    self.show_help = true;
                                    ui.close();
                                }
                                if ui.button("About dawwny & licenses").clicked() {
                                    self.show_about = true;
                                    ui.close();
                                }
                            });
                            let point = menu.response.rect.right_center() - Vec2::new(ui.spacing().button_padding.x + 5.0, 0.0);
                            let direction = if menu.inner.is_some() { -1.0 } else { 1.0 };
                            menu.response.on_hover_text(&self.project.name);
                            ui.painter().add(egui::Shape::line(
                                vec![point + Vec2::new(-4.0, -2.0 * direction),
                                     point + Vec2::new(0.0, 2.0 * direction),
                                     point + Vec2::new(4.0, -2.0 * direction)],
                                Stroke::new(1.5_f32, colors.muted),
                            ));
                        },
                    );
                    egui::Frame::new()
                        .fill(colors.panel)
                        .corner_radius(SURFACE_RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(egui::Button::new("■").min_size(Vec2::new(40.0, 34.0)))
                                    .on_hover_text("Stop and return to start")
                                    .clicked()
                                {
                                    self.stop();
                                }
                                let playing = self.playing();
                                let action = if playing { "Pause" } else { "Play" };
                                let play = ui.add(
                                    egui::Button::new("")
                                        .fill(colors.accent)
                                        .corner_radius(CONTROL_RADIUS)
                                        .min_size(Vec2::new(40.0, 34.0)),
                                );
                                play.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, action));
                                let center = play.rect.center();
                                if playing {
                                    for x in [-3.3, 3.3] {
                                        ui.painter().rect_filled(
                                            Rect::from_center_size(center + Vec2::new(x, 0.0), Vec2::new(3.2, 14.0)),
                                            1.0,
                                            colors.bg,
                                        );
                                    }
                                } else {
                                    ui.painter().add(egui::Shape::convex_polygon(
                                        vec![center + Vec2::new(-4.5, -7.0),
                                             center + Vec2::new(7.0, 0.0),
                                             center + Vec2::new(-4.5, 7.0)],
                                        colors.bg,
                                        Stroke::NONE,
                                    ));
                                }
                                if play.on_hover_text(format!("{action} · Space")).clicked() {
                                    self.toggle_play();
                                }
                                let recording = self.recording();
                                let record = ui.add(
                                    egui::Button::new("")
                                        .fill(if recording { colors.record } else { colors.control })
                                        .min_size(Vec2::new(40.0, 34.0))
                                );
                                record.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, recording, "Record"));
                                if recording {
                                    ui.painter().rect_filled(Rect::from_center_size(record.rect.center(), Vec2::splat(11.0)), 2.0, colors.bg);
                                } else {
                                    ui.painter().circle_filled(record.rect.center(), 5.5, colors.record);
                                }
                                if record.on_hover_text("Record selected instrument · R · starts a linear take; cycle is disabled")
                                    .clicked() { self.toggle_recording(); }
                                let cycle_tip = self.project.cycle.map_or_else(
                                    || "Cycle whole song · C".to_owned(),
                                    |range| {
                                        format!(
                                            "Cycle bars {:.2}–{:.2} · C",
                                            range.start / 4.0 + 1.0,
                                            range.end / 4.0
                                        )
                                    },
                                );
                                let cycle_button = egui::Button::new(
                                    egui::RichText::new("↻").size(18.0).color(if self.looped {
                                        colors.bg
                                    } else {
                                        colors.muted
                                    }),
                                )
                                .fill(if self.looped { colors.cycle } else { colors.control })
                                .min_size(Vec2::new(40.0, 34.0));
                                if ui.add(cycle_button).on_hover_text(cycle_tip).clicked() {
                                    self.toggle_cycle();
                                }
                                let mut click = self.project.metronome;
                                let response = ui.add(egui::Button::new(
                                    egui::RichText::new("Click").size(12.0).color(if click.enabled { colors.bg } else { colors.muted })
                                ).fill(if click.enabled { colors.accent } else { colors.control })
                                    .corner_radius(CONTROL_RADIUS).min_size(Vec2::new(48.0, 34.0)))
                                    .on_hover_text("Metronome · Ctrl+Shift+M · Right-click for level");
                                if response.clicked() { click.enabled = !click.enabled; }
                                response.context_menu(|ui| {
                                    ui.label(egui::RichText::new("Metronome").strong());
                                    ui.checkbox(&mut click.enabled, "Enable click");
                                    ui.add(egui::Slider::new(&mut click.gain, 0.0..=1.0).text("Level"));
                                    ui.label(egui::RichText::new("Accents beat one in 4/4. Follows master level; excluded from exports.").size(12.0).color(colors.muted));
                                });
                                if click != self.project.metronome {
                                    self.edit(|project| project.metronome = click);
                                }
                                ui.add_space(6.0);
                                let position = self.position();
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:03}  {:02}  {:02}",
                                            position as u32 / 4 + 1,
                                            position as u32 % 4 + 1,
                                            (position.fract() * 100.0) as u32
                                        ))
                                        .monospace()
                                        .size(18.0),
                                    );
                                    caption(ui, "BAR     BEAT    TICK");
                                });
                                ui.separator();
                                let mut tempo = self.project.tempo;
                                ui.vertical(|ui| {
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut tempo)
                                                .range(30.0..=300.0)
                                                .speed(0.1)
                                                .fixed_decimals(1),
                                        )
                                        .changed()
                                    {
                                        self.edit(|p| p.tempo = tempo);
                                    }
                                    caption(ui, "BPM   ·   4/4");
                                });
                            });
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .selectable_label(self.keyboard.open, "Keys")
                            .on_hover_text("Musical typing and MIDI input · Ctrl+K")
                            .clicked()
                        {
                            self.keyboard.open = !self.keyboard.open;
                        }
                        ui.menu_button("Export", |ui| {
                            if self.export_job.is_some() {
                                ui.disable();
                            }
                            if ui.button("WAV · 24-bit / 48 kHz").clicked() {
                                self.export(true);
                                ui.close();
                            }
                            if ui.button("MIDI sequence").clicked() {
                                self.export(false);
                                ui.close();
                            }
                        });
                        if ui
                            .selectable_label(self.show_agents, "MCP")
                            .on_hover_text("Agent connection")
                            .clicked()
                        {
                            self.show_agents = !self.show_agents;
                            if self.show_agents && ctx.content_rect().width() < 1300.0 {
                                self.show_library = false;
                            }
                        }
                        if ui
                            .selectable_label(self.show_library, "Sounds")
                            .on_hover_text("Sound library · L")
                            .clicked()
                        {
                            self.show_library = !self.show_library;
                            if self.show_library && ctx.content_rect().width() < 1300.0 {
                                self.show_agents = false;
                            }
                        }
                    });
                });
            });
    }

    pub fn footer(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(colors.panel)
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status = if self.status != READY_STATUS {
                        self.status.as_str()
                    } else if self.recording() {
                        "Recording · R to finish"
                    } else if self.playing() {
                        "Playing · Space to pause"
                    } else if self
                        .preview
                        .as_ref()
                        .is_some_and(|audio| audio.is_playing())
                    {
                        "Auditioning"
                    } else {
                        READY_STATUS
                    };
                    ui.label(egui::RichText::new(status).size(12.0).color(if self.error {
                        colors.error
                    } else {
                        colors.muted
                    }));
                    if self.conflict && ui.small_button("Save copy").clicked() {
                        self.save_as();
                    }
                    if self.conflict && ui.small_button("Reload disk version").clicked() {
                        self.reload();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let peak = self
                            .preview
                            .as_ref()
                            .filter(|a| a.is_playing())
                            .or(self.audio.as_ref())
                            .map_or(0.0, |a| a.peak())
                            .clamp(0.0, 1.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(70.0, 6.0), Sense::hover());
                        ui.painter().rect_filled(r, 3.0, colors.line);
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min, Vec2::new(r.width() * peak, 6.0)),
                            3.0,
                            colors.accent,
                        );
                        caption(
                            ui,
                            if self.preview.as_ref().is_some_and(|p| p.is_playing()) {
                                "PREVIEW"
                            } else if self.playing() {
                                "NATIVE AUDIO"
                            } else {
                                "LOCAL STUDIO"
                            },
                        );
                    });
                });
            });
    }

    pub fn agent_panel(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        egui::SidePanel::right("agents").default_width(238.0).width_range(218.0..=350.0)
            .frame(egui::Frame::new().fill(colors.panel).corner_radius(SURFACE_RADIUS).outer_margin(8).inner_margin(16)).show(ctx,|ui|{
            egui::ScrollArea::vertical().show(ui,|ui|{
                caption(ui,"LOCAL MCP"); ui.add_space(6.0); ui.heading("Agent connection");
                ui.add_space(8.0); ui.label("Connect your AI through the local MCP server. Every edit appears in this session.");
                ui.add_space(16.0); ui.separator(); ui.add_space(10.0);
                caption(ui,"CURRENT SESSION"); ui.label(egui::RichText::new(&self.project.name).strong());
                caption(ui,&format!("Revision {} · {} notes",self.project.revision,self.project.tracks.iter().flat_map(|t|&t.clips).map(|c|c.notes.len()).sum::<usize>()));
                if let Some(rev)=self.last_external_revision{ui.label(egui::RichText::new(format!("External revision {rev} received")).color(colors.accent).size(12.0));}
                ui.add_space(12.0);
                if ui.button("Copy MCP configuration").clicked(){
                    let executable=std::env::current_exe().unwrap_or_default();
                    let project=std::fs::canonicalize(self.store.path()).unwrap_or_else(|_|self.store.path().to_path_buf());
                    let exports=project.parent().unwrap_or(std::path::Path::new(".")).join("exports");
                    let config=serde_json::json!({"mcpServers":{"dawwny":{"command":executable,"args":["--mcp","--project",project,"--export-dir",exports]}}});
                    ctx.copy_text(serde_json::to_string_pretty(&config).unwrap_or_default());
                    self.status="MCP configuration copied. Add it to your agent client's MCP servers.".into();
                }
                if ui.button("Copy session path").clicked(){ctx.copy_text(std::fs::canonicalize(self.store.path()).unwrap_or_else(|_|self.store.path().to_path_buf()).display().to_string());}
                ui.add_space(12.0);caption(ui,"TRY WITH YOUR AGENT");
                ui.label(egui::RichText::new("“Read this session. Add a soft bass part that follows the chords, with a little variation in the last four bars.”").italics().color(colors.text));
                ui.add_space(18.0);ui.separator();ui.add_space(12.0);
                caption(ui,"MUSICAL TOOLS");
                for (a,b) in [("Read & arrange","Tracks, clips, notes, tempo"),("Shape sounds","Envelope, filter, reverb, delay"),("Mix & export","Gain, pan, mute, MIDI and WAV")] {
                    ui.label(egui::RichText::new(a).strong());caption(ui,b);ui.add_space(5.0);
                }
                ui.add_space(12.0);ui.label(egui::RichText::new("No model runs inside dawwny. Your MCP client controls the connection.").size(12.0).color(colors.muted));
                ui.add_space(20.0);caption(ui,"NATIVE PLUGINS");
                ui.label("VST3 hosting is planned. This build uses its own small synthesizer engine.");
                if let Some(audio)=&self.audio{ui.add_space(20.0);caption(ui,"AUDIO OUTPUT");ui.label(egui::RichText::new(audio.device_name()).size(12.0).color(colors.muted));}
            });
        });
    }

    pub fn arrangement(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.panel)
                    .corner_radius(SURFACE_RADIUS)
                    .outer_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 4,
                    })
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                let timeline_width = ui.available_width();
                if self.fit_timeline {
                    self.zoom = ((timeline_width - 190.0)
                        / (84.0 * self.project.length_bars as f32))
                        .clamp(0.02, 3.0);
                }
                ui.horizontal(|ui| {
                    if timeline_width > 550.0 {
                        caption(ui, "ARRANGEMENT");
                        ui.add_space(12.0);
                    }
                    ui.menu_button("+ Track", |ui| {
                        for inst in [
                            Instrument::Synth,
                            Instrument::Keys,
                            Instrument::Pad,
                            Instrument::Bass,
                            Instrument::Lead,
                            Instrument::Drums,
                        ] {
                            if ui.button(instrument_name(inst)).clicked() {
                                self.add_track(inst);
                                ui.close();
                            }
                        }
                    });
                    if ui
                        .button("Sections")
                        .on_hover_text("Edit song sections and cycle ranges")
                        .clicked()
                    {
                        self.show_sections = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Slider::new(&mut self.zoom, 0.02..=3.0)
                                    .logarithmic(true)
                                    .show_value(false)
                                    .text("Zoom"),
                            )
                            .changed()
                        {
                            self.fit_timeline = false;
                        }
                        if ui.button("Fit").clicked() {
                            self.fit_timeline = true;
                        }
                    });
                });
                ui.add_space(8.0);
                let header = 190.0;
                let bar_width = 84.0 * self.zoom;
                let beat_width = bar_width / 4.0;
                let row_h = 58.0;
                let total_w = header + bar_width * self.project.length_bars as f32;
                let total_h = 54.0 + row_h * self.project.tracks.len() as f32;
                let mut select = None;
                let mut moved = None;
                let mut new_clip = None;
                let mut mix = None;
                let mut seek = None;
                let mut cycle_section = None;
                egui::ScrollArea::both()
                    .id_salt("arrange_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(
                                total_w.max(ui.available_width()),
                                total_h.max(ui.available_height()),
                            ),
                            Sense::click(),
                        );
                        let painter = ui.painter_at(rect);
                        let origin = rect.min;
                        let ruler = Rect::from_min_max(
                            Pos2::new(origin.x + header, origin.y + 25.0),
                            Pos2::new(rect.right(), origin.y + 54.0),
                        );
                        let ruler_response = ui
                            .interact(
                                ruler,
                                ui.id().with("playhead_ruler"),
                                Sense::click_and_drag(),
                            )
                            .on_hover_text("Click or drag to move the playhead")
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if (ruler_response.clicked() || ruler_response.dragged())
                            && let Some(p) = ruler_response.interact_pointer_pos()
                        {
                            seek = Some(
                                ((p.x - origin.x - header) as f64 / beat_width as f64)
                                    .clamp(0.0, self.project.length_bars as f64 * 4.0),
                            );
                        }
                        painter.rect_filled(rect, SURFACE_RADIUS, colors.bg);
                        painter.rect_filled(
                            Rect::from_min_size(origin, Vec2::new(rect.width(), 54.0)),
                            egui::CornerRadius {
                                nw: SURFACE_RADIUS,
                                ne: SURFACE_RADIUS,
                                sw: 0,
                                se: 0,
                            },
                            colors.panel,
                        );
                        painter.text(
                            origin + Vec2::new(12.0, 27.0),
                            Align2::LEFT_CENTER,
                            "TRACKS",
                            FontId::proportional(12.0),
                            colors.muted,
                        );
                        if self.looped
                            && let Some(range) = self.project.cycle
                        {
                            let left = origin.x + header + range.start as f32 * beat_width;
                            let right = origin.x + header + range.end as f32 * beat_width;
                            let band = Rect::from_min_max(
                                Pos2::new(left, origin.y + 25.0),
                                Pos2::new(right, rect.bottom()),
                            );
                            painter.rect_filled(
                                band,
                                MEDIA_RADIUS,
                                colors.cycle.gamma_multiply(0.07),
                            );
                            painter.rect_filled(
                                Rect::from_min_max(band.min, Pos2::new(right, origin.y + 54.0)),
                                MEDIA_RADIUS,
                                colors.cycle.gamma_multiply(0.16),
                            );
                            for x in [left, right] {
                                painter.line_segment(
                                    [Pos2::new(x, origin.y + 25.0), Pos2::new(x, rect.bottom())],
                                    Stroke::new(1.0_f32, colors.cycle.gamma_multiply(0.6)),
                                );
                            }
                        }
                        for (index, section) in self.project.sections.iter().enumerate() {
                            let x = origin.x + header + section.start_bar as f32 * bar_width;
                            let r = Rect::from_min_size(
                                Pos2::new(x, origin.y),
                                Vec2::new(
                                    (section.length_bars as f32 * bar_width - 2.0).max(4.0),
                                    23.0,
                                ),
                            );
                            let cycling =
                                self.looped && self.project.cycle == Some(section.cycle_range());
                            let selected = self.selected_section == Some(index);
                            let response = ui
                                .put(
                                    r,
                                    egui::Button::new(
                                        egui::RichText::new(&section.name)
                                            .size(12.0)
                                            .color(if cycling { colors.bg } else { colors.text }),
                                    )
                                    .fill(if cycling {
                                        colors.cycle
                                    } else if selected {
                                        colors.selected
                                    } else {
                                        colors.control
                                    })
                                    .corner_radius(MEDIA_RADIUS)
                                    .truncate(),
                                )
                                .on_hover_text(format!(
                                    "{} · bars {}–{}\nDouble-click to cycle",
                                    section.name,
                                    section.start_bar + 1,
                                    section.start_bar + section.length_bars
                                ));
                            if response.clicked() {
                                self.selected_section = Some(index);
                            }
                            if response.double_clicked() {
                                cycle_section = Some(index);
                            }
                            response.context_menu(|ui| {
                                if ui.button("Cycle section").clicked() {
                                    cycle_section = Some(index);
                                    ui.close();
                                }
                                if ui.button("Edit sections…").clicked() {
                                    self.show_sections = true;
                                    ui.close();
                                }
                            });
                        }
                        for bar in 0..=self.project.length_bars {
                            let x = origin.x + header + bar as f32 * bar_width;
                            painter.line_segment(
                                [Pos2::new(x, origin.y + 27.0), Pos2::new(x, rect.bottom())],
                                Stroke::new(1.0_f32, colors.line),
                            );
                            if bar < self.project.length_bars
                                && bar % (40.0 / bar_width).ceil().max(1.0) as u32 == 0
                            {
                                painter.text(
                                    Pos2::new(x + 7.0, origin.y + 39.0),
                                    Align2::LEFT_CENTER,
                                    format!("{:02}", bar + 1),
                                    FontId::monospace(12.0),
                                    colors.muted,
                                );
                            }
                        }
                        let any_solo = self.project.tracks.iter().any(|track| track.solo);
                        let mut clip_hit = false;
                        for (ti, track) in self.project.tracks.iter().enumerate() {
                            let y = origin.y + 54.0 + ti as f32 * row_h;
                            let row = Rect::from_min_size(
                                Pos2::new(origin.x, y),
                                Vec2::new(rect.width(), row_h),
                            );
                            if ti == self.selected_track {
                                painter.rect_filled(
                                    row.shrink(2.0),
                                    CONTROL_RADIUS,
                                    colors.surface,
                                );
                            }
                            painter.line_segment(
                                [row.left_bottom(), row.right_bottom()],
                                Stroke::new(1.0_f32, colors.line),
                            );
                            let c = color(track.color);
                            let inaudible = track.mute || (any_solo && !track.solo);
                            painter.rect_filled(
                                Rect::from_min_size(
                                    row.min + Vec2::new(0.0, 11.0),
                                    Vec2::new(3.0, 44.0),
                                ),
                                2.0,
                                c,
                            );
                            let name_painter = ui.painter_at(Rect::from_min_size(
                                row.min,
                                Vec2::new(header - 4.0, 30.0),
                            ));
                            single_line(
                                &name_painter,
                                row.min + Vec2::new(13.0, 19.0),
                                &track.name,
                                header - 24.0,
                                14.0,
                                colors.text,
                            );
                            let voice = voice_name(track, self.samples.bank.as_deref());
                            single_line(
                                &painter,
                                row.min + Vec2::new(13.0, 43.0),
                                &voice,
                                header - 81.0,
                                12.0,
                                colors.muted,
                            );
                            let sr = Rect::from_min_size(
                                row.min + Vec2::new(2.0, 0.0),
                                Vec2::new(header - 65.0, row_h),
                            );
                            if ui
                                .interact(sr, ui.id().with(("track", ti)), Sense::click())
                                .on_hover_text(format!("{} · {voice}", track.name))
                                .clicked()
                            {
                                select = Some((ti, 0));
                            }
                            for (j, label, active) in [(0, "M", track.mute), (1, "S", track.solo)] {
                                let r = Rect::from_min_size(
                                    row.min + Vec2::new(header - 61.0 + j as f32 * 27.0, 31.0),
                                    Vec2::new(22.0, 23.0),
                                );
                                let active_color =
                                    if j == 0 { colors.cycle } else { colors.accent };
                                let response = ui
                                    .scope(|ui| {
                                        ui.spacing_mut().button_padding = Vec2::new(5.0, 3.0);
                                        ui.spacing_mut().interact_size = Vec2::new(22.0, 23.0);
                                        ui.put(
                                            r,
                                            egui::Button::new(
                                                egui::RichText::new(label).size(12.0).color(
                                                    if active { colors.bg } else { colors.muted },
                                                ),
                                            )
                                            .fill(if active {
                                                active_color
                                            } else {
                                                colors.control
                                            })
                                            .corner_radius(CONTROL_RADIUS),
                                        )
                                        .on_hover_text(
                                            if j == 0 { "Mute track" } else { "Solo track" },
                                        )
                                    })
                                    .inner;
                                if response.clicked() {
                                    mix = Some((ti, j, !active));
                                }
                            }
                            for (ci, clip) in track.clips.iter().enumerate() {
                                let r = Rect::from_min_size(
                                    Pos2::new(
                                        origin.x + header + clip.start as f32 * beat_width + 2.0,
                                        y + 6.0,
                                    ),
                                    Vec2::new(
                                        (clip.length as f32 * beat_width - 4.0).max(4.0),
                                        row_h - 12.0,
                                    ),
                                );
                                let sel = ti == self.selected_track && ci == self.selected_clip;
                                painter.rect_filled(
                                    r,
                                    MEDIA_RADIUS,
                                    c.gamma_multiply(if inaudible { 0.18 } else { 0.32 }),
                                );
                                painter.rect_filled(
                                    Rect::from_min_size(r.min, Vec2::new(r.width(), 19.0)),
                                    egui::CornerRadius {
                                        nw: MEDIA_RADIUS,
                                        ne: MEDIA_RADIUS,
                                        sw: 0,
                                        se: 0,
                                    },
                                    colors
                                        .bg
                                        .lerp_to_gamma(c, if inaudible { 0.19 } else { 0.35 }),
                                );
                                if sel {
                                    painter.rect_stroke(
                                        r,
                                        MEDIA_RADIUS,
                                        Stroke::new(1.5_f32, c),
                                        StrokeKind::Inside,
                                    );
                                }
                                let cp = ui.painter_at(r.shrink(4.0));
                                single_line(
                                    &cp,
                                    r.min + Vec2::new(7.0, 10.0),
                                    &clip.name,
                                    r.width() - 14.0,
                                    12.0,
                                    colors.text,
                                );
                                let min =
                                    clip.notes.iter().map(|n| n.pitch).min().unwrap_or(48) as f32;
                                let max =
                                    clip.notes.iter().map(|n| n.pitch).max().unwrap_or(72) as f32;
                                for n in &clip.notes {
                                    let x =
                                        r.left() + n.start as f32 / clip.length as f32 * r.width();
                                    let ny = r.bottom()
                                        - 6.0
                                        - (n.pitch as f32 - min) / (max - min).max(8.0) * 21.0;
                                    cp.rect_filled(
                                        Rect::from_min_size(
                                            Pos2::new(x, ny),
                                            Vec2::new(
                                                (n.duration as f32 / clip.length as f32
                                                    * r.width())
                                                .max(2.0),
                                                2.5,
                                            ),
                                        ),
                                        1.0,
                                        colors.track_ink(c).gamma_multiply(if track.mute {
                                            0.45
                                        } else {
                                            1.0
                                        }),
                                    );
                                }
                                let res = ui
                                    .interact(
                                        r,
                                        ui.id().with(("clip", ti, ci)),
                                        Sense::click_and_drag(),
                                    )
                                    .on_hover_text(format!(
                                        "{} · {:.1} beats · {} notes",
                                        clip.name,
                                        clip.length,
                                        clip.notes.len()
                                    ));
                                if res.hovered() {
                                    clip_hit = true;
                                }
                                if res.clicked() {
                                    select = Some((ti, ci));
                                }
                                if res.drag_started() {
                                    self.clip_drag = ui
                                        .input(|i| i.pointer.press_origin())
                                        .map(|origin| (ti, ci, clip.start, origin));
                                    select = Some((ti, ci));
                                }
                                if res.drag_stopped()
                                    && let Some((t, c, start, drag_origin)) = self.clip_drag.take()
                                {
                                    let delta =
                                        ui.input(|i| i.pointer.latest_pos()).unwrap_or(drag_origin)
                                            - drag_origin;
                                    let target = ((start + delta.x as f64 / beat_width as f64)
                                        / self.grid)
                                        .round()
                                        * self.grid;
                                    moved = Some((
                                        t,
                                        c,
                                        target.max(0.0).min(
                                            self.project.length_bars as f64 * 4.0 - clip.length,
                                        ),
                                    ));
                                }
                            }
                        }
                        if response.double_clicked()
                            && !clip_hit
                            && let Some(p) = response.interact_pointer_pos()
                        {
                            let ti = ((p.y - origin.y - 54.0) / row_h).floor() as usize;
                            if p.x > origin.x + header
                                && p.y > origin.y + 54.0
                                && ti < self.project.tracks.len()
                            {
                                let beat =
                                    ((p.x - origin.x - header) / bar_width).floor() as f64 * 4.0;
                                new_clip = Some((ti, beat));
                            }
                        }
                        {
                            let x = origin.x + header + self.position() as f32 * beat_width;
                            painter.rect_filled(
                                Rect::from_center_size(
                                    Pos2::new(x, origin.y + 28.5),
                                    Vec2::new(10.0, 7.0),
                                ),
                                3.0,
                                colors.accent,
                            );
                            painter.line_segment(
                                [Pos2::new(x, origin.y + 25.0), Pos2::new(x, rect.bottom())],
                                Stroke::new(1.5_f32, colors.accent),
                            );
                        }
                        if self.project.tracks.is_empty() {
                            painter.text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                "Add an instrument track to start composing.",
                                FontId::proportional(17.0),
                                colors.muted,
                            );
                        }
                    });
                if let Some((t, c)) = select {
                    self.selected_track = t;
                    self.selected_clip = c;
                    self.sync_audio();
                }
                if let Some(index) = cycle_section {
                    self.cycle_section(index);
                }
                if let Some(beat) = seek {
                    self.seek(beat);
                }
                if let Some((t, c, start)) = moved {
                    self.edit(|p| p.tracks[t].clips[c].start = start);
                }
                if let Some((t, j, v)) = mix {
                    self.edit(|p| {
                        if j == 0 {
                            p.tracks[t].mute = v
                        } else {
                            p.tracks[t].solo = v
                        }
                    });
                }
                if let Some((t, b)) = new_clip {
                    self.add_clip(t, b);
                }
            });
    }

    pub fn editor(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        let panel = if self.editor_expanded {
            egui::TopBottomPanel::bottom("editor_expanded")
                .exact_height((ctx.available_rect().height() - 8.0).max(230.0))
                .resizable(false)
        } else {
            egui::TopBottomPanel::bottom("editor")
                .default_height((ctx.available_rect().height() - 190.0).clamp(242.0, 290.0))
                .min_height(230.0)
                .max_height(650.0)
                .resizable(true)
        };
        panel
            .frame(
                egui::Frame::new()
                    .fill(colors.panel)
                    .corner_radius(SURFACE_RADIUS)
                    .outer_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 8,
                    })
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, EditorTab::Piano, "Piano roll");
                    ui.selectable_value(&mut self.tab, EditorTab::Sound, "Sound");
                    ui.selectable_value(&mut self.tab, EditorTab::Mixer, "Mixer");
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.editor_expanded {
                                "Collapse"
                            } else {
                                "Expand"
                            })
                            .on_hover_text("Use the full workspace for this editor")
                            .clicked()
                        {
                            self.editor_expanded = !self.editor_expanded;
                        }
                        if let Some(t) = self.project.tracks.get(self.selected_track) {
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&t.name)
                                                .color(colors.track_ink(color(t.color))),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&t.name);
                                },
                            );
                        }
                    });
                });
                ui.separator();
                match self.tab {
                    EditorTab::Piano => self.piano(ui),
                    EditorTab::Sound => self.sound(ui),
                    EditorTab::Mixer => self.mixer(ui),
                }
            });
    }

    fn piano(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui.ctx());
        let ti = self.selected_track;
        let ci = self.selected_clip;
        let Some(track) = self.project.tracks.get(ti) else {
            ui.label("Select an instrument track.");
            return;
        };
        let Some(clip) = track.clips.get(ci).cloned() else {
            ui.add_space(24.0);
            ui.label("This track has no clips yet.");
            if ui.button("+ Create a one-bar clip").clicked() {
                self.add_clip(ti, 0.0);
            }
            return;
        };
        let tint = color(track.color);
        let mut delete_clip = false;
        let compact = ui.available_width() < 780.0;
        ui.horizontal_wrapped(|ui| {
            let title = egui::Label::new(egui::RichText::new(&clip.name).strong()).truncate();
            let width = if compact { 145.0 } else { 160.0 };
            ui.allocate_ui_with_layout(Vec2::new(width, 30.0),egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(title).on_hover_text(&clip.name);
            });
            if !compact {
                caption(ui, &format!("{} notes", clip.notes.len()));
            }
            ui.separator();
            egui::ComboBox::from_id_salt("grid")
                .selected_text(format!("Grid 1/{}", (4.0 / self.grid) as u32))
                .width(92.0)
                .show_ui(ui, |ui| {
                    for (val, label) in
                        [(1.0, "1/4"), (0.5, "1/8"), (0.25, "1/16"), (0.125, "1/32")]
                    {
                        ui.selectable_value(&mut self.grid, val, label);
                    }
                });
            ui.add(
                egui::DragValue::new(&mut self.note_length)
                    .range(0.125..=16.0)
                    .speed(0.125)
                    .prefix("Length "),
            );
            ui.add(
                egui::DragValue::new(&mut self.note_velocity)
                    .range(0.05..=1.0)
                    .speed(0.01)
                    .fixed_decimals(2)
                    .prefix("Velocity "),
            )
            .on_hover_text("Attack strength for new notes. Drag or type a value from 0.05 to 1.");
            ui.menu_button("Notes", |ui| {
                if ui.button(format!("Quantize to 1/{} grid", (4.0 / self.grid) as u32)).on_hover_text("Align note starts, preserving duration and velocity · Undo restores the performance").clicked() {
                    self.transform_clip(None); ui.close();
                }
                ui.menu_button("Transpose", |ui| {
                    for (semitones, label) in [(-12, "Down an octave"), (-1, "Down a semitone"), (1, "Up a semitone"), (12, "Up an octave")] {
                        if ui.button(label).clicked() { self.transform_clip(Some(semitones)); ui.close(); }
                    }
                });
                if compact {
                    ui.separator();
                    if ui.button("Duplicate clip    Ctrl+D").clicked() {
                        self.duplicate_clip();
                        ui.close();
                    }
                    if ui.button("Delete clip").clicked() {
                        delete_clip = true;
                        ui.close();
                    }
                }
            });
            if !compact {
                if ui.button("Duplicate").on_hover_text("Duplicate selected clip · Ctrl+D").clicked() {
                    self.duplicate_clip();
                }
                if ui.button("Delete clip").clicked() {
                    delete_clip = true;
                }
            }
        });
        if delete_clip {
            self.edit(|p| {
                p.tracks[ti].clips.remove(ci);
            });
            self.clamp_selection();
            self.note_drag = None;
            return;
        }
        let lo = clip
            .notes
            .iter()
            .map(|n| n.pitch)
            .min()
            .unwrap_or(60)
            .saturating_sub(5)
            .min(60);
        let hi = clip
            .notes
            .iter()
            .map(|n| n.pitch)
            .max()
            .unwrap_or(72)
            .saturating_add(5)
            .max(lo + 18)
            .min(127);
        let row = 17.0;
        let key = 48.0;
        let beat = 55.0 * self.piano_zoom;
        let width = key + clip.length as f32 * beat;
        let height = (hi - lo + 1) as f32 * row;
        let mut add = None;
        let mut remove = None;
        let mut move_note = None;
        let salt = ("piano", &clip.id);
        let id = ui.make_persistent_id(egui::Id::new(salt));
        let mut scroll = egui::ScrollArea::both()
            .id_salt(salt)
            .auto_shrink([false, false]);
        // Reveal music, rather than empty rows above it, on first opening a clip.
        // Once the player has scrolled we must never pull the viewport back.
        if egui::scroll_area::State::load(ui.ctx(), id).is_none()
            && let Some(note) = clip.notes.first()
        {
            let center = (hi - note.pitch) as f32 * row + row * 0.5;
            scroll = scroll.vertical_scroll_offset(
                (center - ui.available_height() * 0.5)
                    .clamp(0.0, (height - ui.available_height()).max(0.0)),
            );
        }
        scroll.show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(width.max(ui.available_width()), height),
                Sense::click(),
            );
            let painter = ui.painter_at(rect);
            let origin = rect.min;
            for pitch in lo..=hi {
                let y = origin.y + (hi - pitch) as f32 * row;
                let black = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
                let rr = Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(rect.width(), row));
                painter.rect_filled(rr, 3.0, if black { colors.field } else { colors.surface });
                let kr = Rect::from_min_size(rr.min, Vec2::new(key - 2.0, row - 1.0));
                painter.rect_filled(
                    kr,
                    MEDIA_RADIUS,
                    if black {
                        Color32::from_rgb(42, 45, 51)
                    } else {
                        Color32::from_rgb(175, 181, 185)
                    },
                );
                if pitch % 12 == 0 || !black {
                    painter.text(
                        kr.center(),
                        Align2::CENTER_CENTER,
                        note_name(pitch),
                        FontId::monospace(11.0),
                        if black {
                            Color32::WHITE
                        } else {
                            Color32::from_gray(25)
                        },
                    );
                }
            }
            for step in 0..=(clip.length / self.grid) as usize {
                let x = origin.x + key + step as f32 * self.grid as f32 * beat;
                let major = (step as f64 * self.grid) % 4.0 < 0.01;
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0_f32, if major { colors.major } else { colors.line }),
                );
            }
            let mut hit = false;
            for (i, n) in clip.notes.iter().enumerate() {
                let nr = Rect::from_min_size(
                    Pos2::new(
                        origin.x + key + n.start as f32 * beat,
                        origin.y + (hi - n.pitch) as f32 * row + 1.0,
                    ),
                    Vec2::new((n.duration as f32 * beat - 1.0).max(3.0), row - 2.0),
                );
                painter.rect_filled(
                    nr,
                    MEDIA_RADIUS,
                    tint.gamma_multiply(0.55 + n.velocity * 0.45),
                );
                if nr.width() > 28.0 {
                    ui.painter_at(nr).text(
                        nr.left_center() + Vec2::new(5.0, 0.0),
                        Align2::LEFT_CENTER,
                        note_name(n.pitch),
                        FontId::monospace(11.0),
                        Color32::from_gray(20),
                    );
                }
                let res = ui
                    .interact(nr, ui.id().with(&n.id), Sense::click_and_drag())
                    .on_hover_text(format!(
                        "{} · {:.2} beats · velocity {:.0}%\nDrag to move · right-click to edit",
                        note_name(n.pitch),
                        n.duration,
                        n.velocity * 100.0
                    ));
                if res.hovered() {
                    hit = true;
                }
                let mut edited = n.clone();
                res.context_menu(|ui| {
                    ui.label(egui::RichText::new("Note properties").strong());
                    ui.add(
                        egui::DragValue::new(&mut edited.pitch)
                            .range(0..=127)
                            .prefix("Pitch "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut edited.duration)
                            .range((1.0 / 960.0)..=(clip.length - n.start))
                            .speed(0.125)
                            .prefix("Length ")
                            .suffix(" beats"),
                    );
                    ui.add(egui::Slider::new(&mut edited.velocity, 0.0..=1.0).text("Velocity"));
                    if ui.button("Delete note").clicked() {
                        remove = Some(i);
                        ui.close();
                    }
                });
                if edited != *n {
                    move_note = Some((i, edited));
                }
                if res.drag_started() {
                    self.note_drag = ui
                        .input(|i| i.pointer.press_origin())
                        .map(|origin| (i, n.clone(), origin));
                }
                if res.dragged()
                    && let Some((_, original, drag_origin)) = &self.note_drag
                {
                    let delta =
                        ui.input(|i| i.pointer.latest_pos()).unwrap_or(*drag_origin) - *drag_origin;
                    let start = ((original.start + delta.x as f64 / beat as f64) / self.grid)
                        .round()
                        * self.grid;
                    let start = start.clamp(0.0, (clip.length - original.duration).max(0.0));
                    let ghost = nr.translate(Vec2::new(
                        (start - n.start) as f32 * beat,
                        (delta.y / row).round() * row,
                    ));
                    painter.rect_filled(ghost, MEDIA_RADIUS, tint.gamma_multiply(0.35));
                    painter.rect_stroke(
                        ghost,
                        MEDIA_RADIUS,
                        Stroke::new(1.3_f32, colors.text),
                        StrokeKind::Inside,
                    );
                }
                if res.drag_stopped()
                    && let Some((index, mut original, drag_origin)) = self.note_drag.take()
                {
                    let delta =
                        ui.input(|i| i.pointer.latest_pos()).unwrap_or(drag_origin) - drag_origin;
                    let dx = delta.x as f64 / beat as f64;
                    original.start = ((original.start + dx) / self.grid).round() * self.grid;
                    original.start = original
                        .start
                        .clamp(0.0, (clip.length - original.duration).max(0.0));
                    original.pitch = (original.pitch as i16 - (delta.y / row).round() as i16)
                        .clamp(0, 127) as u8;
                    move_note = Some((index, original));
                }
            }
            if response.clicked()
                && !hit
                && let Some(p) = response.interact_pointer_pos()
                && p.x >= origin.x + key
                && p.x < origin.x + width
            {
                let start =
                    (((p.x - origin.x - key) / beat) as f64 / self.grid).floor() * self.grid;
                let pitch = hi.saturating_sub(((p.y - origin.y) / row) as u8);
                let duration = self.note_length.min(clip.length - start);
                if duration >= 1.0 / 960.0 {
                    add = Some(Note {
                        id: dawwny_core::new_id(),
                        pitch,
                        start,
                        duration,
                        velocity: self.note_velocity,
                    });
                }
            }
            if self.playing() {
                let position = self.position() - clip.start;
                if position >= 0.0 && position < clip.length {
                    let x = origin.x + key + position as f32 * beat;
                    painter.line_segment(
                        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                        Stroke::new(1.5_f32, colors.accent),
                    );
                }
            }
        });
        if let Some(n) = add {
            self.edit(|p| p.tracks[ti].clips[ci].notes.push(n));
        }
        if let Some(i) = remove {
            self.edit(|p| {
                p.tracks[ti].clips[ci].notes.remove(i);
            });
        }
        if remove.is_none()
            && let Some((i, n)) = move_note
        {
            self.edit(|p| p.tracks[ti].clips[ci].notes[i] = n);
        }
    }

    fn sound(&mut self, ui: &mut egui::Ui) {
        let ti = self.selected_track;
        let Some(mut track) = self.project.tracks.get(ti).cloned() else {
            ui.label("Add a track to shape a sound.");
            return;
        };
        let before = track.clone();
        egui::ScrollArea::vertical()
            .id_salt(("sound", &track.id))
            .show(ui, |ui| {
                if crate::sound_editor::show(ui, &mut track, self.samples.bank.as_deref()) {
                    self.samples.open = true;
                }
            });
        if track != before {
            self.edit(|p| p.tracks[ti] = track);
        }
    }

    fn mixer(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui.ctx());
        let mut change = None;
        let mut master = self.project.master_gain;
        let gap = 8.0;
        let strips = (self.project.tracks.len() + 1) as f32;
        let width = ((ui.available_width() + gap) / strips - gap - 20.0).clamp(118.0, 152.0);
        let height = (ui.available_height() - 12.0).clamp(134.0, 330.0);
        let fader_height = (height - 88.0).max(48.0);

        // Cards inherit horizontal_top otherwise, so every child (including
        // readouts) would compete for one row. Give each strip its own column.
        egui::ScrollArea::horizontal()
            .id_salt("mixer_channels")
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.horizontal_top(|ui| {
                    for ti in 0..=self.project.tracks.len() {
                        let track = self.project.tracks.get(ti);
                        let mut gain = track.map_or(master, |t| t.gain);
                        let mut pan = track.map_or(0.0, |t| t.pan);
                        let mut mute = track.is_some_and(|t| t.mute);
                        let mut solo = track.is_some_and(|t| t.solo);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width + 20.0, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::Frame::new()
                                    .fill(if track.is_some() {
                                        colors.bg
                                    } else {
                                        colors.selected
                                    })
                                    .inner_margin(10)
                                    .corner_radius(SURFACE_RADIUS)
                                    .show(ui, |ui| {
                                        ui.set_width(width);
                                        ui.set_min_height(height - 20.0);
                                        if track.is_none() {
                                            ui.visuals_mut().selection.bg_fill = colors.accent;
                                        }
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                        ui.spacing_mut().button_padding = Vec2::new(7.0, 4.0);
                                        ui.spacing_mut().interact_size = Vec2::new(29.0, 24.0);
                                        let title = track.map_or("Master", |t| t.name.as_str());
                                        let ink = track.map_or(colors.accent, |t| {
                                            colors.track_ink(color(t.color))
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(title).color(ink).strong(),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(title);
                                        let source = track.map_or(
                                            std::borrow::Cow::Borrowed("Stereo output"),
                                            |t| voice_name(t, self.samples.bank.as_deref()),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(source.as_ref())
                                                    .size(12.0)
                                                    .color(colors.muted),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(source.as_ref());
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().slider_width = fader_height;
                                            ui.add(
                                                egui::Slider::new(&mut gain, 0.0..=1.0)
                                                    .vertical()
                                                    .show_value(false),
                                            )
                                            .on_hover_text(format!("{title} gain"));
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(width - 35.0, fader_height),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    let group_height =
                                                        if track.is_some() { 46.0 } else { 18.0 };
                                                    ui.add_space(
                                                        ((fader_height - group_height) * 0.5)
                                                            .max(0.0),
                                                    );
                                                    let value = if gain <= 0.0 {
                                                        "Off".to_owned()
                                                    } else {
                                                        format!(
                                                            "{:.1} dB",
                                                            20.0 * gain.max(0.00001).log10()
                                                        )
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(value)
                                                                .monospace()
                                                                .size(12.5),
                                                        )
                                                        .extend(),
                                                    );
                                                    if track.is_some() {
                                                        ui.horizontal(|ui| {
                                                            mix_toggle(ui, &mut mute, "M", true);
                                                            mix_toggle(ui, &mut solo, "S", false);
                                                        });
                                                    }
                                                },
                                            );
                                        });
                                        if track.is_some() {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().slider_width = width - 36.0;
                                                let pan_position = if pan.abs() < 0.005 {
                                                    "Center".to_owned()
                                                } else {
                                                    format!(
                                                        "{:.0}% {}",
                                                        pan.abs() * 100.0,
                                                        if pan < 0.0 { "left" } else { "right" }
                                                    )
                                                };
                                                ui.add(
                                                    egui::Slider::new(&mut pan, -1.0..=1.0)
                                                        .show_value(false),
                                                )
                                                .on_hover_text(pan_position);
                                                caption(ui, "Pan");
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                let peak =
                                                    self.audio.as_ref().map_or(0.0, |a| a.peak());
                                                let (meter, _) = ui.allocate_exact_size(
                                                    Vec2::new(width - 36.0, 6.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(meter, 3, colors.control);
                                                if peak > 0.0 {
                                                    let mut filled = meter;
                                                    filled.set_width(
                                                        meter.width() * peak.clamp(0.0, 1.0),
                                                    );
                                                    ui.painter().rect_filled(
                                                        filled,
                                                        3,
                                                        if peak >= 0.99 {
                                                            colors.record
                                                        } else {
                                                            colors.accent
                                                        },
                                                    );
                                                }
                                                caption(ui, "Out");
                                            });
                                        }
                                    });
                            },
                        );
                        if let Some(t) = track {
                            if gain != t.gain || pan != t.pan || mute != t.mute || solo != t.solo {
                                change = Some((ti, gain, pan, mute, solo));
                            }
                        } else {
                            master = gain;
                        }
                    }
                });
            });
        if master != self.project.master_gain {
            self.edit(|p| p.master_gain = master);
        }
        if let Some((i, gain, pan, mute, solo)) = change {
            self.edit(|p| {
                let t = &mut p.tracks[i];
                t.gain = gain;
                t.pan = pan;
                t.mute = mute;
                t.solo = solo;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_gain_values_remain_single_lines_and_editor_reserves_its_actions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Studio::new(dir.path().join("session.json"), true).unwrap();
        let ctx = egui::Context::default();
        theme(&ctx);
        app.tab = EditorTab::Mixer;
        let long = "Piano, guitar and upper harmony, final arrangement for the last chorus";
        app.project.tracks[0].name = long.into();
        for size in [Vec2::new(940.0, 580.0), Vec2::new(1920.0, 1080.0)] {
            let render = |app: &mut Studio| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| {
                        app.header(ctx);
                        app.footer(ctx);
                        app.library_panel(ctx);
                        app.editor(ctx);
                    },
                )
            };
            let _ = render(&mut app);
            let frame = render(&mut app);
            let labels: Vec<_> = frame
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(t) = &shape.shape {
                        let rect = Rect::from_min_size(t.pos, t.galley.size());
                        shape
                            .clip_rect
                            .intersects(rect)
                            .then_some((t.galley.text(), rect))
                    } else {
                        None
                    }
                })
                .collect();
            let action = labels.iter().find(|(s, _)| *s == "Expand").unwrap().1;
            let title = labels
                .iter()
                .find(|(s, r)| {
                    *s == long
                        && r.intersects(Rect::from_x_y_ranges(0.0..=size.x, action.y_range()))
                })
                .unwrap()
                .1;
            assert!(
                title.right() < action.left(),
                "Overlapping title at {size:?}"
            );
            let gains: Vec<_> = labels.iter().filter(|(s, _)| s.ends_with(" dB")).collect();
            assert!(gains.len() >= 3, "Missing mixer channels at {size:?}");
            assert!(
                gains.iter().all(|(_, r)| r.height() < 22.0),
                "Wrapped mixer label at {size:?}"
            );
        }
    }
}
