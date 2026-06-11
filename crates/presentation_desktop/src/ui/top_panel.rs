use std::sync::atomic::Ordering;

use egui::{
    Align, Align2, FontFamily, FontId, Frame, Layout, Margin, RichText, Sense, Stroke, Ui,
    ViewportCommand,
};

use crate::app_ui_command::AppUiCommand;
use crate::app_view_state::{PipelineStatus, StageStatus, UiFrameSnapshot};
use crate::controller::UiController;
use crate::retro_theme::{self, IndicatorLight};

pub(crate) const TITLE_BAR_HEIGHT: f32 = 24.0;
pub(crate) const TITLE_BAR_BUTTON_W: f32 = 26.0;
pub(crate) const TOP_CONTROLS_ROW_HEIGHT: f32 = 36.0;
const TITLE_BAR_RIGHT_PADDING: f32 = 30.0;

pub(crate) fn window_title_bar(ui: &mut Ui, ctx: &egui::Context) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), TITLE_BAR_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let old_spacing = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 0.0;
            let right_pad = TITLE_BAR_RIGHT_PADDING.min(ui.available_width());
            let drag_width = (ui.available_width() - TITLE_BAR_BUTTON_W * 3.0 - right_pad).max(0.0);
            let (drag_rect, drag_response) = ui.allocate_exact_size(
                egui::vec2(drag_width, TITLE_BAR_HEIGHT),
                Sense::click_and_drag(),
            );
            let drag_painter = ui.painter_at(drag_rect);
            drag_painter.rect_filled(drag_rect, 0.0, retro_theme::SURFACE_RAISED);
            drag_painter.text(
                drag_rect.left_center() + egui::vec2(10.0, 0.0),
                Align2::LEFT_CENTER,
                "MECH-COMM :: TACTICAL CONSOLE",
                FontId::new(11.0, FontFamily::Monospace),
                retro_theme::AMBER_DIM,
            );
            if drag_response.double_clicked() {
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            } else if drag_response.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            if retro_theme::physical_button_sized(
                ui,
                "_",
                Some(retro_theme::AMBER),
                egui::vec2(TITLE_BAR_BUTTON_W, TITLE_BAR_HEIGHT),
            )
            .clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }

            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            let maximize_label = if maximized { "❐" } else { "□" };
            if retro_theme::physical_button_sized(
                ui,
                maximize_label,
                Some(retro_theme::AMBER),
                egui::vec2(TITLE_BAR_BUTTON_W, TITLE_BAR_HEIGHT),
            )
            .clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }

            if retro_theme::physical_button_sized(
                ui,
                "X",
                Some(retro_theme::RED_ALERT),
                egui::vec2(TITLE_BAR_BUTTON_W, TITLE_BAR_HEIGHT),
            )
            .clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            let _ = ui.allocate_exact_size(egui::vec2(right_pad, TITLE_BAR_HEIGHT), Sense::hover());
            ui.spacing_mut().item_spacing.x = old_spacing;
        },
    );
}

pub(crate) fn top_panel_controls(ui: &mut Ui, controller: &UiController, frame: &UiFrameSnapshot) {
    let is_idle = frame.status == PipelineStatus::Idle;
    let pipeline_status = frame.status.clone();
    let stages = frame.stages.clone();
    let audio_level = frame.metrics.audio_level;
    let voice_on = controller.voice_input_enabled().load(Ordering::Relaxed);

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), TOP_CONTROLS_ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            retro_theme::brand_lockup(ui, "MECH-COMM", "COMBAT VOICE LINK");

            let (status_label, status_light, status_hover) = match &pipeline_status {
                PipelineStatus::Idle => (
                    "IDLE",
                    IndicatorLight::Yellow,
                    "Pipeline is stopped.".to_owned(),
                ),
                PipelineStatus::Running => (
                    "RUNNING",
                    IndicatorLight::Green,
                    "Pipeline is running.".to_owned(),
                ),
                PipelineStatus::Error(err) => ("ERROR", IndicatorLight::Red, err.clone()),
            };
            let pipeline_running = matches!(pipeline_status, PipelineStatus::Running);
            let power_label = if is_idle { "START COMMS" } else { "STOP COMMS" };
            let power_accent = if is_idle {
                retro_theme::GREEN_OK
            } else {
                retro_theme::RED_ALERT
            };
            if retro_theme::physical_button_sized(
                ui,
                power_label,
                Some(power_accent),
                egui::vec2(118.0, 28.0),
            )
            .clicked()
            {
                if is_idle {
                    controller.handle(AppUiCommand::StartListening);
                } else {
                    controller.handle(AppUiCommand::StopListening);
                }
            }
            retro_theme::cockpit_indicator(ui, status_label, status_light, &status_hover);

            if retro_theme::channel_gate_toggle(
                ui,
                voice_on,
                pipeline_running,
                "Toggle whether recognized voice commands are sent to the game.",
            )
            .clicked()
            {
                controller.handle(AppUiCommand::ToggleVoiceInput);
            }
            retro_theme::voice_carrier_scope(
                ui,
                audio_level,
                pipeline_running,
                !voice_on,
                "Decorative voice carrier scope driven by microphone energy.",
            );

            let remaining_width = ui.available_width().max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(remaining_width, TOP_CONTROLS_ROW_HEIGHT),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        stage_indicator(ui, "MIC", &stages.mic, "Microphone / audio capture.");
                        stage_indicator(ui, "VAD", &stages.vad, "Voice activity detection.");
                        stage_indicator(ui, "STT", &stages.stt, "Speech-to-text recognition.");
                        stage_indicator(
                            ui,
                            "INP",
                            &stages.input,
                            "Command to keyboard / game input.",
                        );
                    });
                },
            );
        },
    );
}

fn stage_indicator(ui: &mut Ui, label: &str, status: &StageStatus, summary: &'static str) {
    let light = stage_indicator_light(status);
    let hover = match status {
        StageStatus::Error(msg) => format!("{summary}\n\nError:\n{msg}"),
        StageStatus::Idle => format!("{summary}\n\nStatus: idle"),
        StageStatus::Ok => format!("{summary}\n\nStatus: active"),
    };
    retro_theme::cockpit_indicator(ui, label, light, &hover);
}

fn stage_indicator_light(status: &StageStatus) -> IndicatorLight {
    match status {
        StageStatus::Ok => IndicatorLight::Green,
        StageStatus::Idle => IndicatorLight::Yellow,
        StageStatus::Error(_) => IndicatorLight::Red,
    }
}

pub(crate) fn error_banner(ui: &mut Ui, controller: &UiController, message: &str) {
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
                Some(retro_theme::TEXT_DIM),
                egui::vec2(72.0, 22.0),
            )
            .clicked()
            {
                controller.handle(AppUiCommand::DismissLastError);
            }
        });
    });
}

pub(crate) fn bottom_status_bar(
    ui: &mut Ui,
    controller: &UiController,
    frame: &UiFrameSnapshot,
    uptime_secs: f64,
) {
    let status = frame.status.clone();
    let avg_latency = frame.metrics.avg_latency_ms();
    let active = controller.settings().active_snapshot().ok();
    let (sample_rate, frame_ms) = match active {
        Some(cfg) => (cfg.audio.sample_rate, cfg.audio.frame_ms),
        None => (16_000, 30),
    };

    ui.horizontal(|ui| {
        status_tag(ui, &format!("VER {}", env!("CARGO_PKG_VERSION")));
        ui.label(
            RichText::new(format!("Pipeline: {}", pipeline_caption(&status)))
                .color(match &status {
                    PipelineStatus::Running => retro_theme::GREEN_BRIGHT,
                    PipelineStatus::Error(_) => retro_theme::RED_BRIGHT,
                    PipelineStatus::Idle => retro_theme::TEXT_DIM,
                })
                .family(FontFamily::Monospace),
        );
        ui.label(
            RichText::new(format!("Uptime: {}", format_uptime(uptime_secs)))
                .color(retro_theme::TEXT_DIM)
                .family(FontFamily::Monospace),
        );

        let remaining = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(remaining, 18.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(format!("Latency: {:.0} ms", avg_latency))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
                ui.label(RichText::new("|").color(retro_theme::TEXT_DIM));
                ui.label(
                    RichText::new(format!("Frame: {frame_ms} ms"))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
                ui.label(RichText::new("|").color(retro_theme::TEXT_DIM));
                ui.label(
                    RichText::new(format!("Sample: {sample_rate} Hz"))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
            },
        );
    });
}

fn status_tag(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(retro_theme::SURFACE_RAISED)
        .stroke(Stroke::new(1.0, retro_theme::BORDER))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .color(retro_theme::TEXT_DIM)
                    .family(FontFamily::Monospace),
            );
        });
}

fn pipeline_caption(status: &PipelineStatus) -> &'static str {
    match status {
        PipelineStatus::Idle => "IDLE",
        PipelineStatus::Running => "ACTIVE",
        PipelineStatus::Error(_) => "FAULT",
    }
}

fn format_uptime(secs: f64) -> String {
    let secs = secs.max(0.0) as u64;
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}
