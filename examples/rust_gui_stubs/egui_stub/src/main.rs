use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

#[derive(Clone, Debug)]
struct UiState {
    microphone_on: bool,
    voice_input_on: bool,
    status_text: String,
    vad_text: String,
    latency_start_ms: Option<u64>,
    latency_end_ms: Option<u64>,
    audio_level: f32,
    recognition_log: Vec<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            microphone_on: false,
            voice_input_on: true,
            status_text: "Микрофон выключен".to_string(),
            vad_text: "Отключен".to_string(),
            latency_start_ms: None,
            latency_end_ms: None,
            audio_level: 0.0,
            recognition_log: vec!["[demo] Готово к запуску".to_string()],
        }
    }
}

struct MechCommEguiApp {
    state: Arc<Mutex<UiState>>,
    pending_demo_started_at: Option<Instant>,
}

impl MechCommEguiApp {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UiState::default())),
            pending_demo_started_at: None,
        }
    }

    fn run_demo_keypress(state: Arc<Mutex<UiState>>) {
        thread::spawn(move || {
            append_log(&state, "[demo] Нажата кнопка, ждем 3 сек...");
            thread::sleep(Duration::from_secs(3));

            append_log(&state, "[demo] Эмулируем движение: удержание W на 1 сек");
            if let Err(err) = keyboard::hold_key_1s_and_tap_space() {
                append_log(&state, &format!("[demo] Ошибка ввода: {err}"));
                return;
            }

            append_log(&state, "[demo] Готово: W удержан 1 сек, пробел нажат");
        });
    }
}

impl eframe::App for MechCommEguiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("Приложение", |ui| {
                    ui.label("Настройки (заглушка)");
                });
                ui.menu_button("Пресеты", |ui| {
                    ui.selectable_label(true, "Default preset (заглушка)");
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("MechComm - голосовое управление мехом (egui demo)");
            ui.add_space(8.0);

            let mut state = self.state.lock().expect("state poisoned");

            ui.horizontal(|ui| {
                let mic_label = if state.microphone_on {
                    "Микрофон: ВКЛ"
                } else {
                    "Микрофон: ВЫКЛ"
                };
                if ui.button(mic_label).clicked() {
                    state.microphone_on = !state.microphone_on;
                    if state.microphone_on {
                        state.status_text = "Слушаю".to_string();
                        state.vad_text = "Тишина".to_string();
                        state
                            .recognition_log
                            .push("[ui] Микрофон включен".to_string());
                    } else {
                        state.status_text = "Микрофон выключен".to_string();
                        state.vad_text = "Отключен".to_string();
                        state.audio_level = 0.0;
                        state
                            .recognition_log
                            .push("[ui] Микрофон выключен".to_string());
                    }
                }

                let voice_label = if state.voice_input_on {
                    "Голосовой ввод: ВКЛ"
                } else {
                    "Голосовой ввод: ВЫКЛ"
                };
                if ui.button(voice_label).clicked() {
                    state.voice_input_on = !state.voice_input_on;
                    state.recognition_log.push(format!(
                        "[ui] Голосовой ввод: {}",
                        if state.voice_input_on {
                            "вкл"
                        } else {
                            "выкл"
                        }
                    ));
                }
            });

            ui.add_space(10.0);
            ui.group(|ui| {
                ui.label(format!("Статус: {}", state.status_text));
                ui.label(format!("VAD: {}", state.vad_text));
                ui.label(format!(
                    "Метрики: от начала={}мс, от конца={}мс",
                    state.latency_start_ms.unwrap_or(0),
                    state.latency_end_ms.unwrap_or(0)
                ));
            });

            ui.add_space(10.0);
            if state.microphone_on {
                state.audio_level = ((Instant::now().elapsed().as_millis() % 100) as f32) / 100.0;
            }
            ui.add(egui::ProgressBar::new(state.audio_level).text("Уровень записи"));

            ui.add_space(10.0);
            if ui.button("Demo key press").clicked() && self.pending_demo_started_at.is_none() {
                self.pending_demo_started_at = Some(Instant::now());
                Self::run_demo_keypress(Arc::clone(&self.state));
            }

            if let Some(started_at) = self.pending_demo_started_at {
                if started_at.elapsed() > Duration::from_secs(5) {
                    self.pending_demo_started_at = None;
                } else {
                    ui.label("Демо-скрипт выполняется...");
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.label("Журнал распознанных команд:");
            egui::ScrollArea::vertical()
                .max_height(250.0)
                .show(ui, |ui| {
                    for line in state.recognition_log.iter().rev().take(100) {
                        ui.label(line);
                    }
                });
        });

        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn append_log(state: &Arc<Mutex<UiState>>, line: &str) {
    if let Ok(mut guard) = state.lock() {
        guard.recognition_log.push(line.to_string());
        if guard.recognition_log.len() > 100 {
            let extra = guard.recognition_log.len() - 100;
            guard.recognition_log.drain(0..extra);
        }
    }
}

mod keyboard {
    #[cfg(target_os = "windows")]
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE,
    };

    #[cfg(target_os = "windows")]
    use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_SPACE};

    pub fn hold_key_1s_and_tap_space() -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            let scan_w: u16 = 0x11;
            send_scan(scan_w, false)?;
            std::thread::sleep(std::time::Duration::from_secs(1));
            send_scan(scan_w, true)?;
            tap_vk(VK_SPACE.0 as u16)?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::thread::sleep(std::time::Duration::from_secs(1));
            Ok(())
        }
    }

    #[cfg(target_os = "windows")]
    fn send_scan(scan: u16, key_up: bool) -> Result<(), String> {
        let flags: KEYBD_EVENT_FLAGS = if key_up {
            KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
        } else {
            KEYEVENTF_SCANCODE
        };
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(format!("SendInput scan failed, sent={sent}"));
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn tap_vk(vk: u16) -> Result<(), String> {
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = unsafe { SendInput(&[down, up], std::mem::size_of::<INPUT>() as i32) };
        if sent != 2 {
            return Err(format!("SendInput tap failed, sent={sent}"));
        }
        Ok(())
    }
}

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "MechComm egui stub",
        native_options,
        Box::new(|_cc| Ok(Box::new(MechCommEguiApp::new()))),
    )
}
