use eframe::egui::{self, Color32, Context, Stroke, ThemePreference};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Theme {
    Emerald = 0,
    Ocean = 1,
    Amethyst = 2,
    Ember = 3,
}

static CURRENT: AtomicU8 = AtomicU8::new(Theme::Emerald as u8);

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Emerald, Theme::Ocean, Theme::Amethyst, Theme::Ember];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Emerald => "Emerald",
            Theme::Ocean => "Ocean",
            Theme::Amethyst => "Amethyst",
            Theme::Ember => "Ember",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Theme::Emerald => "emerald",
            Theme::Ocean => "ocean",
            Theme::Amethyst => "amethyst",
            Theme::Ember => "ember",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.id().eq_ignore_ascii_case(id))
    }

    pub fn accent(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_rgb(52, 211, 153),
            Theme::Ocean => Color32::from_rgb(56, 189, 248),
            Theme::Amethyst => Color32::from_rgb(192, 132, 252),
            Theme::Ember => Color32::from_rgb(251, 146, 60),
        }
    }

    pub fn background(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::BLACK,
            Theme::Ocean => Color32::from_rgb(3, 8, 14),
            Theme::Amethyst => Color32::from_rgb(10, 6, 16),
            Theme::Ember => Color32::from_rgb(12, 6, 4),
        }
    }

    pub fn panel_bg(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_gray(8),
            Theme::Ocean => Color32::from_rgb(8, 17, 26),
            Theme::Amethyst => Color32::from_rgb(18, 12, 26),
            Theme::Ember => Color32::from_rgb(22, 12, 8),
        }
    }

    pub fn border(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_gray(25),
            Theme::Ocean => Color32::from_rgb(22, 40, 54),
            Theme::Amethyst => Color32::from_rgb(42, 30, 58),
            Theme::Ember => Color32::from_rgb(52, 30, 22),
        }
    }

    pub fn widget(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_gray(17),
            Theme::Ocean => Color32::from_rgb(13, 27, 40),
            Theme::Amethyst => Color32::from_rgb(26, 18, 38),
            Theme::Ember => Color32::from_rgb(34, 18, 12),
        }
    }

    pub fn selection(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_rgb(8, 51, 39),
            Theme::Ocean => Color32::from_rgb(12, 38, 56),
            Theme::Amethyst => Color32::from_rgb(42, 20, 66),
            Theme::Ember => Color32::from_rgb(66, 28, 10),
        }
    }

    pub fn muted(self) -> Color32 {
        match self {
            Theme::Emerald => Color32::from_gray(160),
            Theme::Ocean => Color32::from_rgb(148, 170, 188),
            Theme::Amethyst => Color32::from_rgb(175, 160, 196),
            Theme::Ember => Color32::from_rgb(196, 166, 150),
        }
    }

    pub fn apply(self, ctx: &Context) {
        ctx.set_theme(ThemePreference::Dark);
        ctx.style_mut_of(egui::Theme::Dark, move |s| {
            s.visuals = egui::Visuals::dark();
            s.visuals.override_text_color = Some(Color32::from_gray(225));
            s.visuals.panel_fill = self.background();
            s.visuals.window_fill = self.background();
            s.visuals.extreme_bg_color = self.background();
            s.visuals.faint_bg_color = self.panel_bg();
            s.visuals.widgets.inactive.bg_fill = self.widget();
            s.visuals.widgets.hovered.bg_fill = self.border();
            s.visuals.widgets.active.bg_fill = self.selection();
            s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border());
            s.visuals.selection.bg_fill = self.selection();
            s.visuals.selection.stroke = Stroke::new(1.0_f32, self.accent());
            s.spacing.item_spacing = egui::vec2(10., 9.);
            s.spacing.button_padding = egui::vec2(10., 6.);
        });
    }
}

pub fn current() -> Theme {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Theme::Ocean,
        2 => Theme::Amethyst,
        3 => Theme::Ember,
        _ => Theme::Emerald,
    }
}

pub fn select(ctx: &Context, theme: Theme) {
    CURRENT.store(theme as u8, Ordering::Relaxed);
    theme.apply(ctx);
}

pub fn accent() -> Color32 {
    current().accent()
}

pub fn background() -> Color32 {
    current().background()
}

pub fn panel_bg() -> Color32 {
    current().panel_bg()
}

pub fn border() -> Color32 {
    current().border()
}

pub fn selection() -> Color32 {
    current().selection()
}

pub fn muted() -> Color32 {
    current().muted()
}
