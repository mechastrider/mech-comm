use egui::{Align, CollapsingHeader, FontFamily, Layout, Margin, RichText, Sense, Ui};

use mech_comm_application::dto::{
    ConfigSaveState, KeyInputMode, SherpaHotwordsMode, SherpaMode, SttEngineKind,
};

use crate::app_view_state::{ApplyJobState, SharedViewState};
use crate::controller::UiController;
use crate::retro_theme;

use super::chrome::{fixed_width_ui, section_box, side_panel_inset_block};
use super::widgets::settings_rows::{
    combo_selected_text_fit, settings_value_row, settings_value_row_colored,
};

pub(crate) const SIDE_PANEL_EXPANDED: f32 = 320.0;
pub(crate) const SIDE_PANEL_COLLAPSED: f32 = 24.0;
pub(crate) const SIDE_PANEL_CONTENT_RIGHT_GUTTER: f32 = 8.0;

pub(crate) fn show_side_panel(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    now: f64,
    side_panel_width: f32,
    collapsed: bool,
) {
    let is_expanded = side_panel_width > SIDE_PANEL_COLLAPSED + 10.0;

    egui::SidePanel::right("side_panel")
        .exact_width(side_panel_width)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(retro_theme::SURFACE)
                .stroke(egui::Stroke::NONE)
                .inner_margin(Margin::ZERO),
        )
        .show(ctx, |ui| {
            let side_panel_rect = ui.max_rect();
            let default_item_spacing = ui.style().spacing.item_spacing;
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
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
                    egui::Align2::CENTER_CENTER,
                    chevron,
                    egui::FontId::new(12.0, FontFamily::Monospace),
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
                            egui::Align2::CENTER_CENTER,
                            ch.to_string(),
                            egui::FontId::new(9.0, FontFamily::Monospace),
                            retro_theme::TEXT_DIM.linear_multiply(0.5),
                        );
                    }
                }
                if strip_response.clicked() {
                    let new_state = mech_comm_application::dto::SidePanelState {
                        collapsed: !collapsed,
                        ..controller
                            .settings()
                            .active_snapshot()
                            .map(|c| c.ui.side_panel)
                            .unwrap_or_default()
                    };
                    controller.persist_side_panel_state(&new_state, now);
                }

                if is_expanded {
                    let (sep_rect, _) = ui.allocate_exact_size(
                        egui::vec2(1.0, ui.available_height()),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(sep_rect, 0.0, retro_theme::BORDER);
                }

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
                                    side_panel_settings(ui, controller, state, now);
                                    side_panel_metrics(ui, state);
                                });
                        },
                    );
                }
            });
            retro_theme::paint_right_outer_edge(&ui.painter_at(side_panel_rect), side_panel_rect);
        });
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

    let original = controller
        .settings()
        .active_snapshot()
        .map(|c| c.ui.side_panel)
        .unwrap_or_default();
    if panel_state.sections != original.sections {
        controller.persist_side_panel_state(&panel_state, now_secs);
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
