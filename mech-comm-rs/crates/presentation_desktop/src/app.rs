use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{CollapsingHeader, Color32, RichText, ScrollArea, Ui};
use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::{PipelineStatus, SharedViewState, StageStatus};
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

        self.controller.refresh_metrics();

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
                side_panel_metrics(ui, &self.state);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            central_panel_events(ui, &self.state);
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

    let s = state.read().unwrap();
    let (status_text, status_color) = match &s.status {
        PipelineStatus::Idle => ("Idle".into(), Color32::GRAY),
        PipelineStatus::Running => ("Running".into(), Color32::GREEN),
        PipelineStatus::Error(e) => (e.clone(), Color32::RED),
    };
    ui.label(RichText::new(&status_text).color(status_color));

    ui.separator();

    let voice_on = controller
        .voice_input_enabled()
        .load(Ordering::Relaxed);
    let (mech_label, mech_color) = if voice_on {
        ("MechComm: on", Color32::GREEN)
    } else {
        ("MechComm: off", Color32::from_rgb(255, 200, 40))
    };
    ui.label(RichText::new(mech_label).color(mech_color));

    ui.separator();

    stage_indicator(ui, "mic", &s.stages.mic);
    stage_indicator(ui, "vad", &s.stages.vad);
    stage_indicator(ui, "stt", &s.stages.stt);
    stage_indicator(ui, "input", &s.stages.input);
}

fn stage_indicator(ui: &mut Ui, label: &str, status: &StageStatus) {
    let (dot, color) = match status {
        StageStatus::Ok => ("\u{25cf}", Color32::GREEN),
        StageStatus::Idle => ("\u{25cf}", Color32::from_rgb(255, 200, 40)),
        StageStatus::Error(_) => ("\u{25cf}", Color32::RED),
    };
    let response = ui.label(RichText::new(format!("{dot} {label}")).color(color));
    if let StageStatus::Error(msg) = status {
        response.on_hover_text(msg);
    }
}

fn side_panel_settings(ui: &mut Ui, controller: &UiController, state: &SharedViewState) {
    ui.heading("Settings");
    ui.separator();

    CollapsingHeader::new("Audio").default_open(true).show(ui, |ui| {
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

    CollapsingHeader::new("Presets").default_open(true).show(ui, |ui| {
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

    CollapsingHeader::new("VAD").default_open(true).show(ui, |ui| {
        ui.label("Threshold: 0.50");
        ui.label("Pre-buffer: 300 ms");
        ui.label("Min speech: 100 ms");
        ui.label("Min silence: 500 ms");
    });

    CollapsingHeader::new("STT").default_open(true).show(ui, |ui| {
        ui.label("Engine: Vosk");
        ui.label("Language: ru");
    });

    CollapsingHeader::new("Keyboard").default_open(true).show(ui, |ui| {
        ui.label("Mode: ScanCode+Extended");
        ui.label("Delay: 50 ms");
    });
}

fn side_panel_metrics(ui: &mut Ui, state: &SharedViewState) {
    ui.separator();
    CollapsingHeader::new("Metrics").default_open(true).show(ui, |ui| {
        let s = state.read().unwrap();
        let avg = s.metrics.avg_latency_ms();
        ui.label(format!("Avg latency: {avg:.1} ms"));
        ui.label(format!("Commands: {}", s.metrics.command_count));
        ui.label(format!("Errors: {}", s.metrics.error_count));
        ui.label(format!("Dropped chunks: {}", s.metrics.dropped_chunks));
    });
}

fn central_panel_events(ui: &mut Ui, state: &SharedViewState) {
    let filter = state.read().unwrap().event_filter.clone();
    let mut local = filter.clone();
    let mut do_copy = false;

    ui.horizontal(|ui| {
        ui.heading("Event Log");
        ui.separator();
        ui.checkbox(&mut local.audio, "Audio");
        ui.checkbox(&mut local.speech, "Speech");
        ui.checkbox(&mut local.stt, "STT");
        ui.checkbox(&mut local.command, "Cmd");
        ui.checkbox(&mut local.error, "Err");
        if ui.button("Copy").clicked() {
            do_copy = true;
        }
    });

    if local != filter {
        state.write().unwrap().event_filter = local;
    }

    ui.separator();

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
    ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
        for event in &s.events {
            if !s.event_filter.matches(event) {
                continue;
            }
            let text = format_event(event);
            match event_color(event) {
                Some(color) => {
                    ui.label(RichText::new(&text).color(color));
                }
                None => {
                    ui.label(&text);
                }
            }
        }
    });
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
        PipelineEvent::CommandExecuted { schema_id, action } => {
            format!("[Executed] {schema_id} \u{2192} {action}")
        }
        PipelineEvent::Error { source, context } => {
            format!("[Error] {source}: {context}")
        }
    }
}

fn event_color(event: &PipelineEvent) -> Option<Color32> {
    match event {
        PipelineEvent::Error { .. } => Some(Color32::from_rgb(255, 120, 120)),
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandExecuted { .. } => {
            Some(Color32::from_rgb(120, 255, 120))
        }
        PipelineEvent::PartialText { .. } => Some(Color32::GRAY),
        _ => None,
    }
}
