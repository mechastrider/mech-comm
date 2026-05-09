//! Retro cockpit palette from `docs/ui-mockups/variant1-retro-cockpit.html`.

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Margin, Painter, Rect, RichText,
    Sense, Stroke, StrokeKind, TextStyle, Ui, Visuals,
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

pub fn physical_button(ui: &mut Ui, label: &str, accent: Option<Color32>) -> egui::Response {
    physical_button_inner(ui, label, accent, None)
}

pub fn physical_button_sized(
    ui: &mut Ui,
    label: &str,
    accent: Option<Color32>,
    size: egui::Vec2,
) -> egui::Response {
    physical_button_inner(ui, label, accent, Some(size))
}

fn physical_button_inner(
    ui: &mut Ui,
    label: &str,
    accent: Option<Color32>,
    size: Option<egui::Vec2>,
) -> egui::Response {
    let border = accent.unwrap_or(BORDER);
    let text_color = match accent {
        Some(c) if c == GREEN_OK || c == GREEN_BRIGHT => GREEN_BRIGHT,
        Some(c) if c == RED_ALERT || c == RED_BRIGHT => RED_BRIGHT,
        _ => TEXT_PRIMARY,
    };

    // Light edge (top / left) and dark edge (bottom / right) for the 3-D bevel.
    const LIGHT_EDGE: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
    const DARK_EDGE: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    // Gradient stops matching the HTML mockup:
    //   normal  — top=#3a3a3e  bottom=#28282c
    //   pressed — top=#28282c  bottom=#3a3a3e  (inverted)
    const GRAD_TOP: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3e);
    const GRAD_BOT: Color32 = Color32::from_rgb(0x28, 0x28, 0x2c);

    // Use a transparent button so egui sizes & senses the widget for us.
    let button = egui::Button::new(
        RichText::new(label)
            .color(Color32::TRANSPARENT) // invisible — we repaint below
            .strong()
            .family(FontFamily::Monospace),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::ZERO);
    let response = match size {
        Some(size) => ui.add_sized(size, button),
        None => ui.add(button),
    };

    let is_pressed = response.is_pointer_button_down_on();
    let (top_light, bot_dark, grad_top, grad_bot) = if is_pressed {
        (DARK_EDGE, LIGHT_EDGE, GRAD_BOT, GRAD_TOP)
    } else {
        (LIGHT_EDGE, DARK_EDGE, GRAD_TOP, GRAD_BOT)
    };

    let rect = response.rect;
    let painter = ui.painter_at(rect);
    let bw = 2.0_f32;

    // --- vertical gradient fill (horizontal bands) ---
    let inner = rect.shrink(bw);
    let steps = (inner.height().ceil() as usize).max(1);
    let band_h = inner.height() / steps as f32;
    for i in 0..steps {
        let t = i as f32 / (steps - 1).max(1) as f32;
        let color = grad_top.lerp_to_gamma(grad_bot, t);
        let band = egui::Rect::from_min_size(
            egui::pos2(inner.left(), inner.top() + i as f32 * band_h),
            egui::vec2(inner.width(), band_h + 0.5),
        );
        painter.rect_filled(band, 0.0, color);
    }

    // --- light bevel (top & left) ---
    painter.rect_filled(
        egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width(), bw)),
        0.0,
        top_light,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(0.0, bw),
            egui::vec2(bw, rect.height() - bw),
        ),
        0.0,
        top_light,
    );

    // --- dark bevel (bottom & right) ---
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.bottom() - bw),
            egui::vec2(rect.width(), bw),
        ),
        0.0,
        bot_dark,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.right_top() + egui::vec2(-bw, bw),
            egui::vec2(bw, rect.height() - bw),
        ),
        0.0,
        bot_dark,
    );

    // --- accent-coloured 1 px outer outline ---
    painter.rect_stroke(
        rect,
        CornerRadius::from(1),
        Stroke::new(1.0, border),
        StrokeKind::Outside,
    );

    // --- text on top ---
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(12.0, FontFamily::Monospace),
        text_color,
    );

    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn cockpit_indicator(
    ui: &mut Ui,
    label: &str,
    light: IndicatorLight,
    tooltip: &str,
) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(SURFACE_RAISED)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(10, 4))
        .corner_radius(CornerRadius::from(3));

    let inner = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            let center = rect.center();
            let painter = ui.painter_at(rect);
            let core = light.color();
            painter.circle_filled(center, 6.0, core.linear_multiply(0.18));
            painter.circle_filled(center, 5.0, core.linear_multiply(0.35));
            painter.circle_filled(center, 4.0, core);
            painter.circle_stroke(
                center,
                4.2,
                Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55)),
            );
            painter.circle_filled(
                center + egui::vec2(-1.2, -1.2),
                1.2,
                Color32::from_rgb(0xee, 0xee, 0xee).linear_multiply(0.7),
            );
            ui.label(
                RichText::new(label)
                    .small()
                    .strong()
                    .color(TEXT_PRIMARY)
                    .family(FontFamily::Monospace),
            );
        });
    });
    inner.response.on_hover_text(tooltip)
}

pub fn radio_signal_indicator(
    ui: &mut Ui,
    label: &str,
    is_online: bool,
    tooltip: &str,
) -> egui::Response {
    const INDICATOR_WIDTH: f32 = 138.0;

    let frame = egui::Frame::new()
        .fill(SURFACE_RAISED)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(10, 4))
        .corner_radius(CornerRadius::from(3));

    let inner = frame.show(ui, |ui| {
        ui.set_width(INDICATOR_WIDTH);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 10.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let time = ui.input(|i| i.time) as f32;
            let signal = if is_online {
                GREEN_BRIGHT
            } else {
                TEXT_DIM.linear_multiply(0.7)
            };
            let pulse = if is_online {
                ((time * 4.2).sin() + 1.0) * 0.5
            } else {
                0.0
            };
            let glow = signal.linear_multiply(0.06 + 0.60 * pulse);
            let x0 = rect.left() + 1.0;
            let y0 = rect.bottom() - 1.0;
            let core = signal.linear_multiply(0.55 + 0.45 * pulse.max(0.2));

            painter.circle_filled(egui::pos2(x0, y0), 1.8, core);
            for radius in [3.0_f32, 5.5, 8.0] {
                let center = egui::pos2(x0, y0);
                painter.circle_stroke(center, radius, Stroke::new(1.2 + pulse * 0.9, glow));
                painter.circle_stroke(
                    center,
                    radius - 0.6,
                    Stroke::new(1.0, signal.linear_multiply(0.30 + 0.70 * pulse.max(0.15))),
                );
            }
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(rect.left(), rect.top()),
                    egui::pos2(x0 - 0.5, rect.bottom()),
                ),
                0.0,
                SURFACE_RAISED,
            );

            ui.label(
                RichText::new(label)
                    .small()
                    .strong()
                    .color(TEXT_PRIMARY)
                    .family(FontFamily::Monospace),
            );
        });
    });
    inner.response.on_hover_text(tooltip)
}

pub fn top_bar_accent_strip(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 2.0), Sense::hover());
    ui.painter_at(rect).rect_filled(rect, 0.0, AMBER_DIM);
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(2.0, BEZEL_GRAY))
        .inner_margin(Margin::ZERO)
}

/// Same fill as [`panel_frame`], but no stroke; callers paint edges that depend on layout role.
pub fn panel_frame_no_stroke() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::NONE)
        .inner_margin(Margin::ZERO)
}

pub fn paint_top_panel_edges(painter: &Painter, rect: Rect) {
    let outer = Stroke::new(2.0, BEZEL_GRAY);
    let inner = Stroke::new(2.0, AMBER_DIM);
    painter.line_segment([rect.left_top(), rect.right_top()], outer);
    painter.line_segment([rect.left_top(), rect.left_bottom()], outer);
    painter.line_segment([rect.right_top(), rect.right_bottom()], outer);
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], inner);
}

pub fn paint_bottom_panel_edges(painter: &Painter, rect: Rect) {
    let outer = Stroke::new(2.0, BEZEL_GRAY);
    let inner = Stroke::new(2.0, AMBER_DIM);
    painter.line_segment([rect.left_top(), rect.right_top()], inner);
    painter.line_segment([rect.left_top(), rect.left_bottom()], outer);
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], outer);
    painter.line_segment([rect.right_top(), rect.right_bottom()], outer);
}

pub fn paint_main_console_edges(painter: &Painter, rect: Rect) {
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(2.0, BEZEL_GRAY),
    );
    painter.line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(2.0, AMBER_DIM),
    );
}

pub fn paint_right_outer_edge(painter: &Painter, rect: Rect) {
    painter.line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(2.0, BEZEL_GRAY),
    );
}

pub fn raised_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE_RAISED)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(8, 6))
}

pub fn brand_lockup(ui: &mut Ui, title: &str, subtitle: &str) -> egui::Response {
    let desired_size = egui::vec2(220.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::hover());
    let painter = ui.painter_at(rect);

    let title_pos = egui::pos2(rect.left(), rect.top() - 1.0);
    painter.text(
        title_pos + egui::vec2(1.0, 1.0),
        Align2::LEFT_TOP,
        title,
        FontId::new(16.0, FontFamily::Monospace),
        AMBER_DIM.linear_multiply(0.9),
    );
    painter.text(
        title_pos,
        Align2::LEFT_TOP,
        title,
        FontId::new(16.0, FontFamily::Monospace),
        AMBER,
    );
    painter.line_segment(
        [
            egui::pos2(rect.left(), rect.bottom() - 13.0),
            egui::pos2(rect.right() - 6.0, rect.bottom() - 13.0),
        ],
        Stroke::new(1.0, AMBER_DIM),
    );
    painter.text(
        egui::pos2(rect.left(), rect.bottom()),
        Align2::LEFT_BOTTOM,
        subtitle,
        FontId::new(9.0, FontFamily::Monospace),
        TEXT_DIM,
    );

    response
}

pub fn metric_gauge(
    ui: &mut Ui,
    label: &str,
    fill_frac: f32,
    value_text: &str,
    bar_color: Color32,
) {
    const LABEL_W: f32 = 100.0;
    const VALUE_W: f32 = 52.0;

    ui.horizontal(|ui| {
        ui.add_sized(
            egui::vec2(LABEL_W, 18.0),
            egui::Label::new(
                RichText::new(label)
                    .small()
                    .color(TEXT_DIM)
                    .family(FontFamily::Monospace),
            ),
        );
        let bar_width = (ui.available_width() - VALUE_W).max(24.0);
        let height = 8.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, height), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(0x11, 0x11, 0x11));
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, BORDER), StrokeKind::Outside);
        let fill_width = (rect.width() * fill_frac.clamp(0.0, 1.0)).max(0.0);
        if fill_width > 0.0 {
            let fill_rect =
                egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height()));
            painter.rect_filled(fill_rect, 0.0, bar_color);
        }
        ui.label(
            RichText::new(value_text)
                .small()
                .family(FontFamily::Monospace)
                .color(AMBER),
        );
    });
}

/// Paint CRT scanline overlay over `rect` — repeating 2 px transparent / 2 px darkened bands,
/// matching the HTML mockup's `repeating-linear-gradient(0deg, transparent 2px, rgba(0,0,0,0.15) 4px)`.
pub fn scanline_overlay(painter: &egui::Painter, rect: egui::Rect) {
    let scanline_color = Color32::from_rgba_premultiplied(0, 0, 0, 38); // ≈ rgba(0,0,0,0.15)
    let step = 4.0_f32;
    let y_start = rect.top();
    let y_end = rect.bottom();
    let mut y = y_start;
    while y < y_end {
        let band_top = y + 2.0;
        if band_top >= y_end {
            break;
        }
        let band_bot = (y + step).min(y_end);
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), band_top),
            egui::pos2(rect.right(), band_bot),
        );
        painter.rect_filled(band, 0.0, scanline_color);
        y += step;
    }
}
