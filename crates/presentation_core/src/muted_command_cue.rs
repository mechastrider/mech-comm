//! Short audible cue when a command is recognized but blocked by a muted channel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
#[cfg(target_os = "windows")]
use std::time::Duration;

static CUE_PLAYING: AtomicBool = AtomicBool::new(false);

/// Plays a short retro "comms denied" tone sequence without blocking the caller.
pub fn play() {
    if CUE_PLAYING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let _ = thread::Builder::new()
        .name("muted-command-cue".into())
        .spawn(|| {
            #[cfg(target_os = "windows")]
            play_windows_cinematic_cue();
            CUE_PLAYING.store(false, Ordering::SeqCst);
        });
}

#[cfg(target_os = "windows")]
fn play_windows_cinematic_cue() {
    #[link(name = "kernel32")]
    extern "system" {
        fn Beep(dw_freq: u32, dw_duration: u32) -> i32;
    }

    struct Tone {
        freq_hz: u32,
        duration_ms: u32,
    }

    // Descending "negative ACK" — short high chirp into a low muted tail.
    const SEQUENCE: &[Tone] = &[
        Tone {
            freq_hz: 1_175,
            duration_ms: 42,
        },
        Tone {
            freq_hz: 784,
            duration_ms: 52,
        },
        Tone {
            freq_hz: 523,
            duration_ms: 88,
        },
    ];
    const GAP_MS: u64 = 28;

    for (index, tone) in SEQUENCE.iter().enumerate() {
        if index > 0 {
            thread::sleep(Duration::from_millis(GAP_MS));
        }
        // Safe: Beep uses only scalar frequency/duration values.
        unsafe {
            let _ = Beep(tone.freq_hz, tone.duration_ms);
        }
    }
}
