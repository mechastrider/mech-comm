use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{
    Align, Align2, CollapsingHeader, Color32, CursorIcon, FontFamily, FontId, Frame, Key, Layout,
    Margin, Modal, Modifiers, ResizeDirection, RichText, ScrollArea, Sense, Stroke, Ui,
    ViewportCommand,
};
use mech_comm_application::dto::{
    ConfigSaveState, KeyInputMode, PipelineEvent, SherpaHotwordsMode, SherpaMode, SttEngineKind,
};

use crate::app_view_state::{ApplyJobState, PipelineStatus, SharedViewState, StageStatus};
use crate::controller::UiController;
use crate::model_picker::{sherpa_folder_row, silero_onnx_row, vosk_folder_row, ModelScanCache};
use crate::retro_theme::{self, IndicatorLight};

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
    model_scan: ModelScanCache,
    session_started_secs: f64,
    side_panel_width: f32,
}

const SIDE_PANEL_EXPANDED: f32 = 320.0;
const SIDE_PANEL_COLLAPSED: f32 = 24.0;
const SIDE_PANEL_CONTENT_RIGHT_GUTTER: f32 = 8.0;
const TITLE_BAR_HEIGHT: f32 = 24.0;
const TITLE_BAR_BUTTON_W: f32 = 26.0;
const TOP_CONTROLS_ROW_HEIGHT: f32 = 36.0;
const WINDOW_RESIZE_BORDER: f32 = 6.0;
const TITLE_BAR_RIGHT_PADDING: f32 = 30.0;

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        let collapsed = controller
            .settings()
            .active_snapshot()
            .map(|c| c.ui.side_panel.collapsed)
            .unwrap_or(false);
        Self {
            controller,
            state,
            first_frame: true,
            model_scan: ModelScanCache::default(),
            session_started_secs: 0.0,
            side_panel_width: if collapsed {
                SIDE_PANEL_COLLAPSED
            } else {
                SIDE_PANEL_EXPANDED
            },
        }
    }
}

impl App for MechCommApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        if self.first_frame {
            self.first_frame = false;
            self.session_started_secs = now;
            retro_theme::init(ctx);
            self.controller.refresh_devices();
            self.controller.refresh_presets();
            self.controller.sync_view_from_persisted_settings(now);
            self.controller.begin_first_run_if_needed();
        }

        self.controller.refresh_metrics();
        self.controller.tick_settings_persist(now);
        self.controller.poll_apply_job();

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(retro_theme::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO)
                    .outer_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = retro_theme::SURFACE;
                let top_panel = retro_theme::panel_frame_no_stroke()
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        window_title_bar(ui, ctx);
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .inner_margin(Margin {
                                left: 8,
                                right: 8,
                                top: 0,
                                bottom: 8,
                            })
                            .show(ui, |ui| {
                                top_panel_controls(ui, &self.controller, &self.state);
                            });
                    });
                retro_theme::paint_top_panel_edges(
                    &ui.painter_at(top_panel.response.rect),
                    top_panel.response.rect,
                );
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(retro_theme::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO)
                    .outer_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = retro_theme::SURFACE;
                let status_bar = retro_theme::panel_frame_no_stroke()
                    .inner_margin(Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 4,
                    })
                    .show(ui, |ui| {
                        bottom_status_bar(
                            ui,
                            &self.controller,
                            &self.state,
                            now - self.session_started_secs,
                        );
                    });
                retro_theme::paint_bottom_panel_edges(
                    &ui.painter_at(status_bar.response.rect),
                    status_bar.response.rect,
                );
            });

        // Animated side panel
        let collapsed = self
            .controller
            .settings()
            .active_snapshot()
            .map(|c| c.ui.side_panel.collapsed)
            .unwrap_or(false);
        let target_width = if collapsed {
            SIDE_PANEL_COLLAPSED
        } else {
            SIDE_PANEL_EXPANDED
        };
        let t = ctx.input(|i| i.stable_dt).min(0.1) * 12.0;
        self.side_panel_width = egui::lerp(self.side_panel_width..=target_width, t.clamp(0.0, 1.0));
        if (self.side_panel_width - target_width).abs() > 0.5 {
            ctx.request_repaint();
        } else {
            self.side_panel_width = target_width;
        }

        let is_expanded = self.side_panel_width > SIDE_PANEL_COLLAPSED + 10.0;

        egui::SidePanel::right("side_panel")
            .exact_width(self.side_panel_width)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(retro_theme::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                let side_panel_rect = ui.max_rect();
                let default_item_spacing = ui.style().spacing.item_spacing;
                // Keep the collapse strip, separator and content perfectly flush.
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    // --- Collapse toggle strip (left edge) ---
                    let strip_w = SIDE_PANEL_COLLAPSED.min(ui.available_width());
                    let (strip_rect, strip_response) = ui.allocate_exact_size(
                        egui::vec2(strip_w, ui.available_height()),
                        Sense::click(),
                    );
                    let strip_painter = ui.painter_at(strip_rect);
                    strip_painter.rect_filled(strip_rect, 0.0, retro_theme::SURFACE_RAISED);
                    let chevron = if collapsed { "\u{25C0}" } else { "\u{25B6}" };
                    strip_painter.text(
                        strip_rect.center(),
                        Align2::CENTER_CENTER,
                        chevron,
                        FontId::new(12.0, FontFamily::Monospace),
                        if strip_response.hovered() {
                            retro_theme::AMBER
                        } else {
                            retro_theme::TEXT_DIM
                        },
                    );
                    if collapsed {
                        let cx = strip_rect.center().x;
                        let top = strip_rect.center().y + 16.0;
                        for (i, ch) in "SETTINGS".chars().enumerate() {
                            strip_painter.text(
                                egui::pos2(cx, top + i as f32 * 13.0),
                                Align2::CENTER_CENTER,
                                ch.to_string(),
                                FontId::new(9.0, FontFamily::Monospace),
                                retro_theme::TEXT_DIM.linear_multiply(0.5),
                            );
                        }
                    }
                    if strip_response.clicked() {
                        let new_state = mech_comm_application::dto::SidePanelState {
                            collapsed: !collapsed,
                            ..self
                                .controller
                                .settings()
                                .active_snapshot()
                                .map(|c| c.ui.side_panel)
                                .unwrap_or_default()
                        };
                        self.controller.persist_side_panel_state(&new_state, now);
                    }

                    // --- Separator line (1px) between strip and content ---
                    if is_expanded {
                        let (sep_rect, _) = ui.allocate_exact_size(
                            egui::vec2(1.0, ui.available_height()),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(sep_rect, 0.0, retro_theme::BORDER);
                    }

                    // --- Content area (uses remaining space) ---
                    if is_expanded && ui.available_width() > 10.0 {
                        let content_w =
                            (ui.available_width() - SIDE_PANEL_CONTENT_RIGHT_GUTTER).max(1.0);
                        let content_h = ui.available_height();
                        ui.allocate_ui_with_layout(
                            egui::vec2(content_w, content_h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = default_item_spacing;
                                egui::Frame::new()
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        side_panel_settings(ui, &self.controller, &self.state, now);
                                        side_panel_metrics(ui, &self.state);
                                    });
                            },
                        );
                    }
                });
                retro_theme::paint_right_outer_edge(
                    &ui.painter_at(side_panel_rect),
                    side_panel_rect,
                );
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(retro_theme::PANEL_BG))
            .show(ctx, |ui| {
                central_panel_events(ui, &self.controller, &self.state, now);
            });

        let scan_models = {
            let s = self.state.read().unwrap();
            s.advanced_settings_open || s.first_run_wizard_open
        };
        let model_suggestions = self.model_scan.suggestions(now, scan_models);

        advanced_settings_window(ctx, &self.controller, &self.state, model_suggestions);
        first_run_wizard_window(ctx, &self.controller, &self.state, now, model_suggestions);
        window_resize_handles(ctx);

        let repaint_ms = {
            let s = self.state.read().unwrap();
            if s.status == PipelineStatus::Idle {
                100
            } else {
                33
            }
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.controller.on_stop_clicked();
    }
}

fn top_panel_controls(ui: &mut Ui, controller: &UiController, state: &SharedViewState) {
    let (is_idle, pipeline_status, stages, audio_level, voice_on) = {
        let s = state.read().unwrap();
        (
            s.status == PipelineStatus::Idle,
            s.status.clone(),
            s.stages.clone(),
            s.metrics.audio_level,
            controller.voice_input_enabled().load(Ordering::Relaxed),
        )
    };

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
                    controller.on_start_clicked();
                } else {
                    controller.on_stop_clicked();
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
                controller.toggle_voice_input_enabled();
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

fn window_title_bar(ui: &mut Ui, ctx: &egui::Context) {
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

fn window_resize_handles(ctx: &egui::Context) {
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

fn stage_indicator(ui: &mut Ui, label: &str, status: &StageStatus, summary: &'static str) {
    let light = stage_indicator_light(status);
    let hover = match status {
        StageStatus::Error(msg) => format!("{summary}\n\nError:\n{msg}"),
        StageStatus::Idle => format!("{summary}\n\nStatus: idle"),
        StageStatus::Ok => format!("{summary}\n\nStatus: active"),
    };
    retro_theme::cockpit_indicator(ui, label, light, &hover);
}

fn save_status_label(s: &crate::app_view_state::AppViewState) -> String {
    match &s.config_save_state {
        ConfigSaveState::Idle => String::new(),
        ConfigSaveState::Saving => "Config: saving…".into(),
        ConfigSaveState::Saved => "Config: saved".into(),
        ConfigSaveState::Failed(e) => format!("Config: save failed ({e})"),
    }
}

fn apply_status_label(controller: &UiController) -> String {
    match controller.apply_job().lock() {
        Ok(g) => match &*g {
            ApplyJobState::Idle => String::new(),
            ApplyJobState::Working => "Applying engine settings…".into(),
            ApplyJobState::Done(_) => String::new(),
        },
        Err(_) => String::new(),
    }
}

fn side_panel_settings(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
) {
    ui.label(retro_theme::panel_heading("SETTINGS"));
    retro_theme::top_bar_accent_strip(ui);
    ui.add_space(4.0);

    {
        let s = state.read().unwrap();
        let t = save_status_label(&s);
        if !t.is_empty() {
            ui.label(RichText::new(t).color(retro_theme::TEXT_DIM));
        }
    }
    let a = apply_status_label(controller);
    if !a.is_empty() {
        ui.label(RichText::new(a).color(retro_theme::YELLOW_BRIGHT));
    }

    side_panel_inset_block(ui, |ui| {
        let button_width = ui.available_width().max(1.0);
        let inner_resp = retro_theme::physical_button_sized(
            ui,
            "ADVANCED...",
            None,
            egui::vec2(button_width, 26.0),
        );
        if inner_resp.clicked() {
            controller.open_advanced_settings();
        }
    });

    ui.add_space(8.0);

    // Read persisted section open/close state
    let mut panel_state = controller
        .settings()
        .active_snapshot()
        .map(|c| c.ui.side_panel)
        .unwrap_or_default();

    side_panel_inset_block(ui, |ui| {
        section_box(ui, |ui| {
            let open = collapsing_section(
                ui,
                "Audio",
                panel_state.sections.audio,
                "section_audio",
                |ui| {
                    let (devices, selected_device) = {
                        let s = state.read().unwrap();
                        (s.devices.clone(), s.selected_device)
                    };

                    ui.label(RichText::new("Device").color(retro_theme::TEXT_DIM));
                    let mut local_sel = selected_device.unwrap_or(0);
                    let combo_width = (ui.available_width() - 6.0).max(80.0);
                    let selected_device_text_full = devices
                        .get(local_sel)
                        .cloned()
                        .unwrap_or_else(|| "No device".into());
                    let selected_device_text =
                        combo_selected_text_fit(ui, &selected_device_text_full, combo_width - 26.0);
                    let mut changed = false;
                    fixed_width_ui(ui, combo_width, |ui| {
                        egui::ComboBox::from_id_salt("device_select")
                            .width(combo_width)
                            .selected_text(selected_device_text)
                            .show_ui(ui, |ui| {
                                for (idx, name) in devices.iter().enumerate() {
                                    let response = ui.selectable_label(local_sel == idx, name);
                                    let response = response.on_hover_text(name);
                                    if response.clicked() {
                                        local_sel = idx;
                                        changed = true;
                                    }
                                }
                            });
                    });
                    if changed && !devices.is_empty() {
                        controller.on_device_changed(local_sel, now_secs);
                    }
                },
            );
            panel_state.sections.audio = open;
        });
    });

    side_panel_inset_block(ui, |ui| {
        section_box(ui, |ui| {
            let open = collapsing_section(
                ui,
                "Presets",
                panel_state.sections.presets,
                "section_presets",
                |ui| {
                    let (presets, selected_preset) = {
                        let s = state.read().unwrap();
                        (s.presets.clone(), s.selected_preset.clone())
                    };

                    let current_text = selected_preset.as_deref().unwrap_or("(none)");
                    let combo_width = (ui.available_width() - 6.0).max(80.0);
                    let selected_preset_text =
                        combo_selected_text_fit(ui, current_text, combo_width - 26.0);
                    fixed_width_ui(ui, combo_width, |ui| {
                        egui::ComboBox::from_id_salt("preset_select")
                            .width(combo_width)
                            .selected_text(selected_preset_text)
                            .show_ui(ui, |ui| {
                                for name in &presets {
                                    let sel = selected_preset.as_deref() == Some(name.as_str());
                                    if ui.selectable_label(sel, name).clicked() {
                                        controller.on_preset_changed(name, now_secs, true);
                                    }
                                }
                            });
                    });
                    ui.add_space(6.0);
                    let can_reload = selected_preset.is_some();
                    let reload_clicked = ui
                        .add_enabled_ui(can_reload, |ui| {
                            let button_width = (ui.available_width() - 6.0).max(80.0);
                            retro_theme::physical_button_sized(
                                ui,
                                "RELOAD PRESET",
                                Some(retro_theme::AMBER),
                                egui::vec2(button_width, 24.0),
                            )
                        })
                        .inner
                        .clicked();
                    if reload_clicked {
                        controller.reload_selected_preset(now_secs);
                    }
                },
            );
            panel_state.sections.presets = open;
        });
    });

    if let Ok(active) = controller.settings().active_snapshot() {
        side_panel_inset_block(ui, |ui| {
            section_box(ui, |ui| {
                let open =
                    collapsing_section(ui, "VAD", panel_state.sections.vad, "section_vad", |ui| {
                        settings_value_row(ui, "Threshold", format!("{:.2}", active.vad.threshold));
                        settings_value_row(
                            ui,
                            "Pre-buffer",
                            format!("{} ms", active.vad.pre_buffer_ms),
                        );
                        settings_value_row(
                            ui,
                            "Min speech",
                            format!("{} ms", active.vad.min_speech_ms),
                        );
                        settings_value_row(
                            ui,
                            "Min silence",
                            format!("{} ms", active.vad.min_silence_ms),
                        );
                    });
                panel_state.sections.vad = open;
            });
        });

        side_panel_inset_block(ui, |ui| {
            section_box(ui, |ui| {
                let open =
                    collapsing_section(ui, "STT", panel_state.sections.stt, "section_stt", |ui| {
                        let engine = match active.stt.engine {
                            SttEngineKind::Vosk => "vosk",
                            SttEngineKind::Sherpa => "sherpa",
                        };
                        settings_value_row(ui, "Engine", engine);
                        match active.stt.engine {
                            SttEngineKind::Vosk => {
                                settings_value_row(ui, "Language", active.stt.language.as_str());
                                if active.stt.model_path.is_empty() {
                                    settings_value_row_colored(
                                        ui,
                                        "Vosk folder",
                                        "(not set)",
                                        retro_theme::YELLOW_BRIGHT,
                                    );
                                } else {
                                    settings_value_row(
                                        ui,
                                        "Vosk folder",
                                        active.stt.model_path.as_str(),
                                    );
                                }
                            }
                            SttEngineKind::Sherpa => {
                                let mode = match active.stt.sherpa.mode {
                                    SherpaMode::StreamingTransducer => "streaming_transducer",
                                    SherpaMode::OfflineTransducer => "offline_transducer",
                                    SherpaMode::OfflineSenseVoice => "offline_sense_voice",
                                };
                                let hotwords_mode = match active.stt.sherpa.hotwords_mode {
                                    SherpaHotwordsMode::Phrases => "phrases",
                                    SherpaHotwordsMode::Words => "words",
                                };
                                settings_value_row(ui, "Mode", mode);
                                settings_value_row(ui, "Hotwords mode", hotwords_mode);
                                settings_value_row(
                                    ui,
                                    "Language",
                                    active.stt.sherpa.language.as_str(),
                                );
                                if active.stt.sherpa.model_dir.is_empty() {
                                    settings_value_row_colored(
                                        ui,
                                        "Sherpa dir",
                                        "(not set)",
                                        retro_theme::YELLOW_BRIGHT,
                                    );
                                } else {
                                    settings_value_row(
                                        ui,
                                        "Sherpa dir",
                                        active.stt.sherpa.model_dir.as_str(),
                                    );
                                }
                                settings_value_row(
                                    ui,
                                    "Hotwords score",
                                    format!("{:.2}", active.stt.sherpa.hotwords_score),
                                );
                            }
                        }
                    });
                panel_state.sections.stt = open;
            });
        });

        side_panel_inset_block(ui, |ui| {
            section_box(ui, |ui| {
                let open = collapsing_section(
                    ui,
                    "Keyboard",
                    panel_state.sections.keyboard,
                    "section_keyboard",
                    |ui| {
                        let mode = match active.keyboard.mode {
                            KeyInputMode::VK => "VK",
                            KeyInputMode::ScanCode => "ScanCode",
                            KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                        };
                        settings_value_row(ui, "Mode", mode);
                        settings_value_row(
                            ui,
                            "Delay",
                            format!("{} ms", active.keyboard.default_delay_ms),
                        );
                    },
                );
                panel_state.sections.keyboard = open;
            });
        });
    }

    // Persist section state if any section changed
    let original = controller
        .settings()
        .active_snapshot()
        .map(|c| c.ui.side_panel)
        .unwrap_or_default();
    if panel_state.sections != original.sections {
        controller.persist_side_panel_state(&panel_state, now_secs);
    }
}

fn advanced_settings_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    models: &crate::model_picker::ModelSuggestions,
) {
    if !state.read().unwrap().advanced_settings_open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_advanced_settings")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame()
            .show(ui, |ui| {
                Frame::new()
                    .fill(retro_theme::SURFACE)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        modal_header(ui, "ADVANCED SETTINGS", "CLOSE", || {
                            controller.close_advanced_settings();
                        });
                        ui.label(
                            RichText::new(
                                "Risky parameters require Apply and stop the pipeline if it is running.",
                            )
                            .color(retro_theme::TEXT_DIM),
                        );
                    });

                retro_theme::top_bar_accent_strip(ui);

                Frame::new()
                    .fill(retro_theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        let mut draft = state.read().unwrap().settings_draft.clone();

                        ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "STT");
                                stt_engine_row(ui, &mut draft.stt.engine, "adv_stt_engine");
                                match draft.stt.engine {
                                    SttEngineKind::Vosk => {
                                        vosk_folder_row(
                                            ui,
                                            &mut draft.stt.model_path,
                                            &models.vosk_folders,
                                            "adv_stt",
                                        );
                                    }
                                    SttEngineKind::Sherpa => {
                                        sherpa_mode_row(
                                            ui,
                                            &mut draft.stt.sherpa.mode,
                                            "adv_sherpa_mode",
                                        );
                                        sherpa_folder_row(
                                            ui,
                                            &mut draft.stt.sherpa.model_dir,
                                            &models.sherpa_folders,
                                            "adv_sherpa",
                                        );
                                    }
                                }
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Language").color(retro_theme::TEXT_DIM));
                                    match draft.stt.engine {
                                        SttEngineKind::Vosk => {
                                            ui.add(
                                                egui::TextEdit::singleline(&mut draft.stt.language)
                                                    .desired_width(140.0),
                                            );
                                        }
                                        SttEngineKind::Sherpa => {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut draft.stt.sherpa.language,
                                                )
                                                .desired_width(140.0),
                                            );
                                        }
                                    }
                                });
                                if draft.stt.engine == SttEngineKind::Sherpa {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Threads")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::DragValue::new(
                                                &mut draft.stt.sherpa.num_threads,
                                            )
                                            .range(1..=16),
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Decoding")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut draft.stt.sherpa.decoding_method,
                                            )
                                            .desired_width(180.0),
                                        );
                                    });
                                    sherpa_hotwords_mode_row(
                                        ui,
                                        &mut draft.stt.sherpa.hotwords_mode,
                                        "adv_sherpa_hotwords_mode",
                                    );
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Hotwords score")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::DragValue::new(
                                                &mut draft.stt.sherpa.hotwords_score,
                                            )
                                            .speed(0.05)
                                            .range(0.0..=20.0),
                                        );
                                    });
                                }
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "VAD (SILERO)");
                                let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
                                silero_onnx_row(ui, &mut vad_path, &models.vad_onnx, "adv_vad");
                                draft.vad.model_path = if vad_path.trim().is_empty() {
                                    None
                                } else {
                                    Some(vad_path)
                                };
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.threshold, 0.0_f32..=1.0_f32)
                                        .text("threshold"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.pre_buffer_ms, 0..=2000)
                                        .text("pre-buffer ms"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.min_speech_ms, 0..=2000)
                                        .text("min speech ms"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.min_silence_ms, 0..=3000)
                                        .text("min silence ms"),
                                );
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "AUDIO (RISKY)");
                                ui.add(
                                    egui::Slider::new(&mut draft.audio.sample_rate, 8000..=48000)
                                        .text("sample_rate"),
                                );
                                ui.add(egui::Slider::new(&mut draft.audio.channels, 1..=2).text("channels"));
                                ui.add(egui::Slider::new(&mut draft.audio.frame_ms, 10..=100).text("frame_ms"));
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "KEYBOARD");
                                egui::ComboBox::from_id_salt("kbd_mode_adv")
                                    .selected_text(match draft.keyboard.mode {
                                        KeyInputMode::VK => "VK",
                                        KeyInputMode::ScanCode => "ScanCode",
                                        KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                                    })
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::VK,
                                                "VK",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::VK;
                                        }
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::ScanCode,
                                                "ScanCode",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::ScanCode;
                                        }
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::ScanCodeWithExtended,
                                                "ScanCode+Extended",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::ScanCodeWithExtended;
                                        }
                                    });
                                ui.add(
                                    egui::Slider::new(&mut draft.keyboard.default_delay_ms, 0..=500)
                                        .text("delay ms"),
                                );
                            });
                        });

                        state.write().unwrap().settings_draft = draft.clone();

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if retro_theme::physical_button(
                                ui,
                                "APPLY",
                                Some(retro_theme::GREEN_OK),
                            )
                            .clicked()
                            {
                                controller.on_apply_risky_clicked();
                            }
                            if retro_theme::physical_button(
                                ui,
                                "CANCEL",
                                Some(retro_theme::RED_ALERT),
                            )
                            .clicked()
                            {
                                controller.on_discard_risky_clicked();
                                controller.close_advanced_settings();
                            }
                        });

                        if let Ok(true) = controller.settings().draft_risky_differs_from_active() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Unsaved risky changes")
                                    .color(retro_theme::YELLOW_BRIGHT),
                            );
                        }
                    });
            });
    });
    if modal_response.should_close() {
        controller.close_advanced_settings();
    }
}

fn first_run_wizard_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
    models: &crate::model_picker::ModelSuggestions,
) {
    if !state.read().unwrap().first_run_wizard_open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_first_run")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame().show(ui, |ui| {
            Frame::new()
                .fill(retro_theme::SURFACE)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    modal_header(ui, "WELCOME TO MECH-COMM", "CLOSE", || {
                        controller.dismiss_first_run(now_secs);
                    });
                    ui.label(
                        RichText::new("Quick setup: microphone, STT folder, and Silero VAD ONNX.")
                            .color(retro_theme::TEXT_DIM),
                    );
                });

            retro_theme::top_bar_accent_strip(ui);

            Frame::new()
                .fill(retro_theme::PANEL_BG)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    let (devices, selected_device) = {
                        let s = state.read().unwrap();
                        (s.devices.clone(), s.selected_device)
                    };

                    let mut draft = state.read().unwrap().settings_draft.clone();

                    section_box(ui, |ui| {
                        modal_section_heading(ui, "MICROPHONE");
                        let mut local_sel = selected_device.unwrap_or(0);
                        let combo = egui::ComboBox::from_id_salt("first_run_mic")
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
                            controller.on_device_changed(local_sel, now_secs);
                        }
                    });

                    ui.add_space(8.0);
                    section_box(ui, |ui| {
                        modal_section_heading(ui, "MODEL PATHS");
                        stt_engine_row(ui, &mut draft.stt.engine, "first_stt_engine");
                        match draft.stt.engine {
                            SttEngineKind::Vosk => {
                                vosk_folder_row(
                                    ui,
                                    &mut draft.stt.model_path,
                                    &models.vosk_folders,
                                    "first_stt",
                                );
                            }
                            SttEngineKind::Sherpa => {
                                sherpa_mode_row(
                                    ui,
                                    &mut draft.stt.sherpa.mode,
                                    "first_sherpa_mode",
                                );
                                sherpa_folder_row(
                                    ui,
                                    &mut draft.stt.sherpa.model_dir,
                                    &models.sherpa_folders,
                                    "first_sherpa",
                                );
                            }
                        }
                        let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
                        silero_onnx_row(ui, &mut vad_path, &models.vad_onnx, "first_vad");
                        draft.vad.model_path = if vad_path.trim().is_empty() {
                            None
                        } else {
                            Some(vad_path)
                        };
                    });

                    state.write().unwrap().settings_draft = draft.clone();
                    controller.refresh_stt_model_status();
                    let status = state.read().unwrap().stt_model_status;
                    ui.add_space(8.0);
                    section_box(ui, |ui| {
                        modal_section_heading(ui, "STATUS");
                        settings_value_row(ui, "Model status", format!("{status:?}"));
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if retro_theme::physical_button(ui, "FINISH", Some(retro_theme::GREEN_OK))
                            .clicked()
                        {
                            let d = state.read().unwrap().settings_draft.clone();
                            let _ = controller.settings().set_draft(d);
                            controller.on_apply_risky_clicked();
                            controller.finish_first_run(now_secs);
                        }
                        if retro_theme::physical_button(ui, "SKIP", None).clicked() {
                            controller.dismiss_first_run(now_secs);
                        }
                    });
                });
        });
    });
    // Block main window; do not dismiss on backdrop click (avoid accidental skip).
    if modal_response.is_top_modal
        && !modal_response.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        controller.dismiss_first_run(now_secs);
    }
}

fn side_panel_metrics(ui: &mut Ui, state: &SharedViewState) {
    ui.add_space(8.0);
    ui.label(retro_theme::panel_heading("METRICS"));
    ui.add_space(4.0);

    let s = state.read().unwrap();
    let avg_latency = s.metrics.avg_latency_ms();
    retro_theme::metric_gauge(
        ui,
        "Avg latency",
        (avg_latency as f32 / 1000.0).clamp(0.0, 1.0),
        &format!("{avg_latency:.0} ms"),
        retro_theme::AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Commands",
        (s.metrics.command_count as f32 / 25.0).clamp(0.0, 1.0),
        &s.metrics.command_count.to_string(),
        retro_theme::AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Errors",
        (s.metrics.error_count as f32 / 10.0).clamp(0.0, 1.0),
        &s.metrics.error_count.to_string(),
        retro_theme::RED_ALERT,
    );
    retro_theme::metric_gauge(
        ui,
        "Dropped",
        (s.metrics.dropped_chunks as f32 / 10.0).clamp(0.0, 1.0),
        &s.metrics.dropped_chunks.to_string(),
        retro_theme::AMBER_DIM,
    );
}

fn central_panel_events(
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
                    // Fill the console rect; do not let the viewport shrink vertically with content.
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
                        // Tiny slack so descenders are not clipped (keep small to avoid a tall empty tail).
                        ui.add_space(3.0);
                    });
            });

        // CRT scanline overlay (keep bottom strip free so the last log line is not darkened).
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

fn settings_value_row(ui: &mut Ui, label: &str, value: impl AsRef<str>) {
    settings_value_row_colored(ui, label, value, retro_theme::TEXT_PRIMARY);
}

fn settings_value_row_colored(
    ui: &mut Ui,
    label: &str,
    value: impl AsRef<str>,
    value_color: Color32,
) {
    const LABEL_WIDTH: f32 = 92.0;
    let value = value.as_ref();
    ui.horizontal(|ui| {
        ui.add_sized(
            egui::vec2(LABEL_WIDTH, 18.0),
            egui::Label::new(RichText::new(label).color(retro_theme::TEXT_DIM)),
        );
        let value_width = (ui.available_width() - 6.0).max(32.0);
        let response = ui.add_sized(
            egui::vec2(value_width, 18.0),
            egui::Label::new(
                RichText::new(value)
                    .color(value_color)
                    .family(FontFamily::Monospace),
            )
            .truncate(),
        );
        response.on_hover_text(value);
    });
}

fn stage_indicator_light(status: &StageStatus) -> IndicatorLight {
    match status {
        StageStatus::Ok => IndicatorLight::Green,
        StageStatus::Idle => IndicatorLight::Yellow,
        StageStatus::Error(_) => IndicatorLight::Red,
    }
}

fn bottom_status_bar(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    uptime_secs: f64,
) {
    let state_guard = state.read().unwrap();
    let status = state_guard.status.clone();
    let avg_latency = state_guard.metrics.avg_latency_ms();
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

fn modal_header(ui: &mut Ui, title: &str, action_label: &str, mut action: impl FnMut()) {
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

fn modal_section_heading(ui: &mut Ui, title: &str) {
    ui.label(retro_theme::panel_heading(title));
    retro_theme::top_bar_accent_strip(ui);
    ui.add_space(2.0);
}

fn section_box(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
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

fn side_panel_inset_block(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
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

fn fixed_width_ui(ui: &mut Ui, width: f32, add_contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.set_max_width(width);
        ui.spacing_mut().combo_width = width;
        add_contents(ui);
    });
}

fn stt_engine_row(ui: &mut Ui, engine: &mut SttEngineKind, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Engine").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match engine {
                SttEngineKind::Vosk => "vosk",
                SttEngineKind::Sherpa => "sherpa",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(engine, SttEngineKind::Vosk, "vosk");
                ui.selectable_value(engine, SttEngineKind::Sherpa, "sherpa");
            });
    });
}

fn sherpa_mode_row(ui: &mut Ui, mode: &mut SherpaMode, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Mode").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match mode {
                SherpaMode::StreamingTransducer => "streaming_transducer",
                SherpaMode::OfflineTransducer => "offline_transducer",
                SherpaMode::OfflineSenseVoice => "offline_sense_voice",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    mode,
                    SherpaMode::StreamingTransducer,
                    "streaming_transducer",
                );
                ui.selectable_value(mode, SherpaMode::OfflineTransducer, "offline_transducer");
                ui.selectable_value(mode, SherpaMode::OfflineSenseVoice, "offline_sense_voice");
            });
    });
}

fn sherpa_hotwords_mode_row(ui: &mut Ui, mode: &mut SherpaHotwordsMode, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Hotwords").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match mode {
                SherpaHotwordsMode::Phrases => "phrases",
                SherpaHotwordsMode::Words => "words",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(mode, SherpaHotwordsMode::Phrases, "phrases");
                ui.selectable_value(mode, SherpaHotwordsMode::Words, "words");
            });
    });
}

fn combo_selected_text_fit(ui: &Ui, text: &str, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().widgets.inactive.fg_stroke.color;
    let full = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id.clone(), color);
    if full.size().x <= max_width {
        return text.to_owned();
    }

    let chars: Vec<char> = text.chars().collect();
    for count in (0..chars.len()).rev() {
        let mut candidate: String = chars.iter().take(count).collect();
        candidate.push_str("...");
        let galley = ui
            .painter()
            .layout_no_wrap(candidate.clone(), font_id.clone(), color);
        if galley.size().x <= max_width {
            return candidate;
        }
    }
    "...".to_owned()
}

/// Renders a `CollapsingHeader` with a persisted default-open state.
/// Returns `true` if the section is open after rendering (for persisting state changes).
fn collapsing_section(
    ui: &mut Ui,
    label: &str,
    default_open: bool,
    id_salt: &str,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let resp = CollapsingHeader::new(label)
        .default_open(default_open)
        .id_salt(id_salt)
        .show(ui, |ui| {
            add_contents(ui);
        });
    resp.fully_open()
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
