//! Retro cockpit palette from `docs/ui-mockups/variant1-retro-cockpit.html`.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle, Visuals,
};

pub const PANEL_BG: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1e);
pub const SURFACE: Color32 = Color32::from_rgb(0x24, 0x24, 0x28);
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x34);
pub const BORDER: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xc8, 0xc8, 0xcc);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x88, 0x88, 0x88);
pub const AMBER: Color32 = Color32::from_rgb(0xd4, 0xa0, 0x17);
pub const AMBER_DIM: Color32 = Color32::from_rgb(0x8a, 0x6a, 0x10);
pub const GREEN_OK: Color32 = Color32::from_rgb(0x1c, 0x6e, 0x3a);
pub const GREEN_BRIGHT: Color32 = Color32::from_rgb(0x33, 0xcc, 0x66);
pub const RED_ALERT: Color32 = Color32::from_rgb(0x96, 0x24, 0x28);
pub const RED_BRIGHT: Color32 = Color32::from_rgb(0xff, 0x44, 0x44);
pub const YELLOW_BRIGHT: Color32 = Color32::from_rgb(0xff, 0xcc, 0x00);
pub const CONSOLE_BG: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x10);
pub const PHYSICAL_BTN_FILL: Color32 = Color32::from_rgb(0x28, 0x28, 0x2c);
pub const BEZEL_GRAY: Color32 = Color32::from_rgb(0x58, 0x58, 0x5c);

/// Border and label colors for [`super::widgets::physical_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAccent {
    Amber,
    Green,
    Red,
    Dim,
}

impl ButtonAccent {
    pub fn border_color(self) -> Color32 {
        match self {
            Self::Amber => AMBER,
            Self::Green => GREEN_OK,
            Self::Red => RED_ALERT,
            Self::Dim => TEXT_DIM,
        }
    }

    pub fn text_color(self) -> Color32 {
        match self {
            Self::Green => GREEN_BRIGHT,
            Self::Red => RED_BRIGHT,
            Self::Amber | Self::Dim => TEXT_PRIMARY,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IndicatorLight {
    Green,
    Yellow,
    Red,
    Off,
}

impl IndicatorLight {
    pub fn color(self) -> Color32 {
        match self {
            Self::Green => Color32::from_rgb(0x33, 0xaa, 0x55),
            Self::Yellow => Color32::from_rgb(0xcc, 0xb0, 0x22),
            Self::Red => Color32::from_rgb(0xdd, 0x44, 0x44),
            Self::Off => Color32::from_rgb(0x33, 0x33, 0x33),
        }
    }
}

pub fn init(ctx: &egui::Context) {
    ctx.set_visuals(retro_visuals());
    ctx.style_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::new(11.0, FontFamily::Monospace)),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Monospace)),
            (
                TextStyle::Monospace,
                FontId::new(12.0, FontFamily::Monospace),
            ),
            (TextStyle::Button, FontId::new(12.0, FontFamily::Monospace)),
            (TextStyle::Heading, FontId::new(16.0, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.button_padding = egui::vec2(14.0, 5.0);
        s.spacing.item_spacing = egui::vec2(10.0, 6.0);
        s.spacing.window_margin = Margin::same(8);
        s.interaction.show_tooltips_only_when_still = false;
    });
}

fn widget(base: Color32, text: Color32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        weak_bg_fill: base,
        bg_fill: base,
        bg_stroke: Stroke::new(1.0, BORDER),
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
        corner_radius: CornerRadius::from(2),
    }
}

pub fn retro_visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);

    visuals.extreme_bg_color = Color32::from_rgb(0x0d, 0x0d, 0x10);
    visuals.faint_bg_color = SURFACE;
    visuals.code_bg_color = Color32::from_rgb(0x11, 0x11, 0x14);
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = PANEL_BG;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive = widget(SURFACE_RAISED, TEXT_DIM);
    visuals.widgets.inactive = widget(SURFACE_RAISED, TEXT_PRIMARY);
    visuals.widgets.hovered = widget(
        SURFACE_RAISED.gamma_multiply(1.08),
        TEXT_PRIMARY.gamma_multiply(1.05),
    );
    visuals.widgets.active = widget(SURFACE, AMBER);
    visuals.widgets.open = widget(SURFACE, AMBER);

    visuals.selection.bg_fill = AMBER_DIM.linear_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, AMBER);
    visuals.hyperlink_color = AMBER;
    visuals.warn_fg_color = YELLOW_BRIGHT;
    visuals.error_fg_color = RED_BRIGHT;

    visuals.striped = false;
    visuals.slider_trailing_fill = true;
    visuals.collapsing_header_frame = true;
    visuals.button_frame = true;

    visuals
}

pub fn title_text(text: impl Into<String>) -> RichText {
    RichText::new(text.into())
        .strong()
        .color(AMBER)
        .heading()
        .family(FontFamily::Monospace)
}

pub fn panel_heading(text: impl Into<String>) -> RichText {
    RichText::new(text.into())
        .strong()
        .color(AMBER)
        .size(13.0)
        .family(FontFamily::Monospace)
}
