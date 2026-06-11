use egui::{Align, FontFamily, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui};

use crate::app_view_state::{EventFilter, UiFrameSnapshot};
use crate::event_log::{event_display_color, FilteredEventLogCache};
use crate::retro_theme;

pub(crate) fn central_panel_events(
    ui: &mut Ui,
    frame: &UiFrameSnapshot,
    filtered_cache: &mut FilteredEventLogCache,
) -> Option<EventFilter> {
    let mut local = frame.event_filter.clone();
    let mut do_copy = false;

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
                        .copy_text(filtered_cache.joined(&frame.events, &local));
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
                            if !local.matches(&entry.event) {
                                continue;
                            }
                            let line = RichText::new(entry.formatted.as_str())
                                .family(FontFamily::Monospace)
                                .size(12.0)
                                .color(
                                    event_display_color(&entry.event)
                                        .unwrap_or(retro_theme::TEXT_PRIMARY),
                                );
                            ui.label(line);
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

    if local != frame.event_filter {
        Some(local)
    } else {
        None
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
