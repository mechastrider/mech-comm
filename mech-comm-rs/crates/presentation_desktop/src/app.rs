use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{Color32, RichText, ScrollArea, Ui};
use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::{AppViewState, PipelineStatus, SharedViewState};
use crate::controller::UiController;

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
}

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        Self {
            controller,
            state,
            first_frame: true,
        }
    }
}

impl App for MechCommApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.first_frame {
            self.first_frame = false;
            self.controller.refresh_devices();
            self.controller.refresh_presets();
        }

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Mech-Comm");
                ui.separator();
                top_panel_controls(ui, &self.controller, &self.state);
            });
        });

        egui::SidePanel::right("side_panel")
            .min_width(200.0)
            .default_width(260.0)
            .resizable(true)
            .show(ctx, |ui| {
                side_panel_settings(ui, &self.controller, &self.state);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let state = self.state.read().unwrap();
            central_panel_events(ui, &state);
        });

        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.controller.on_stop_clicked();
    }
}

fn top_panel_controls(ui: &mut Ui, controller: &UiController, state: &SharedViewState) {
    let is_idle = {
        let s = state.read().unwrap();
        s.status == PipelineStatus::Idle
    };

    if ui
        .add_enabled(is_idle, egui::Button::new("Start"))
        .clicked()
    {
        controller.on_start_clicked();
    }
    if ui
        .add_enabled(!is_idle, egui::Button::new("Stop"))
        .clicked()
    {
        controller.on_stop_clicked();
    }

    ui.separator();

    let (status_text, status_color) = {
        let s = state.read().unwrap();
        match &s.status {
            PipelineStatus::Idle => ("Idle".into(), Color32::GRAY),
            PipelineStatus::Running => ("Running".into(), Color32::GREEN),
            PipelineStatus::Error(e) => (e.clone(), Color32::RED),
        }
    };
    ui.label(RichText::new(&status_text).color(status_color));
}

fn side_panel_settings(ui: &mut Ui, controller: &UiController, state: &SharedViewState) {
    ui.heading("Settings");
    ui.separator();

    ui.collapsing("Audio", |ui| {
        let (devices, selected_device) = {
            let s = state.read().unwrap();
            (s.devices.clone(), s.selected_device)
        };

        ui.label("Device:");
        let mut local_sel = selected_device.unwrap_or(0);
        let combo = egui::ComboBox::from_id_salt("device_select")
            .selected_text(
                devices
                    .get(local_sel)
                    .cloned()
                    .unwrap_or_else(|| "No device".into()),
            )
            .show_index(ui, &mut local_sel, devices.len().max(1), |i| {
                devices.get(i).cloned().unwrap_or_default()
            });
        if combo.changed() && !devices.is_empty() {
            controller.on_device_changed(local_sel);
        }
    });

    ui.collapsing("Presets", |ui| {
        let (presets, selected_preset) = {
            let s = state.read().unwrap();
            (s.presets.clone(), s.selected_preset.clone())
        };

        let current_text = selected_preset.as_deref().unwrap_or("(none)");
        egui::ComboBox::from_id_salt("preset_select")
            .selected_text(current_text)
            .show_ui(ui, |ui| {
                for name in &presets {
                    let sel = selected_preset.as_deref() == Some(name.as_str());
                    if ui.selectable_label(sel, name).clicked() {
                        controller.on_preset_changed(name);
                    }
                }
            });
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
                    format!("[Executed] {schema_id} \u{2192} {action}")
                }
                PipelineEvent::Error { source, context } => {
                    format!("[Error] {source}: {context}")
                }
            };
            ui.label(text);
        }
    });
}
