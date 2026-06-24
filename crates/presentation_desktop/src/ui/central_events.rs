use egui::{
    Align, Align2, Color32, FontFamily, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui,
};

use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::{EventFilter, UiFrameSnapshot};
use crate::event_log::filtered_lines_for_copy;
use crate::retro_theme;

#[derive(Debug, Default)]
pub(crate) struct CentralEventsResponse {
    pub filter: Option<EventFilter>,
    pub report_event_id: Option<u64>,
}

pub(crate) fn central_panel_events(ui: &mut Ui, frame: &UiFrameSnapshot) -> CentralEventsResponse {
    let mut local = frame.event_filter.clone();
    let mut do_copy = false;
    let mut report_event_id = None;

    let event_log_panel = retro_theme::panel_frame_no_stroke().show(ui, |ui| {
        Frame::new()
            .fill(retro_theme::SURFACE)
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(retro_theme::panel_heading("EVENT LOG"));
                    filter_toggle(ui, "Audio", &mut local.audio);
                    filter_toggle(ui, "Speech", &mut local.speech);
                    filter_toggle(ui, "STT", &mut local.stt);
                    filter_toggle(ui, "Cmd", &mut local.command);
                    filter_toggle(ui, "Err", &mut local.error);

                    let remaining = ui.available_width().max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(remaining, 22.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if retro_theme::physical_button(ui, "COPY", None).clicked() {
                                do_copy = true;
                            }
                        },
                    );
                });
            });

        retro_theme::top_bar_accent_strip(ui);

        let console_body = Frame::new()
            .fill(retro_theme::CONSOLE_BG)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                if do_copy {
                    ui.ctx()
                        .copy_text(filtered_lines_for_copy(&frame.events, &local));
                }

                let space = ui.available_size();
                ScrollArea::vertical()
                    .id_salt("event_log")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_width(space.x)
                    .max_height(space.y)
                    .show(ui, |ui| {
                        for entry in &frame.events {
                            if !local.matches_category(entry.category) {
                                continue;
                            }
                            if draw_event_row(ui, frame.dev.enabled, entry) {
                                report_event_id = Some(entry.id);
                            }
                        }
                        ui.add_space(3.0);
                    });
            });

        let console_rect = console_body.response.rect;
        let scan_bottom = (console_rect.max.y - 18.0).max(console_rect.min.y + 8.0);
        let scan_rect = console_rect.with_max_y(scan_bottom);
        if scan_rect.height() > 8.0 {
            let painter = ui.painter_at(scan_rect);
            retro_theme::scanline_overlay(&painter, scan_rect);
        }
    });
    retro_theme::paint_main_console_edges(
        &ui.painter_at(event_log_panel.response.rect),
        event_log_panel.response.rect,
    );

    CentralEventsResponse {
        filter: (local != frame.event_filter).then_some(local),
        report_event_id,
    }
}

fn draw_event_row(
    ui: &mut Ui,
    dev_enabled: bool,
    entry: &crate::event_log::LoggedPipelineEvent,
) -> bool {
    let mut clicked = false;
    let can_report = dev_enabled && matches!(entry.event, PipelineEvent::FinalText { .. });
    let text_color = event_display_color(&entry.event).unwrap_or(retro_theme::TEXT_PRIMARY);
    let line = RichText::new(entry.formatted.as_str())
        .family(FontFamily::Monospace)
        .size(12.0)
        .color(text_color);
    let label_response = ui.label(line);

    let icon_size = egui::vec2(18.0, 16.0);
    let icon_x = (label_response.rect.left() - icon_size.x - 6.0).max(ui.clip_rect().left() + 2.0);
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(icon_x, label_response.rect.center().y - icon_size.y * 0.5),
        icon_size,
    );
    let row_rect = label_response
        .rect
        .union(icon_rect)
        .expand2(egui::vec2(2.0, 2.0));
    let pointer_inside_row = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| row_rect.contains(pos));

    if can_report {
        let icon_response = ui
            .interact(
                icon_rect,
                ui.make_persistent_id(("stt_problem_report", entry.id)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Mark STT issue");

        if pointer_inside_row {
            let painter = ui.painter_at(icon_rect);
            painter.rect_filled(icon_rect, 2.0, retro_theme::SURFACE_RAISED);
            painter.rect_stroke(
                icon_rect,
                2.0,
                Stroke::new(1.0, retro_theme::YELLOW_BRIGHT),
                StrokeKind::Inside,
            );
            painter.text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                "!",
                FontId::monospace(11.0),
                retro_theme::YELLOW_BRIGHT,
            );
        }

        if icon_response.clicked() {
            clicked = true;
        }
    }

    clicked
}

fn event_display_color(event: &PipelineEvent) -> Option<Color32> {
    match event {
        PipelineEvent::Error { .. } => Some(Color32::from_rgb(255, 120, 120)),
        PipelineEvent::CommandBlocked { .. } => Some(retro_theme::YELLOW_BRIGHT),
        PipelineEvent::CommandRecognized { .. }
        | PipelineEvent::CommandExecuted { .. }
        | PipelineEvent::PresetChanged { .. } => Some(retro_theme::GREEN_BRIGHT),
        PipelineEvent::PartialText { .. } => Some(retro_theme::TEXT_DIM),
        PipelineEvent::FinalText { .. } => Some(retro_theme::AMBER),
        PipelineEvent::AudioStarted { .. }
        | PipelineEvent::AudioStopped
        | PipelineEvent::SpeechStart { .. }
        | PipelineEvent::SpeechEnd { .. } => Some(Color32::from_rgb(0x99, 0x99, 0x99)),
    }
}

fn filter_toggle(ui: &mut Ui, label: &str, value: &mut bool) {
    let fill = if *value {
        retro_theme::SURFACE
    } else {
        retro_theme::SURFACE_RAISED
    };
    let stroke = if *value {
        retro_theme::GREEN_OK
    } else {
        retro_theme::BORDER
    };
    let text = if *value {
        retro_theme::GREEN_BRIGHT
    } else {
        retro_theme::TEXT_DIM
    };
    let response = ui.add(
        egui::Button::new(
            RichText::new(label)
                .small()
                .color(text)
                .family(FontFamily::Monospace),
        )
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke)),
    );
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        *value = !*value;
    }
}
