use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Margin, RichText, Sense, Stroke,
    StrokeKind, Ui,
};

use super::paint::{paint_physical_button, paint_voice_carrier_scope};
use super::theme::{
    IndicatorLight, AMBER, AMBER_DIM, BEZEL_GRAY, BORDER, GREEN_BRIGHT, GREEN_OK, RED_ALERT,
    RED_BRIGHT, SURFACE, SURFACE_RAISED, TEXT_DIM, TEXT_PRIMARY,
};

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
    let button = egui::Button::new(
        RichText::new(label)
            .color(Color32::TRANSPARENT)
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

    paint_physical_button(
        ui,
        response.rect,
        label,
        accent,
        response.is_pointer_button_down_on(),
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

pub fn channel_gate_toggle(
    ui: &mut Ui,
    is_armed: bool,
    is_listening: bool,
    tooltip: &str,
) -> egui::Response {
    const WIDTH: f32 = 118.0;
    const HEIGHT: f32 = 28.0;

    let (rect, response) = ui.allocate_exact_size(egui::vec2(WIDTH, HEIGHT), Sense::click());
    let painter = ui.painter_at(rect);
    let accent = if is_armed { GREEN_BRIGHT } else { AMBER };
    let intensity = if is_listening { 1.0 } else { 0.55 };
    let accent = accent.linear_multiply(intensity);
    let label = if is_armed { "VOICE ARMED" } else { "MUTED" };

    painter.rect_filled(rect, 3.0, SURFACE_RAISED);
    painter.rect_stroke(
        rect,
        CornerRadius::from(3),
        Stroke::new(1.0, accent.linear_multiply(0.7)),
        StrokeKind::Outside,
    );

    let light_center = egui::pos2(rect.left() + 12.0, rect.center().y);
    painter.circle_filled(light_center, 6.0, accent.linear_multiply(0.14));
    painter.circle_filled(light_center, 4.0, accent.linear_multiply(0.45));
    painter.circle_filled(light_center, 2.4, accent);

    painter.text(
        egui::pos2(rect.left() + 23.0, rect.top() + 4.0),
        Align2::LEFT_TOP,
        "CMD CHAN",
        FontId::new(7.5, FontFamily::Monospace),
        TEXT_DIM,
    );
    painter.text(
        egui::pos2(rect.left() + 23.0, rect.bottom() - 4.0),
        Align2::LEFT_BOTTOM,
        label,
        FontId::new(10.5, FontFamily::Monospace),
        accent,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

pub fn voice_carrier_scope(
    ui: &mut Ui,
    audio_level: f32,
    is_listening: bool,
    is_muted: bool,
    tooltip: &str,
) -> egui::Response {
    const WIDTH: f32 = 178.0;
    const HEIGHT: f32 = 28.0;

    let (rect, response) = ui.allocate_exact_size(egui::vec2(WIDTH, HEIGHT), Sense::hover());
    paint_voice_carrier_scope(ui, rect, audio_level, is_listening, is_muted);
    response.on_hover_text(tooltip)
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
