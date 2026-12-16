use eframe::egui::{self, Color32, Theme, ThemePreference};
use std::path::Path;

/// The same roles drive stock egui controls and the custom-painted timeline.
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub control: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub cycle: Color32,
    pub record: Color32,
    pub error: Color32,
    pub field: Color32,
    pub major: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const DARK: Palette = Palette {
    bg: rgb(0x15171a),
    panel: rgb(0x1b1e22),
    surface: rgb(0x202429),
    control: rgb(0x2b3035),
    hover: rgb(0x383f46),
    selected: rgb(0x33452e),
    line: rgb(0x393e44),
    text: rgb(0xf0f2f1),
    muted: rgb(0xaeb7bf),
    accent: rgb(0xc4e597),
    cycle: rgb(0xf3c37b),
    record: rgb(0xff8994),
    error: rgb(0xffaf99),
    field: rgb(0x131519),
    major: rgb(0x565d65),
};

const LIGHT: Palette = Palette {
    bg: rgb(0xecefed),
    panel: rgb(0xfafbf9),
    surface: rgb(0xffffff),
    control: rgb(0xe3e8e5),
    hover: rgb(0xd4ddd7),
    selected: rgb(0xdbeacd),
    line: rgb(0xcdd4ce),
    text: rgb(0x1c2823),
    muted: rgb(0x47584e),
    accent: rgb(0x335e27),
    cycle: rgb(0x80500c),
    record: rgb(0xae233c),
    error: rgb(0xa12817),
    field: rgb(0xf0f3f0),
    major: rgb(0x97a49d),
};

impl Palette {
    pub fn for_theme(theme: Theme) -> &'static Self {
        match theme {
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
        }
    }

    /// Artist-selected pastels need darker ink on the light canvas.
    pub fn track_ink(&self, color: Color32) -> Color32 {
        if self.bg == LIGHT.bg {
            color.lerp_to_gamma(Color32::BLACK, 0.51)
        } else {
            color.lerp_to_gamma(Color32::WHITE, 0.16)
        }
    }
}

pub fn palette(ctx: &egui::Context) -> &'static Palette {
    Palette::for_theme(ctx.theme())
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Appearance {
    pub theme: ThemePreference,
    pub reduce_motion: bool,
}

impl Appearance {
    pub fn load(file: &Path) -> Self {
        let Ok(bytes) = std::fs::read(file) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Self::default();
        };
        Self {
            theme: match value["theme"].as_str() {
                Some("dark") => ThemePreference::Dark,
                Some("light") => ThemePreference::Light,
                _ => ThemePreference::System,
            },
            reduce_motion: value["reduce_motion"].as_bool().unwrap_or(false),
        }
    }

    pub fn save(&self, file: &Path) -> anyhow::Result<()> {
        use std::io::Write;
        let parent = file.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;
        let theme = match self.theme {
            ThemePreference::Dark => "dark",
            ThemePreference::Light => "light",
            ThemePreference::System => "system",
        };
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        let value = serde_json::json!({"theme": theme, "reduce_motion": self.reduce_motion});
        temporary.write_all(&serde_json::to_vec(&value)?)?;
        temporary.as_file().sync_all()?;
        temporary.persist(file)?;
        Ok(())
    }

    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(self.theme);
        ctx.all_styles_mut(|style| {
            style.animation_time = if self.reduce_motion { 0.0 } else { 0.15 };
        });
        ctx.request_repaint();
    }

    pub fn menu(&mut self, ui: &mut egui::Ui) -> bool {
        let previous = *self;
        ui.menu_button("Appearance", |ui| {
            for (theme, name) in [
                (ThemePreference::System, "Follow system"),
                (ThemePreference::Light, "Light"),
                (ThemePreference::Dark, "Dark"),
            ] {
                ui.radio_value(&mut self.theme, theme, name);
            }
            ui.separator();
            ui.checkbox(&mut self.reduce_motion, "Reduce motion");
        });
        *self != previous
    }
}

// Roles stay consistent across the studio; compact musical marks need less rounding.
pub const CONTROL_RADIUS: u8 = 8;
pub const SURFACE_RADIUS: u8 = 12;
pub const WINDOW_RADIUS: u8 = 14;
pub const MEDIA_RADIUS: u8 = 6;

pub fn mix_toggle(ui: &mut egui::Ui, value: &mut bool, label: &str, mute: bool) {
    let c = palette(ui.ctx());
    let active = if mute { c.cycle } else { c.accent };
    let response = ui
        .add(
            egui::Button::new(egui::RichText::new(label).color(if *value {
                c.bg
            } else {
                c.muted
            }))
            .fill(if *value { active } else { c.control })
            .corner_radius(CONTROL_RADIUS),
        )
        .on_hover_text(if mute { "Mute track" } else { "Solo track" });
    if response.clicked() {
        *value = !*value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_defaults_to_os_and_round_trips_without_project_state() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("appearance.json");
        assert_eq!(Appearance::load(&file).theme, ThemePreference::System);
        let prefs = Appearance {
            theme: ThemePreference::Dark,
            reduce_motion: true,
        };
        prefs.save(&file).unwrap();
        assert_eq!(Appearance::load(&file), prefs);
        let ctx = egui::Context::default();
        prefs.apply(&ctx);
        assert_eq!(ctx.theme(), Theme::Dark);
        assert_eq!(ctx.style().animation_time, 0.0);
        Appearance::default().apply(&ctx);
        for theme in [Theme::Light, Theme::Dark] {
            let _ = ctx.run(
                egui::RawInput {
                    system_theme: Some(theme),
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(ctx.theme(), theme);
                    assert_eq!(palette(ctx).bg, Palette::for_theme(theme).bg);
                },
            );
        }
    }

    #[test]
    fn library_text_meets_contrast_targets() {
        let luminance = |color: Color32| {
            let linear = egui::Rgba::from(color);
            0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
        };
        for p in [&DARK, &LIGHT] {
            for (ink, bg) in [
                (p.text, p.surface),
                (p.text, p.selected),
                (p.muted, p.surface),
                (p.muted, p.selected),
                (p.muted, p.control),
                (p.bg, p.accent),
                (p.accent, p.selected),
                (p.error, p.surface),
                (p.accent, p.surface),
            ] {
                let (a, b) = (luminance(ink), luminance(bg));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{ink:?} on {bg:?}: {ratio}");
            }
        }
    }
}
