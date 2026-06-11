use egui::{
    Align, CursorIcon, FontFamily, Layout, Margin, ResizeDirection, RichText, Stroke, Ui,
    ViewportCommand,
};

use crate::app_ui_command::AppUiCommand;
use crate::controller::UiController;
use crate::retro_theme::{self, ButtonAccent};

pub(crate) const WINDOW_RESIZE_BORDER: f32 = 6.0;

pub(crate) fn window_resize_handles(ctx: &egui::Context) {
    let rect = ctx.input(|i| i.screen_rect());
    let Some(pointer_pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let border = WINDOW_RESIZE_BORDER;
    let near_left = pointer_pos.x <= rect.left() + border;
    let near_right = pointer_pos.x >= rect.right() - border;
    let near_top = pointer_pos.y <= rect.top() + border;
    let near_bottom = pointer_pos.y >= rect.bottom() - border;

    let resize = if near_top && near_left {
        Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
    } else if near_top && near_right {
        Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
    } else if near_bottom && near_left {
        Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
    } else if near_bottom && near_right {
        Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
    } else if near_left {
        Some((ResizeDirection::West, CursorIcon::ResizeHorizontal))
    } else if near_right {
        Some((ResizeDirection::East, CursorIcon::ResizeHorizontal))
    } else if near_top {
        Some((ResizeDirection::North, CursorIcon::ResizeVertical))
    } else if near_bottom {
        Some((ResizeDirection::South, CursorIcon::ResizeVertical))
    } else {
        None
    };

    if let Some((direction, cursor)) = resize {
        ctx.set_cursor_icon(cursor);
        let should_begin_resize = ctx.input(|i| i.pointer.primary_pressed());
        if should_begin_resize {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

pub(crate) fn modal_header(ui: &mut Ui, title: &str, action_label: &str, mut action: impl FnMut()) {
    ui.horizontal(|ui| {
        ui.label(retro_theme::title_text(title));
        let remaining_width = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(remaining_width, 24.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if retro_theme::physical_button(ui, action_label, None).clicked() {
                    action();
                }
            },
        );
    });
}

pub(crate) fn modal_section_heading(ui: &mut Ui, title: &str) {
    ui.label(retro_theme::panel_heading(title));
    retro_theme::top_bar_accent_strip(ui);
    ui.add_space(2.0);
}

pub(crate) fn section_box(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let width = ui.available_width().max(1.0);
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(width);
        ui.set_width(width);
        ui.set_max_width(width);
        retro_theme::raised_frame().show(ui, |ui| {
            let inner_width = ui.available_width().max(1.0);
            ui.set_min_width(inner_width);
            ui.set_width(inner_width);
            ui.set_max_width(inner_width);
            add_contents(ui);
            let expand = ui.available_rect_before_wrap();
            ui.allocate_space(egui::vec2(expand.width(), 0.0));
        });
    });
}

pub(crate) fn side_panel_inset_block(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let width = ui.available_width().max(1.0);
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(width);
        ui.set_width(width);
        ui.set_max_width(width);
        add_contents(ui);
        let expand = ui.available_rect_before_wrap();
        ui.allocate_space(egui::vec2(expand.width(), 0.0));
    });
}

pub(crate) fn fixed_width_ui(ui: &mut Ui, width: f32, add_contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.set_max_width(width);
        ui.spacing_mut().combo_width = width;
        add_contents(ui);
    });
}

pub(crate) fn show_error_banner_panel(
    ctx: &egui::Context,
    controller: &UiController,
    message: &str,
) {
    egui::TopBottomPanel::bottom("error_banner")
        .frame(
            egui::Frame::new()
                .fill(retro_theme::SURFACE_RAISED)
                .stroke(Stroke::new(
                    1.0,
                    retro_theme::RED_ALERT.linear_multiply(0.6),
                ))
                .inner_margin(Margin::symmetric(8, 4))
                .outer_margin(Margin::ZERO),
        )
        .show(ctx, |ui| {
            error_banner(ui, controller, message);
        });
}

fn error_banner(ui: &mut Ui, controller: &UiController, message: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("⚠")
                .color(retro_theme::RED_ALERT)
                .family(FontFamily::Monospace),
        );
        ui.label(
            RichText::new(message)
                .color(retro_theme::RED_BRIGHT)
                .family(FontFamily::Monospace),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if retro_theme::physical_button_sized(
                ui,
                "DISMISS",
                Some(ButtonAccent::Dim),
                egui::vec2(72.0, 22.0),
            )
            .clicked()
            {
                controller.handle(AppUiCommand::DismissLastError);
            }
        });
    });
}
