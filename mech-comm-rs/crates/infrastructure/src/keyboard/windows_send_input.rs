use mech_comm_application::dto::KeyInputMode;
use mech_comm_application::ports::KeyboardController;
use mech_comm_domain::{AppError, AppResult};

#[derive(Debug)]
struct KeyInfo {
    vk: u16,
    scan: u16,
    extended: bool,
}

const LETTER_SCANS: [u16; 26] = [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19,
    0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C,
];

const DIGIT_SCANS: [u16; 10] = [0x0B, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A];

fn lookup_key(key: &str) -> AppResult<KeyInfo> {
    let lower = key.to_lowercase();
    let normalized = lower.as_str();

    if normalized.len() == 1 {
        let b = normalized.as_bytes()[0];
        if b.is_ascii_lowercase() {
            let idx = (b - b'a') as usize;
            return Ok(KeyInfo {
                vk: (b - 32) as u16,
                scan: LETTER_SCANS[idx],
                extended: false,
            });
        }
        if b.is_ascii_digit() {
            let idx = (b - b'0') as usize;
            return Ok(KeyInfo {
                vk: b as u16,
                scan: DIGIT_SCANS[idx],
                extended: false,
            });
        }
        return Err(AppError::InvalidArgument {
            message: format!("unknown key: {key}"),
        });
    }

    let (vk, scan, extended) = match normalized {
        "space" => (0x20, 0x39, false),
        "enter" => (0x0D, 0x1C, false),
        "tab" => (0x09, 0x0F, false),
        "esc" | "escape" => (0x1B, 0x01, false),
        "backspace" => (0x08, 0x0E, false),
        "delete" => (0x2E, 0x53, true),
        "insert" => (0x2D, 0x52, true),
        "home" => (0x24, 0x47, true),
        "end" => (0x23, 0x4F, true),
        "page_up" | "pageup" => (0x21, 0x49, true),
        "page_down" | "pagedown" => (0x22, 0x51, true),
        "up" => (0x26, 0x48, true),
        "down" => (0x28, 0x50, true),
        "left" => (0x25, 0x4B, true),
        "right" => (0x27, 0x4D, true),
        "shift" => (0x10, 0x2A, false),
        "shift_l" | "lshift" => (0xA0, 0x2A, false),
        "shift_r" | "rshift" => (0xA1, 0x36, false),
        "ctrl" | "control" => (0x11, 0x1D, false),
        "ctrl_l" | "lctrl" => (0xA2, 0x1D, false),
        "ctrl_r" | "rctrl" => (0xA3, 0x1D, true),
        "alt" => (0x12, 0x38, false),
        "alt_l" | "lalt" => (0xA4, 0x38, false),
        "alt_r" | "ralt" => (0xA5, 0x38, true),
        "caps_lock" | "capslock" => (0x14, 0x3A, false),
        "num_lock" | "numlock" => (0x90, 0x45, false),
        "scroll_lock" | "scrolllock" => (0x91, 0x46, false),
        "print_screen" | "printscreen" => (0x2C, 0x37, true),
        "pause" => (0x13, 0x45, true),
        "f1" => (0x70, 0x3B, false),
        "f2" => (0x71, 0x3C, false),
        "f3" => (0x72, 0x3D, false),
        "f4" => (0x73, 0x3E, false),
        "f5" => (0x74, 0x3F, false),
        "f6" => (0x75, 0x40, false),
        "f7" => (0x76, 0x41, false),
        "f8" => (0x77, 0x42, false),
        "f9" => (0x78, 0x43, false),
        "f10" => (0x79, 0x44, false),
        "f11" => (0x7A, 0x57, false),
        "f12" => (0x7B, 0x58, false),
        "f13" => (0x7C, 0x64, false),
        "f14" => (0x7D, 0x65, false),
        "f15" => (0x7E, 0x66, false),
        "f16" => (0x7F, 0x67, false),
        "f17" => (0x80, 0x68, false),
        "f18" => (0x81, 0x69, false),
        "f19" => (0x82, 0x6A, false),
        "f20" => (0x83, 0x6B, false),
        "f21" => (0x84, 0x6C, false),
        "f22" => (0x85, 0x6D, false),
        "f23" => (0x86, 0x6E, false),
        "f24" => (0x87, 0x6F, false),
        _ => {
            return Err(AppError::InvalidArgument {
                message: format!("unknown key: {key}"),
            })
        }
    };

    Ok(KeyInfo { vk, scan, extended })
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::{lookup_key, KeyInfo, KeyInputMode, KeyboardController};
    use mech_comm_domain::{AppError, AppResult};
    use std::thread;
    use std::time::Duration;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VIRTUAL_KEY,
    };

    pub struct WindowsSendInputKeyboard {
        mode: KeyInputMode,
        default_delay_ms: u64,
    }

    impl WindowsSendInputKeyboard {
        pub fn new(mode: KeyInputMode, default_delay_ms: u64) -> Self {
            Self {
                mode,
                default_delay_ms,
            }
        }

        fn build_input(&self, info: &KeyInfo, up: bool) -> INPUT {
            let up_flag = if up {
                KEYEVENTF_KEYUP
            } else {
                KEYBD_EVENT_FLAGS(0)
            };

            match self.mode {
                KeyInputMode::VK => INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(info.vk),
                            wScan: 0,
                            dwFlags: up_flag,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                KeyInputMode::ScanCode => {
                    let mut flags = up_flag | KEYEVENTF_SCANCODE;
                    if info.extended {
                        flags |= KEYEVENTF_EXTENDEDKEY;
                    }
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(0),
                                wScan: info.scan,
                                dwFlags: flags,
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    }
                }
            }
        }
    }

    unsafe fn send_inputs(inputs: &[INPUT]) -> AppResult<()> {
        if inputs.is_empty() {
            return Ok(());
        }
        let sent = SendInput(inputs, std::mem::size_of::<INPUT>() as _);
        if sent as usize != inputs.len() {
            return Err(AppError::Keyboard {
                msg: format!(
                    "SendInput failed: expected {} events, sent {}",
                    inputs.len(),
                    sent
                ),
            });
        }
        Ok(())
    }

    impl KeyboardController for WindowsSendInputKeyboard {
        fn tap(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "tap", key, vk = info.vk, scan = info.scan);
            let down = self.build_input(&info, false);
            let up = self.build_input(&info, true);
            unsafe { send_inputs(&[down])? };
            thread::sleep(Duration::from_millis(self.default_delay_ms));
            unsafe { send_inputs(&[up])? };
            Ok(())
        }

        fn press(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "press", key, vk = info.vk, scan = info.scan);
            let input = self.build_input(&info, false);
            unsafe { send_inputs(&[input]) }
        }

        fn release(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "release", key, vk = info.vk, scan = info.scan);
            let input = self.build_input(&info, true);
            unsafe { send_inputs(&[input]) }
        }

        fn combo(&self, keys: &[String]) -> AppResult<()> {
            let infos: Vec<KeyInfo> = keys
                .iter()
                .map(|k| lookup_key(k))
                .collect::<Result<_, _>>()?;
            tracing::debug!(action = "combo", keys = ?keys);
            for info in &infos {
                let input = self.build_input(info, false);
                unsafe { send_inputs(&[input])? };
            }
            thread::sleep(Duration::from_millis(self.default_delay_ms));
            for info in infos.iter().rev() {
                let input = self.build_input(info, true);
                unsafe { send_inputs(&[input])? };
            }
            Ok(())
        }

        fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(
                action = "hold",
                key,
                duration_ms,
                vk = info.vk,
                scan = info.scan
            );
            let down = self.build_input(&info, false);
            let up = self.build_input(&info, true);
            unsafe { send_inputs(&[down])? };
            thread::sleep(Duration::from_millis(duration_ms));
            unsafe { send_inputs(&[up])? };
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn assert_send_sync<T: Send + Sync>() {}

        #[test]
        fn keyboard_is_send_sync() {
            assert_send_sync::<WindowsSendInputKeyboard>();
        }

        #[test]
        #[ignore]
        fn tap_space_sends_one_input_event() {
            let kb = WindowsSendInputKeyboard::new(KeyInputMode::ScanCode, 50);
            kb.tap("space").unwrap();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_impl {
    use crate::keyboard::NoopKeyboardController;

    pub type WindowsSendInputKeyboard = NoopKeyboardController;
}

pub use win_impl::WindowsSendInputKeyboard;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_single_letter_a() {
        let info = lookup_key("a").unwrap();
        assert_eq!(info.vk, 0x41);
        assert_eq!(info.scan, 0x1E);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_single_letter_z() {
        let info = lookup_key("z").unwrap();
        assert_eq!(info.vk, 0x5A);
        assert_eq!(info.scan, 0x2C);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_uppercase_letter() {
        let info = lookup_key("A").unwrap();
        assert_eq!(info.vk, 0x41);
        assert_eq!(info.scan, 0x1E);
    }

    #[test]
    fn lookup_digit_0() {
        let info = lookup_key("0").unwrap();
        assert_eq!(info.vk, 0x30);
        assert_eq!(info.scan, 0x0B);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_digit_9() {
        let info = lookup_key("9").unwrap();
        assert_eq!(info.vk, 0x39);
        assert_eq!(info.scan, 0x0A);
    }

    #[test]
    fn lookup_space() {
        let info = lookup_key("space").unwrap();
        assert_eq!(info.vk, 0x20);
        assert_eq!(info.scan, 0x39);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_enter() {
        let info = lookup_key("enter").unwrap();
        assert_eq!(info.vk, 0x0D);
        assert_eq!(info.scan, 0x1C);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_esc_aliases() {
        let info1 = lookup_key("esc").unwrap();
        let info2 = lookup_key("escape").unwrap();
        assert_eq!(info1.vk, info2.vk);
        assert_eq!(info1.scan, info2.scan);
    }

    #[test]
    fn lookup_extended_arrow_up() {
        let info = lookup_key("up").unwrap();
        assert_eq!(info.vk, 0x26);
        assert_eq!(info.scan, 0x48);
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_arrow_down() {
        let info = lookup_key("down").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_arrow_left() {
        let info = lookup_key("left").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_arrow_right() {
        let info = lookup_key("right").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_delete() {
        let info = lookup_key("delete").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_insert() {
        let info = lookup_key("insert").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_home() {
        let info = lookup_key("home").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_end() {
        let info = lookup_key("end").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_page_up() {
        let info = lookup_key("page_up").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_extended_page_down() {
        let info = lookup_key("page_down").unwrap();
        assert!(info.extended);
    }

    #[test]
    fn lookup_pageup_alias() {
        let info1 = lookup_key("page_up").unwrap();
        let info2 = lookup_key("pageup").unwrap();
        assert_eq!(info1.vk, info2.vk);
    }

    #[test]
    fn lookup_pagedown_alias() {
        let info1 = lookup_key("page_down").unwrap();
        let info2 = lookup_key("pagedown").unwrap();
        assert_eq!(info1.vk, info2.vk);
    }

    #[test]
    fn lookup_f1_through_f12() {
        let expected_vk: [u16; 12] = [
            0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B,
        ];
        let expected_scan: [u16; 12] = [
            0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x57, 0x58,
        ];
        for i in 0..12 {
            let name = format!("f{}", i + 1);
            let info = lookup_key(&name).unwrap();
            assert_eq!(info.vk, expected_vk[i], "VK mismatch for {name}");
            assert_eq!(info.scan, expected_scan[i], "Scan mismatch for {name}");
            assert!(!info.extended);
        }
    }

    #[test]
    fn lookup_f13_through_f24() {
        for i in 13..=24 {
            let name = format!("f{i}");
            let info = lookup_key(&name).unwrap();
            assert_eq!(info.vk, 0x70 + (i - 1) as u16);
            assert!(!info.extended);
        }
    }

    #[test]
    fn lookup_shift() {
        let info = lookup_key("shift").unwrap();
        assert_eq!(info.vk, 0x10);
        assert_eq!(info.scan, 0x2A);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_ctrl() {
        let info = lookup_key("ctrl").unwrap();
        assert_eq!(info.vk, 0x11);
        assert_eq!(info.scan, 0x1D);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_alt() {
        let info = lookup_key("alt").unwrap();
        assert_eq!(info.vk, 0x12);
        assert_eq!(info.scan, 0x38);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_left_shift() {
        let info = lookup_key("shift_l").unwrap();
        assert_eq!(info.vk, 0xA0);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_right_shift() {
        let info = lookup_key("shift_r").unwrap();
        assert_eq!(info.vk, 0xA1);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_left_ctrl() {
        let info = lookup_key("ctrl_l").unwrap();
        assert_eq!(info.vk, 0xA2);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_right_ctrl_extended() {
        let info = lookup_key("ctrl_r").unwrap();
        assert_eq!(info.vk, 0xA3);
        assert!(info.extended);
    }

    #[test]
    fn lookup_left_alt() {
        let info = lookup_key("alt_l").unwrap();
        assert_eq!(info.vk, 0xA4);
        assert!(!info.extended);
    }

    #[test]
    fn lookup_right_alt_extended() {
        let info = lookup_key("alt_r").unwrap();
        assert_eq!(info.vk, 0xA5);
        assert!(info.extended);
    }

    #[test]
    fn lookup_ctrl_alias() {
        let info = lookup_key("control").unwrap();
        assert_eq!(info.vk, 0x11);
    }

    #[test]
    fn lookup_lshift_alias() {
        let info = lookup_key("lshift").unwrap();
        assert_eq!(info.vk, 0xA0);
    }

    #[test]
    fn lookup_caps_lock() {
        let info = lookup_key("caps_lock").unwrap();
        assert_eq!(info.vk, 0x14);
        assert_eq!(info.scan, 0x3A);
    }

    #[test]
    fn lookup_unknown_key_returns_error() {
        let err = lookup_key("foo").unwrap_err();
        assert!(
            matches!(err, AppError::InvalidArgument { .. }),
            "expected InvalidArgument, got {err:?}"
        );
    }

    #[test]
    fn lookup_unknown_single_char_returns_error() {
        let err = lookup_key("!").unwrap_err();
        assert!(matches!(err, AppError::InvalidArgument { .. }));
    }

    #[test]
    fn lookup_all_lowercase_letters() {
        for ch in 'a'..='z' {
            let info = lookup_key(&ch.to_string()).unwrap();
            assert_eq!(info.vk, ch.to_ascii_uppercase() as u16);
            assert!(!info.extended);
        }
    }

    #[test]
    fn lookup_all_digits() {
        for ch in '0'..='9' {
            let info = lookup_key(&ch.to_string()).unwrap();
            assert_eq!(info.vk, ch as u16);
            assert!(!info.extended);
        }
    }
}
