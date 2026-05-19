use mech_comm_application::dto::{KeyInputMode, KeyboardConfig};
use mech_comm_application::ports::KeyboardController;
use mech_comm_domain::{AppError, AppResult};

#[derive(Debug, Clone)]
pub(crate) struct KeyInfo {
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
}

const LETTER_SCANS: [u16; 26] = [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19,
    0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C,
];

const DIGIT_SCANS: [u16; 10] = [0x0B, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A];

pub(crate) fn lookup_key(key: &str) -> AppResult<KeyInfo> {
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
        "numpad_enter" => (0x0D, 0x1C, true),
        "numpad0" => (0x60, 0x52, false),
        "numpad1" => (0x61, 0x4F, false),
        "numpad2" => (0x62, 0x50, false),
        "numpad3" => (0x63, 0x51, false),
        "numpad4" => (0x64, 0x4B, false),
        "numpad5" => (0x65, 0x4C, false),
        "numpad6" => (0x66, 0x4D, false),
        "numpad7" => (0x67, 0x47, false),
        "numpad8" => (0x68, 0x48, false),
        "numpad9" => (0x69, 0x49, false),
        "numpad_add" | "numpad_plus" => (0x6B, 0x4E, false),
        "numpad_subtract" | "numpad_minus" => (0x6D, 0x4A, false),
        "numpad_multiply" | "numpad_star" => (0x6A, 0x37, false),
        "numpad_divide" | "numpad_slash" => (0x6F, 0x35, true),
        "numpad_decimal" | "numpad_dot" => (0x6E, 0x53, false),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardProfile {
    pub mode: KeyInputMode,
    pub default_delay_ms: u64,
}

impl KeyboardProfile {
    pub fn resolve(name: Option<&str>) -> Self {
        match name {
            Some("csgo") | Some("cs2") => Self {
                mode: KeyInputMode::ScanCodeWithExtended,
                default_delay_ms: 20,
            },
            Some("wow") => Self {
                mode: KeyInputMode::ScanCodeWithExtended,
                default_delay_ms: 80,
            },
            _ => Self {
                mode: KeyInputMode::ScanCodeWithExtended,
                default_delay_ms: 50,
            },
        }
    }

    pub fn from_config(config: &KeyboardConfig) -> Self {
        Self {
            mode: config.mode,
            default_delay_ms: config.default_delay_ms,
        }
    }
}

impl Default for KeyboardProfile {
    fn default() -> Self {
        Self::resolve(None)
    }
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyEvent {
    vk: u16,
    scan: u16,
    extended: bool,
    is_up: bool,
}

#[cfg(test)]
fn build_combo_events(infos: &[KeyInfo]) -> Vec<KeyEvent> {
    let n = infos.len();
    let mut events = Vec::with_capacity(n * 2);
    for info in infos {
        events.push(KeyEvent {
            vk: info.vk,
            scan: info.scan,
            extended: info.extended,
            is_up: false,
        });
    }
    for info in infos.iter().rev() {
        events.push(KeyEvent {
            vk: info.vk,
            scan: info.scan,
            extended: info.extended,
            is_up: true,
        });
    }
    events
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::{lookup_key, KeyInfo, KeyInputMode, KeyboardController, KeyboardProfile};
    use mech_comm_domain::{AppError, AppResult};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VIRTUAL_KEY,
    };

    pub trait InputSender: Send + Sync {
        fn send_inputs(&self, inputs: &[INPUT]) -> AppResult<()>;
    }

    pub struct RealInputSender;

    impl InputSender for RealInputSender {
        fn send_inputs(&self, inputs: &[INPUT]) -> AppResult<()> {
            if inputs.is_empty() {
                return Ok(());
            }
            let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as _) };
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
    }

    pub struct WindowsSendInputKeyboard {
        mode: KeyInputMode,
        default_delay_ms: u64,
        sender: Arc<dyn InputSender>,
    }

    impl WindowsSendInputKeyboard {
        pub fn new(mode: KeyInputMode, default_delay_ms: u64) -> Self {
            Self {
                mode,
                default_delay_ms,
                sender: Arc::new(RealInputSender),
            }
        }

        pub fn from_profile(profile: &KeyboardProfile) -> Self {
            Self::new(profile.mode, profile.default_delay_ms)
        }

        pub fn with_sender(
            mode: KeyInputMode,
            default_delay_ms: u64,
            sender: Arc<dyn InputSender>,
        ) -> Self {
            Self {
                mode,
                default_delay_ms,
                sender,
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
                KeyInputMode::ScanCode => INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(0),
                            wScan: info.scan,
                            dwFlags: up_flag | KEYEVENTF_SCANCODE,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                KeyInputMode::ScanCodeWithExtended => {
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

    impl KeyboardController for WindowsSendInputKeyboard {
        fn tap(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "tap", key, vk = info.vk, scan = info.scan);
            let down = self.build_input(&info, false);
            let up = self.build_input(&info, true);
            self.sender.send_inputs(&[down])?;
            thread::sleep(Duration::from_millis(self.default_delay_ms));
            self.sender.send_inputs(&[up])?;
            Ok(())
        }

        fn press(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "press", key, vk = info.vk, scan = info.scan);
            let input = self.build_input(&info, false);
            self.sender.send_inputs(&[input])
        }

        fn release(&self, key: &str) -> AppResult<()> {
            let info = lookup_key(key)?;
            tracing::debug!(action = "release", key, vk = info.vk, scan = info.scan);
            let input = self.build_input(&info, true);
            self.sender.send_inputs(&[input])
        }

        /// Presses all keys simultaneously, then releases in reverse order.
        ///
        /// All `2 * N` events are sent in a **single** `SendInput` call (one syscall)
        /// to minimize timing drift between key events:
        ///
        /// `key1-down, key2-down, …, keyN-down, keyN-up, …, key2-up, key1-up`
        ///
        /// # Error handling (rollback)
        ///
        /// All key lookups are performed **before** any events are sent. If any key is
        /// unknown, the method returns `Err` and no keys are pressed — clean state.
        ///
        /// If the `SendInput` syscall reports a partial failure (fewer events sent than
        /// requested), some keys may remain held. The caller should consider resetting
        /// keyboard state or sending release events for the affected keys.
        fn combo(&self, keys: &[String]) -> AppResult<()> {
            let infos: Vec<KeyInfo> = keys
                .iter()
                .map(|k| lookup_key(k))
                .collect::<Result<_, _>>()?;
            tracing::debug!(action = "combo", keys = ?keys, count = infos.len());

            let mut inputs = Vec::with_capacity(infos.len() * 2);
            for info in &infos {
                inputs.push(self.build_input(info, false));
            }
            for info in infos.iter().rev() {
                inputs.push(self.build_input(info, true));
            }
            self.sender.send_inputs(&inputs)
        }

        /// Holds a key for the specified duration without blocking the calling thread.
        ///
        /// The key-down event is sent synchronously. A background thread is then
        /// spawned to sleep for `duration_ms` and send the key-up event.
        ///
        /// # Error handling
        ///
        /// If the key-down `SendInput` fails, the error is returned immediately and
        /// no background thread is spawned. If the key-up fails inside the background
        /// thread, the error is logged via `tracing::error` but **not** propagated to
        /// the caller (the method has already returned `Ok(())`).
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
            self.sender.send_inputs(&[down])?;

            let sender = self.sender.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(duration_ms));
                if let Err(e) = sender.send_inputs(&[up]) {
                    tracing::error!(error = %e, "hold: key-up SendInput failed");
                }
            });

            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use mech_comm_application::dto::KeyboardConfig;
        use std::sync::Mutex;

        fn assert_send_sync<T: Send + Sync>() {}

        #[test]
        fn keyboard_is_send_sync() {
            assert_send_sync::<WindowsSendInputKeyboard>();
        }

        #[test]
        #[ignore]
        fn tap_space_sends_one_input_event() {
            let kb = WindowsSendInputKeyboard::new(KeyInputMode::ScanCodeWithExtended, 50);
            kb.tap("space").unwrap();
        }

        struct RecordingInputSender {
            events: Mutex<Vec<u8>>,
        }

        impl RecordingInputSender {
            fn new() -> Self {
                Self {
                    events: Mutex::new(Vec::new()),
                }
            }

            fn event_count(&self) -> usize {
                self.events.lock().unwrap().len()
            }
        }

        impl InputSender for RecordingInputSender {
            fn send_inputs(&self, inputs: &[INPUT]) -> AppResult<()> {
                let mut events = self.events.lock().unwrap();
                for input in inputs {
                    let is_up =
                        unsafe { input.Anonymous.ki.dwFlags & KEYEVENTF_KEYUP == KEYEVENTF_KEYUP };
                    events.push(if is_up { 1 } else { 0 });
                }
                Ok(())
            }
        }

        fn make_recording_kb() -> (WindowsSendInputKeyboard, Arc<RecordingInputSender>) {
            let recorder = Arc::new(RecordingInputSender::new());
            let kb = WindowsSendInputKeyboard::with_sender(
                KeyInputMode::ScanCodeWithExtended,
                50,
                recorder.clone(),
            );
            (kb, recorder)
        }

        #[test]
        fn combo_sends_2n_events_in_one_batch() {
            let (kb, recorder) = make_recording_kb();
            kb.combo(&["a".into(), "b".into(), "c".into()]).unwrap();
            let events = recorder.events.lock().unwrap();
            assert_eq!(events.len(), 6, "combo of 3 keys should produce 6 events");
            assert_eq!(&events[..3], &[0, 0, 0], "first half should be key-downs");
            assert_eq!(&events[3..], &[1, 1, 1], "second half should be key-ups");
        }

        #[test]
        fn combo_unknown_key_returns_error_no_events_sent() {
            let (kb, recorder) = make_recording_kb();
            let result = kb.combo(&["a".into(), "unknown_key".into()]);
            assert!(result.is_err());
            assert_eq!(recorder.event_count(), 0);
        }

        #[test]
        fn from_profile_uses_profile_settings() {
            let profile = KeyboardProfile::resolve(Some("csgo"));
            let kb = WindowsSendInputKeyboard::from_profile(&profile);
            assert_eq!(kb.mode, KeyInputMode::ScanCodeWithExtended);
            assert_eq!(kb.default_delay_ms, 20);
        }

        #[test]
        fn from_config_uses_config_values() {
            let config = KeyboardConfig {
                mode: KeyInputMode::VK,
                default_delay_ms: 100,
                profile: Some("csgo".into()),
            };
            let profile = KeyboardProfile::from_config(&config);
            let kb = WindowsSendInputKeyboard::from_profile(&profile);
            assert_eq!(kb.mode, KeyInputMode::VK);
            assert_eq!(kb.default_delay_ms, 100);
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
    fn lookup_numpad_enter_extended() {
        let info = lookup_key("numpad_enter").unwrap();
        assert_eq!(info.vk, 0x0D);
        assert_eq!(info.scan, 0x1C);
        assert!(info.extended);
    }

    #[test]
    fn lookup_numpad_digits() {
        let expected_vk: [u16; 10] = [0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69];
        let expected_scan: [u16; 10] = [0x52, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49];
        for i in 0..10 {
            let name = format!("numpad{i}");
            let info = lookup_key(&name).unwrap();
            assert_eq!(info.vk, expected_vk[i], "VK mismatch for {name}");
            assert_eq!(info.scan, expected_scan[i], "Scan mismatch for {name}");
            assert!(!info.extended, "unexpected extended for {name}");
        }
    }

    #[test]
    fn lookup_numpad_operators() {
        let add = lookup_key("numpad_add").unwrap();
        assert_eq!(add.vk, 0x6B);
        assert_eq!(add.scan, 0x4E);
        assert!(!add.extended);

        let subtract = lookup_key("numpad_subtract").unwrap();
        assert_eq!(subtract.vk, 0x6D);
        assert_eq!(subtract.scan, 0x4A);
        assert!(!subtract.extended);

        let multiply = lookup_key("numpad_multiply").unwrap();
        assert_eq!(multiply.vk, 0x6A);
        assert_eq!(multiply.scan, 0x37);
        assert!(!multiply.extended);

        let divide = lookup_key("numpad_divide").unwrap();
        assert_eq!(divide.vk, 0x6F);
        assert_eq!(divide.scan, 0x35);
        assert!(divide.extended);

        let decimal = lookup_key("numpad_decimal").unwrap();
        assert_eq!(decimal.vk, 0x6E);
        assert_eq!(decimal.scan, 0x53);
        assert!(!decimal.extended);
    }

    #[test]
    fn lookup_numpad_aliases() {
        let add1 = lookup_key("numpad_add").unwrap();
        let add2 = lookup_key("numpad_plus").unwrap();
        assert_eq!(add1.vk, add2.vk);
        assert_eq!(add1.scan, add2.scan);

        let sub1 = lookup_key("numpad_subtract").unwrap();
        let sub2 = lookup_key("numpad_minus").unwrap();
        assert_eq!(sub1.vk, sub2.vk);
        assert_eq!(sub1.scan, sub2.scan);

        let mul1 = lookup_key("numpad_multiply").unwrap();
        let mul2 = lookup_key("numpad_star").unwrap();
        assert_eq!(mul1.vk, mul2.vk);
        assert_eq!(mul1.scan, mul2.scan);

        let div1 = lookup_key("numpad_divide").unwrap();
        let div2 = lookup_key("numpad_slash").unwrap();
        assert_eq!(div1.vk, div2.vk);
        assert_eq!(div1.scan, div2.scan);
        assert_eq!(div1.extended, div2.extended);

        let dot1 = lookup_key("numpad_decimal").unwrap();
        let dot2 = lookup_key("numpad_dot").unwrap();
        assert_eq!(dot1.vk, dot2.vk);
        assert_eq!(dot1.scan, dot2.scan);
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

    #[test]
    fn profile_default() {
        let p = KeyboardProfile::resolve(None);
        assert_eq!(p.mode, KeyInputMode::ScanCodeWithExtended);
        assert_eq!(p.default_delay_ms, 50);
    }

    #[test]
    fn profile_csgo() {
        let p = KeyboardProfile::resolve(Some("csgo"));
        assert_eq!(p.mode, KeyInputMode::ScanCodeWithExtended);
        assert_eq!(p.default_delay_ms, 20);
    }

    #[test]
    fn profile_cs2() {
        let p = KeyboardProfile::resolve(Some("cs2"));
        assert_eq!(p.default_delay_ms, 20);
    }

    #[test]
    fn profile_wow() {
        let p = KeyboardProfile::resolve(Some("wow"));
        assert_eq!(p.mode, KeyInputMode::ScanCodeWithExtended);
        assert_eq!(p.default_delay_ms, 80);
    }

    #[test]
    fn profile_unknown_falls_back_to_default() {
        let p = KeyboardProfile::resolve(Some("unknown"));
        assert_eq!(p.default_delay_ms, 50);
    }

    #[test]
    fn profile_from_config() {
        let config = KeyboardConfig {
            mode: KeyInputMode::VK,
            default_delay_ms: 123,
            profile: Some("csgo".into()),
        };
        let p = KeyboardProfile::from_config(&config);
        assert_eq!(p.mode, KeyInputMode::VK);
        assert_eq!(p.default_delay_ms, 123);
    }

    #[test]
    fn build_combo_events_balanced() {
        let keys = ["a", "b", "c"];
        let infos: Vec<KeyInfo> = keys.iter().map(|k| lookup_key(k).unwrap()).collect();
        let events = build_combo_events(&infos);
        assert_eq!(events.len(), 6);
        for e in &events[..3] {
            assert!(!e.is_up);
        }
        for e in &events[3..] {
            assert!(e.is_up);
        }
        assert_eq!(events[0].scan, infos[0].scan);
        assert_eq!(events[1].scan, infos[1].scan);
        assert_eq!(events[2].scan, infos[2].scan);
        assert_eq!(events[3].scan, infos[2].scan);
        assert_eq!(events[4].scan, infos[1].scan);
        assert_eq!(events[5].scan, infos[0].scan);
    }

    #[test]
    fn build_combo_events_single_key() {
        let infos = vec![lookup_key("space").unwrap()];
        let events = build_combo_events(&infos);
        assert_eq!(events.len(), 2);
        assert!(!events[0].is_up);
        assert!(events[1].is_up);
    }

    mod proptests {
        use super::*;

        fn valid_key_strategy() -> impl proptest::strategy::Strategy<Value = String> {
            proptest::sample::select(vec![
                "a".to_string(),
                "z".to_string(),
                "0".to_string(),
                "9".to_string(),
                "space".to_string(),
                "enter".to_string(),
                "ctrl".to_string(),
                "shift".to_string(),
                "alt".to_string(),
                "up".to_string(),
                "down".to_string(),
                "left".to_string(),
                "right".to_string(),
                "f1".to_string(),
                "f12".to_string(),
                "delete".to_string(),
                "home".to_string(),
                "end".to_string(),
                "page_up".to_string(),
                "page_down".to_string(),
                "numpad_enter".to_string(),
                "ctrl_r".to_string(),
                "alt_r".to_string(),
            ])
        }

        proptest::proptest! {
            #[test]
            fn combo_events_balanced_property(
                keys in proptest::collection::vec(valid_key_strategy(), 1..=10)
            ) {
                let infos: Vec<KeyInfo> = keys.iter()
                    .map(|k| lookup_key(k))
                    .collect::<Result<_, _>>()
                    .unwrap();
                let n = infos.len();
                let events = build_combo_events(&infos);

                proptest::prop_assert_eq!(events.len(), 2 * n);

                for i in 0..n {
                    proptest::prop_assert!(!events[i].is_up);
                    proptest::prop_assert_eq!(events[i].scan, infos[i].scan);
                }
                for i in 0..n {
                    let up_idx = n + i;
                    proptest::prop_assert!(events[up_idx].is_up);
                    proptest::prop_assert_eq!(
                        events[up_idx].scan,
                        infos[n - 1 - i].scan
                    );
                }
            }
        }
    }
}
