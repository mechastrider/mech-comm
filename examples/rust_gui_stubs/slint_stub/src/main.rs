use std::thread;
use std::time::Duration;
#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    VIRTUAL_KEY,
};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    let weak_app = app.as_weak();
    app.on_toggle_mic(move |enabled| {
        if let Some(app) = weak_app.upgrade() {
            app.set_mic_enabled(enabled);
            app.set_status_text(if enabled {
                "Статус: Микрофон включен".into()
            } else {
                "Статус: Микрофон выключен".into()
            });
            app.set_vad_text(if enabled {
                "VAD: Тишина".into()
            } else {
                "VAD: Отключен".into()
            });
        }
    });

    let weak_app = app.as_weak();
    app.on_toggle_voice_input(move |enabled| {
        if let Some(app) = weak_app.upgrade() {
            app.set_voice_input_enabled(enabled);
        }
    });

    let weak_app = app.as_weak();
    app.on_demo_keypress(move || {
        if let Some(app) = weak_app.upgrade() {
            append_log(&app, "Demo: через 3 сек будет отправлен ввод.");
            app.set_status_text("Статус: Demo запускается...".into());
        }
        let weak_app_inner = weak_app.clone();
        slint::Timer::single_shot(Duration::from_secs(3), move || {
            if let Some(app) = weak_app_inner.upgrade() {
                match demo_key_press_sequence() {
                    Ok(()) => {
                        append_log(&app, "Demo: удержание W 1с и нажатие Space отправлены.");
                        app.set_status_text("Статус: Demo выполнен".into());
                    }
                    Err(err) => {
                        append_log(&app, &format!("Ошибка demo: {err}"));
                        app.set_status_text("Статус: Ошибка demo".into());
                    }
                }
            }
        });
    });

    app.run()
}

fn append_log(app: &AppWindow, text: &str) {
    let mut lines = app.get_recognition_text().to_string();
    if !lines.is_empty() {
        lines.push('\n');
    }
    lines.push_str("- ");
    lines.push_str(text);
    app.set_recognition_text(lines.into());
}

#[cfg(target_os = "windows")]
fn send_scan(code: u16, key_up: bool) {
    let flags = if key_up {
        KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
    } else {
        KEYEVENTF_SCANCODE
    };
    let mut input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: code,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(target_os = "windows")]
fn demo_key_press_sequence() -> Result<(), String> {
    const SC_W: u16 = 0x11;
    const SC_SPACE: u16 = 0x39;

    send_scan(SC_W, false);
    thread::sleep(Duration::from_secs(1));
    send_scan(SC_W, true);

    send_scan(SC_SPACE, false);
    send_scan(SC_SPACE, true);
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn demo_key_press_sequence() -> Result<(), String> {
    Err("Demo поддерживается только на Windows".to_string())
}
