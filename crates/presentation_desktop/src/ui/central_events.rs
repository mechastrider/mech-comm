use egui::{Align, Color32, FontFamily, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui};

use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::SharedViewState;
use crate::controller::UiController;
use crate::retro_theme;

pub(crate) fn central_panel_events(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
) {
    let filter = state.read().unwrap().event_filter.clone();
    let mut local = filter.clone();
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
                if local != filter {
                    {
                        let mut s = state.write().unwrap();
                        s.event_filter = local.clone();
                    }
                    controller.persist_event_log_filter(&local, now_secs);
                }

                if do_copy {
                    let s = state.read().unwrap();
                    let text: String = s
                        .events
                        .iter()
                        .filter(|e| s.event_filter.matches(e))
                        .map(format_event)
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(text);
                }

                let s = state.read().unwrap();
                let space = ui.available_size();
                ScrollArea::vertical()
                    .id_salt("event_log")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_width(space.x)
                    .max_height(space.y)
                    .show(ui, |ui| {
                        for event in &s.events {
                            if !s.event_filter.matches(event) {
                                continue;
                            }
                            let text = format_event(event);
                            let line = RichText::new(text)
                                .family(FontFamily::Monospace)
                                .size(12.0)
                                .color(event_color(event).unwrap_or(retro_theme::TEXT_PRIMARY));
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
}

fn format_event(event: &PipelineEvent) -> String {
    match event {
        PipelineEvent::AudioStarted { device } => {
            format!("[AudioStarted] device={device}")
        }
        PipelineEvent::AudioStopped => "[AudioStopped]".into(),
        PipelineEvent::SpeechStart { at_ms } => {
            format!("[SpeechStart] at={at_ms}ms")
        }
        PipelineEvent::SpeechEnd { at_ms } => {
            format!("[SpeechEnd] at={at_ms}ms")
        }
        PipelineEvent::PartialText { text } => {
            format!("[Partial] {text}")
        }
        PipelineEvent::FinalText { text, latency_ms } => {
            format!("[Final] {text}  ({latency_ms}ms)")
        }
        PipelineEvent::CommandRecognized {
            schema_id,
            confidence,
        } => {
            format!("[Command] {schema_id} (conf={confidence:.2})")
        }
        PipelineEvent::CommandBlocked {
            schema_id,
            confidence,
        } => {
            format!("[Blocked] {schema_id} (conf={confidence:.2}) — channel muted")
        }
        PipelineEvent::CommandExecuted { schema_id, action } => {
            format!("[Executed] {schema_id} \u{2192} {action}")
        }
        PipelineEvent::PresetChanged { preset_id } => {
            format!("[Preset] active={preset_id}")
        }
        PipelineEvent::Error { source, context } => {
            format!("[Error] {source}: {context}")
        }
    }
}

fn event_color(event: &PipelineEvent) -> Option<Color32> {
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
