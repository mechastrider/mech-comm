use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Rect, Stroke, StrokeKind};

use super::theme::{
    ButtonAccent, AMBER, AMBER_DIM, BEZEL_GRAY, BORDER, CONSOLE_BG, GREEN_BRIGHT,
    PHYSICAL_BTN_FILL, SURFACE_RAISED, TEXT_DIM, TEXT_PRIMARY,
};

pub(crate) fn paint_physical_button(
    painter: &Painter,
    rect: egui::Rect,
    label: &str,
    accent: Option<ButtonAccent>,
    is_pressed: bool,
) {
    let border = accent.map(ButtonAccent::border_color).unwrap_or(BORDER);
    let text_color = accent.map(ButtonAccent::text_color).unwrap_or(TEXT_PRIMARY);

    const LIGHT_EDGE: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
    const DARK_EDGE: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    const GRAD_TOP: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3e);

    let (top_light, bot_dark, grad_top, grad_bot) = if is_pressed {
        (DARK_EDGE, LIGHT_EDGE, PHYSICAL_BTN_FILL, GRAD_TOP)
    } else {
        (LIGHT_EDGE, DARK_EDGE, GRAD_TOP, PHYSICAL_BTN_FILL)
    };

    let bw = 2.0_f32;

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

    painter.rect_stroke(
        rect,
        CornerRadius::from(1),
        Stroke::new(1.0, border),
        StrokeKind::Outside,
    );

    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(12.0, FontFamily::Monospace),
        text_color,
    );
}

pub(crate) fn paint_voice_carrier_scope(
    painter: &Painter,
    rect: egui::Rect,
    audio_level: f32,
    is_listening: bool,
    is_muted: bool,
    time: f32,
) {
    const WAVE_SAMPLES: usize = 72;
    const BAR_COUNT: usize = 22;

    let level = audio_level.clamp(0.0, 1.0);
    let active_level = if is_listening { level } else { 0.0 };

    painter.rect_filled(rect, 2.0, SURFACE_RAISED);
    painter.rect_stroke(
        rect,
        CornerRadius::from(3),
        Stroke::new(1.0, BORDER),
        StrokeKind::Outside,
    );

    let screen = rect.shrink2(egui::vec2(5.0, 4.0));
    painter.rect_filled(screen, 1.0, CONSOLE_BG);
    painter.rect_stroke(
        screen,
        CornerRadius::from(1),
        Stroke::new(1.0, AMBER_DIM),
        StrokeKind::Outside,
    );

    let grid_color = AMBER_DIM.linear_multiply(0.22);
    for i in 1..6 {
        let x = egui::lerp(screen.left()..=screen.right(), i as f32 / 6.0);
        painter.line_segment(
            [egui::pos2(x, screen.top()), egui::pos2(x, screen.bottom())],
            Stroke::new(1.0, grid_color),
        );
    }
    for i in 1..3 {
        let y = egui::lerp(screen.top()..=screen.bottom(), i as f32 / 3.0);
        painter.line_segment(
            [egui::pos2(screen.left(), y), egui::pos2(screen.right(), y)],
            Stroke::new(1.0, grid_color),
        );
    }

    let scope = screen.shrink2(egui::vec2(8.0, 3.0));
    let center_y = scope.center().y;
    let signal = if !is_listening {
        TEXT_DIM.linear_multiply(0.65)
    } else if is_muted {
        AMBER
    } else {
        GREEN_BRIGHT
    };
    let bar_color = signal.linear_multiply(if is_listening { 0.18 } else { 0.06 });
    let bar_w = (scope.width() / BAR_COUNT as f32 * 0.48).max(1.0);
    for i in 0..BAR_COUNT {
        let t = if BAR_COUNT > 1 {
            i as f32 / (BAR_COUNT - 1) as f32
        } else {
            0.0
        };
        let x = egui::lerp(scope.left()..=scope.right(), t);
        let motion =
            ((time * 3.1 + i as f32 * 0.83).sin() + (time * 1.7 + i as f32 * 1.91).cos()) * 0.5;
        let idle = 0.08 + 0.04 * (time * 2.0 + i as f32).sin().abs();
        let energy = idle + active_level * (0.35 + 0.65 * motion.abs());
        let h = (scope.height() * energy).clamp(1.0, scope.height());
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(x, center_y), egui::vec2(bar_w, h)),
            0.0,
            bar_color,
        );
    }

    let amp = scope.height() * (0.08 + active_level * 0.44);
    let mut points = [egui::Pos2::ZERO; WAVE_SAMPLES];
    for (i, point) in points.iter_mut().enumerate() {
        let t = i as f32 / (WAVE_SAMPLES - 1) as f32;
        let x = egui::lerp(scope.left()..=scope.right(), t);
        let carrier = (t * 42.0 + time * 7.0).sin() * 0.55
            + (t * 83.0 - time * 4.2).sin() * 0.30
            + (t * 131.0 + time * 2.1).cos() * 0.15;
        let envelope = 0.55 + 0.45 * (t * std::f32::consts::TAU).sin().abs();
        let y = center_y - carrier * envelope * amp;
        *point = egui::pos2(x, y);
    }

    let glow_stroke = Stroke::new(4.0, signal.linear_multiply(0.18 + active_level * 0.18));
    let core_stroke = Stroke::new(1.4, signal);
    for window in points.windows(2) {
        let segment = [window[0], window[1]];
        painter.line_segment(segment, glow_stroke);
    }
    for window in points.windows(2) {
        let segment = [window[0], window[1]];
        painter.line_segment(segment, core_stroke);
    }

    painter.text(
        screen.left_top() + egui::vec2(5.0, 1.0),
        Align2::LEFT_TOP,
        "VOICE CARRIER",
        FontId::new(8.0, FontFamily::Monospace),
        AMBER,
    );
    if is_listening && is_muted {
        painter.text(
            screen.right_top() + egui::vec2(-5.0, 1.0),
            Align2::RIGHT_TOP,
            "MUTED",
            FontId::new(8.0, FontFamily::Monospace),
            AMBER.linear_multiply(0.85),
        );
    }
    scanline_overlay(painter, screen);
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

/// Paint CRT scanline overlay over `rect` — repeating 2 px transparent / 2 px darkened bands,
/// matching the HTML mockup's `repeating-linear-gradient(0deg, transparent 2px, rgba(0,0,0,0.15) 4px)`.
pub fn scanline_overlay(painter: &Painter, rect: egui::Rect) {
    let scanline_color = Color32::from_rgba_premultiplied(0, 0, 0, 38);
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
