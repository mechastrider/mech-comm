use std::sync::Arc;

use eframe::App;
use egui::{Color32, RichText, ScrollArea, Ui};
use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::{AppViewState, SharedViewState};

pub struct MechCommApp {
    state: Arc<SharedViewState>,
}

impl MechCommApp {
    pub fn new(state: Arc<SharedViewState>) -> Self {
        Self { state }
    }
}

impl App for MechCommApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut state = self.state.write().unwrap();

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Mech-Comm");
                ui.separator();
                top_panel_controls(ui, &mut state);
            });
        });

        egui::SidePanel::right("side_panel")
            .min_width(200.0)
            .default_width(260.0)
            .resizable(true)
            .show(ctx, |ui| {
                side_panel_settings(ui);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            central_panel_events(ui, &state);
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn top_panel_controls(ui: &mut Ui, state: &mut AppViewState) {
    let is_idle = state.status_label == "Idle";

    if ui
        .add_enabled(is_idle, egui::Button::new("Start"))
        .clicked()
    {
        state.status_label = "Running".into();
    }
    if ui
        .add_enabled(!is_idle, egui::Button::new("Stop"))
        .clicked()
    {
        state.status_label = "Idle".into();
    }

    ui.separator();

    let status_color = if is_idle {
        Color32::GRAY
    } else {
        Color32::GREEN
    };
    ui.label(RichText::new(&state.status_label).color(status_color));
}

fn central_panel_events(ui: &mut Ui, state: &AppViewState) {
    ui.heading("Event Log");
    ui.separator();

    ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
        for event in &state.events {
            let text = match event {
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
                PipelineEvent::CommandExecuted { schema_id, action } => {
                    format!("[Executed] {schema_id} → {action}")
                }
                PipelineEvent::Error { source, context } => {
                    format!("[Error] {source}: {context}")
                }
            };
            ui.label(text);
        }
    });
}

fn side_panel_settings(ui: &mut Ui) {
    ui.heading("Settings");
    ui.separator();

    ui.collapsing("Audio", |ui| {
        ui.label("Sample rate: 16000 Hz");
        ui.label("Channels: 1");
        ui.label("Frame: 30 ms");
        ui.add_enabled(
            false,
            egui::TextEdit::singleline(&mut "No device selected".to_owned()),
        );
    });

    ui.collapsing("VAD", |ui| {
        ui.label("Threshold: 0.50");
        ui.label("Pre-buffer: 300 ms");
        ui.label("Min speech: 100 ms");
        ui.label("Min silence: 500 ms");
    });

    ui.collapsing("STT", |ui| {
        ui.label("Engine: Vosk");
        ui.label("Language: ru");
    });

    ui.collapsing("Keyboard", |ui| {
        ui.label("Mode: ScanCode+Extended");
        ui.label("Delay: 50 ms");
    });
}
