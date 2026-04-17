#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::thread;
use std::time::Duration;
use tauri::Manager;

#[cfg(target_os = "windows")]
mod keyboard_demo {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE, VK_SPACE,
    };

    const SCAN_CODE_W: u16 = 0x11;

    fn send_key(scan_code: u16, key_up: bool) {
        let flags = if key_up {
            KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
        } else {
            KEYEVENTF_SCANCODE
        };

        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: Default::default(),
                    wScan: scan_code,
                    dwFlags: KEYBD_EVENT_FLAGS(flags.0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        unsafe {
            let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn tap_space() {
        let key_down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_SPACE,
                    wScan: 0,
                    dwFlags: KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let key_up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_SPACE,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        unsafe {
            let _ = SendInput(&[key_down, key_up], std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn run_demo() {
        thread::sleep(Duration::from_secs(3));
        send_key(SCAN_CODE_W, false);
        thread::sleep(Duration::from_secs(1));
        send_key(SCAN_CODE_W, true);
        tap_space();
    }
}

#[cfg(not(target_os = "windows"))]
mod keyboard_demo {
    pub fn run_demo() {
        println!("Keyboard demo is implemented for Windows only.");
    }
}

#[tauri::command]
fn demo_key_press(app: tauri::AppHandle) -> Result<(), String> {
    let app_for_event = app.clone();
    thread::spawn(move || {
        keyboard_demo::run_demo();
        let _ = app_for_event.emit_all("demo-finished", ());
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![demo_key_press])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
