# Plan 001: Switching the audio device while listening keeps audio flowing to STT

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- crates/infrastructure/src/audio/cpal_capture.rs`
> If `cpal_capture.rs` changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: M
- **Risk**: MED
- **Depends on**: none
- **Category**: bug
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

When the user switches the microphone **while voice control is running**, audio
capture restarts on the new device but the new audio-consumer thread is spawned
with a **no-op callback** (`Box::new(|_chunk| {})`). The original callback that
forwards audio into VAD/STT is never re-attached, so from that moment **no audio
reaches recognition** — voice control silently dies until the app is restarted,
with no error surfaced to the user.

This is reachable from the UI: `crates/presentation_desktop/src/controller.rs:400`
(`change_device`) calls `audio.set_device(...)` regardless of whether capture is
already running, and the device combo is selectable during a session.

After this plan, switching the device mid-session continues delivering audio
chunks to the same callback that `start()` installed.

## Current state

Files:

- `crates/infrastructure/src/audio/cpal_capture.rs` — the cpal-backed
  `AudioCapture` implementation. Contains the bug and the consumer-thread logic.

The struct has **no field that retains the callback** (`cpal_capture.rs:166-170`):

```rust
pub struct CpalAudioCapture {
    state: Arc<SharedState>,
    selected_device_name: Option<String>,
    rx: parking_lot::Mutex<Option<Receiver<AudioChunk>>>,
}
```

`spawn_consumer_thread` takes the callback **by value** and moves it into the
thread (`cpal_capture.rs:320-345`):

```rust
fn spawn_consumer_thread(
    state: &Arc<SharedState>,
    rx: Receiver<AudioChunk>,
    mut on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
) -> AppResult<()> {
    let state = state.clone();
    std::thread::Builder::new()
        .name("audio-consumer".into())
        .spawn(move || {
            while state.listening.load(Ordering::Relaxed) {
                match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                    Ok(chunk) => on_audio(chunk),
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                }
            }
            tracing::debug!(/* ... */ "audio consumer thread exiting");
        })
        .map_err(|e| AppError::Audio {
            msg: format!("failed to spawn audio consumer thread: {e}"),
        })?;
    Ok(())
}
```

`start()` moves the fresh callback into the thread (`cpal_capture.rs:350-375`):

```rust
fn start(&mut self, on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
    if self.state.listening.load(Ordering::SeqCst) { /* already listening err */ }
    let (tx, rx) = bounded(CHANNEL_CAPACITY);
    let stream = /* open + play */;
    *self.state.stream.lock() = Some(stream);
    *self.rx.lock() = Some(rx.clone());
    Self::spawn_consumer_thread(&self.state, rx, on_audio)?;
    self.state.listening.store(true, Ordering::SeqCst);
    Ok(())
}
```

**The bug** — `set_device()` re-spawns the consumer with a no-op
(`cpal_capture.rs:387-416`, specifically **line 410**):

```rust
fn set_device(&mut self, device: Option<u32>) -> AppResult<()> {
    let was_listening = self.state.listening.load(Ordering::SeqCst);
    self.apply_device_selection(device)?;
    if was_listening {
        let (tx, rx) = bounded(CHANNEL_CAPACITY);
        let new_stream = match self.find_device_and_open_stream(tx) { /* ... */ };
        new_stream.play().map_err(/* ... */)?;
        let old_stream = self.state.stream.lock().replace(new_stream);
        drop(old_stream);                       // old tx dropped -> old rx disconnects -> old consumer exits
        *self.rx.lock() = Some(rx.clone());
        Self::spawn_consumer_thread(&self.state, rx, Box::new(|_chunk| {}))?;  // <-- BUG: discards audio
        tracing::info!("device switched while listening, stream restarted");
    }
    Ok(())
}
```

The existing test that should have caught this is inadequate — it only asserts
`metrics().captured > 0`, which counts at the *producer* (`tx.try_send`) side and
increases even with the no-op consumer (`cpal_capture.rs:689-711`, `#[ignore]`).

### Conventions to follow

- This crate uses `parking_lot::Mutex` (not `std::sync::Mutex`) — see the
  `rx` and `stream` fields. Match it.
- Errors use `AppError::Audio { msg }` / `AppResult` from `mech_comm_domain`.
- Logging uses `tracing`. Keep comments to non-trivial "why" only (per AGENTS.md).

## Commands you will need

| Purpose | Command | Expected on success |
|---------|---------|---------------------|
| Build (this crate) | `cargo build -p mech-comm-infrastructure` | exit 0 |
| Unit tests (this crate) | `cargo test -p mech-comm-infrastructure` | all pass |
| Format | `cargo fmt --all` then `cargo fmt --all --check` | exit 0 |
| Critical suite | `cargo test --test mw5_integration_v3` | all pass |

> **System-dependency note (important):** This crate links `cpal`, which on
> Linux requires the ALSA dev headers (`libasound2-dev`) plus the packages
> listed in `.github/workflows/ci.yml` and the `CLAUDE.md` "Cursor Cloud"
> section. If `cargo build -p mech-comm-infrastructure` fails with
> `Package alsa was not found` / `alsa-sys` build-script panic, the headers are
> missing. Do **not** install system packages yourself. Instead, treat CI as the
> verification authority: make the change, run `cargo fmt --all --check`, and
> note in your status update that compile/test verification must run in CI
> (which has the deps). If you also need the `ort`/`libstdc++` linker workaround,
> `export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"`.

## Scope

**In scope** (only files you should modify):

- `crates/infrastructure/src/audio/cpal_capture.rs`

**Out of scope** (do NOT touch):

- `crates/presentation_desktop/src/controller.rs` — its `change_device` is the
  caller and is correct; the fix belongs in the adapter.
- Any change to the `AudioCapture` trait in
  `crates/application/src/ports/audio_capture.rs` — the public method signatures
  (`start`, `set_device`) must stay identical.
- The cpal stream/data-callback code (`open_stream_on_device`) — unchanged.

## Git workflow

- Work on the current branch.
- Commit message style: conventional commits as in `git log` — e.g.
  `fix(audio): keep forwarding audio to STT after device switch`.
- Do NOT push or open a PR unless the operator instructed it.

## Steps

### Step 1: Store the callback in a shared slot

Add a field to `CpalAudioCapture` that holds the forwarding callback behind a
shared, lockable slot so it can outlive a single consumer thread and be re-used
when the device switches.

In the struct (`cpal_capture.rs:166-170`), add:

```rust
pub struct CpalAudioCapture {
    state: Arc<SharedState>,
    selected_device_name: Option<String>,
    rx: parking_lot::Mutex<Option<Receiver<AudioChunk>>>,
    on_audio: Arc<parking_lot::Mutex<Option<Box<dyn FnMut(AudioChunk) + Send + 'static>>>>,
}
```

In `new()` (`cpal_capture.rs:179-191`) initialize it:

```rust
    on_audio: Arc::new(parking_lot::Mutex::new(None)),
```

**Verify**: `cargo build -p mech-comm-infrastructure` → exit 0 (or, if ALSA is
missing locally, no new errors beyond the unrelated `alsa-sys` build-script
failure — see system-dependency note).

### Step 2: Make the consumer thread call the shared callback

Change `spawn_consumer_thread` (`cpal_capture.rs:320`) so it takes the shared
slot instead of an owned callback, and invokes it per chunk while it is present:

```rust
fn spawn_consumer_thread(
    state: &Arc<SharedState>,
    rx: Receiver<AudioChunk>,
    on_audio: Arc<parking_lot::Mutex<Option<Box<dyn FnMut(AudioChunk) + Send + 'static>>>>,
) -> AppResult<()> {
    let state = state.clone();
    std::thread::Builder::new()
        .name("audio-consumer".into())
        .spawn(move || {
            while state.listening.load(Ordering::Relaxed) {
                match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                    Ok(chunk) => {
                        if let Some(cb) = on_audio.lock().as_mut() {
                            cb(chunk);
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                }
            }
            // (keep the existing exit debug log)
        })
        .map_err(|e| AppError::Audio {
            msg: format!("failed to spawn audio consumer thread: {e}"),
        })?;
    Ok(())
}
```

Keep the existing `tracing::debug!` "audio consumer thread exiting" log.

### Step 3: Wire `start()` to store the callback and pass the shared slot

In `start()` (`cpal_capture.rs:350-375`), before spawning, store the callback,
then pass a clone of the shared slot:

```rust
    *self.rx.lock() = Some(rx.clone());

    *self.on_audio.lock() = Some(on_audio);
    Self::spawn_consumer_thread(&self.state, rx, self.on_audio.clone())?;

    self.state.listening.store(true, Ordering::SeqCst);
```

### Step 4: Fix `set_device()` to reuse the stored callback

In `set_device()` replace the no-op spawn at `cpal_capture.rs:410`:

```rust
        // before:
        Self::spawn_consumer_thread(&self.state, rx, Box::new(|_chunk| {}))?;
        // after:
        Self::spawn_consumer_thread(&self.state, rx, self.on_audio.clone())?;
```

The old consumer thread terminates on its own: `drop(old_stream)` drops the old
`tx`, the old `rx` becomes `Disconnected`, and its loop breaks. The new thread
shares the same callback slot, so forwarding resumes on the new device.

**Verify**: `cargo build -p mech-comm-infrastructure` → exit 0 (or ALSA note).

### Step 5: Add a regression unit test at the consumer-thread level

This test does **not** need a real audio device — it exercises
`spawn_consumer_thread` + the shared callback slot directly, reproducing the
device-switch re-subscribe path.

Add to the `#[cfg(test)] mod tests` block in `cpal_capture.rs` (the non-ignored
tests, around `cpal_capture.rs:600-742`):

```rust
#[test]
fn consumer_reuses_shared_callback_across_respawn() {
    use crossbeam_channel::bounded;
    use std::sync::atomic::AtomicUsize;

    let state = Arc::new(SharedState {
        stream: parking_lot::Mutex::new(None),
        listening: AtomicBool::new(true),
        captured: AtomicU64::new(0),
        dropped: AtomicU64::new(0),
        last_rms: parking_lot::Mutex::new(0.0),
    });

    let received = Arc::new(AtomicUsize::new(0));
    let received_cb = received.clone();
    let on_audio: Arc<parking_lot::Mutex<Option<Box<dyn FnMut(AudioChunk) + Send + 'static>>>> =
        Arc::new(parking_lot::Mutex::new(Some(Box::new(move |_chunk: AudioChunk| {
            received_cb.fetch_add(1, Ordering::SeqCst);
        }))));

    let make_chunk = || AudioChunk {
        samples: vec![0i16; 512],
        sample_rate: TARGET_SAMPLE_RATE,
        channels: 1,
        timestamp_ms: 0,
    };

    // First "stream"
    let (tx1, rx1) = bounded::<AudioChunk>(8);
    CpalAudioCapture::spawn_consumer_thread(&state, rx1, on_audio.clone()).unwrap();
    tx1.send(make_chunk()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(received.load(Ordering::SeqCst) >= 1, "callback should fire on first stream");

    // Simulate device switch: drop old tx (old consumer exits), spawn new consumer
    // with the SAME shared callback.
    drop(tx1);
    let (tx2, rx2) = bounded::<AudioChunk>(8);
    CpalAudioCapture::spawn_consumer_thread(&state, rx2, on_audio.clone()).unwrap();
    tx2.send(make_chunk()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(received.load(Ordering::SeqCst) >= 2, "callback must still fire after respawn");

    state.listening.store(false, Ordering::SeqCst);
}
```

If `spawn_consumer_thread` is not callable as `CpalAudioCapture::spawn_consumer_thread`
from the test module, call it via the path it is actually defined under (it is an
associated function on the `impl CpalAudioCapture` block; `Self::` inside the impl,
`CpalAudioCapture::` from the test module). Adjust the `SharedState { .. }`
initializer if fields were added/removed (compare against `cpal_capture.rs:158-164`).

### Step 6: Strengthen the existing `#[ignore]` device-switch test

Update `set_device_continues_capture` (`cpal_capture.rs:689-711`) so it asserts
the **callback** received chunks after the switch, not just `metrics().captured`.
Use a shared `AtomicUsize` counter inside the `start()` callback and assert it
increased after `set_device(...)`. Keep the `#[ignore]` attribute (it needs a
real device with >1 input).

**Verify**: `cargo test -p mech-comm-infrastructure` → all pass, including
`consumer_reuses_shared_callback_across_respawn` (or ALSA note → verify in CI).

## Test plan

- New non-ignored unit test `consumer_reuses_shared_callback_across_respawn`
  (Step 5): proves a re-spawned consumer still invokes the installed callback —
  the exact regression. Modeled on the existing thread-based tests in this file
  (e.g. `metrics_thread_safety`, `cpal_capture.rs:713`).
- Updated `#[ignore]` integration test `set_device_continues_capture` (Step 6):
  asserts callback delivery on real hardware.
- Verification: `cargo test -p mech-comm-infrastructure` → all pass;
  `cargo test --test mw5_integration_v3` → unchanged, all pass.

## Done criteria

ALL must hold:

- [ ] `crates/infrastructure/src/audio/cpal_capture.rs` no longer contains
      `Box::new(|_chunk| {})` in `set_device` (`grep -n "|_chunk| {}" crates/infrastructure/src/audio/cpal_capture.rs` returns only the `#[ignore]` smoke tests in the `tests` module, if any — not `set_device`).
- [ ] `cargo fmt --all --check` exits 0.
- [ ] `cargo test -p mech-comm-infrastructure` passes incl. the new test
      (or, if ALSA headers are unavailable locally, this is confirmed green in CI).
- [ ] `cargo test --test mw5_integration_v3` passes (or confirmed in CI).
- [ ] No files outside the in-scope list are modified (`git status`).
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back (do not improvise) if:

- The "Current state" excerpts don't match the live `cpal_capture.rs` (drift).
- Making the callback shareable forces a change to the `AudioCapture` trait or to
  `start()`'s public signature — it should not; if it seems to, stop.
- The new unit test deadlocks (a lock held across `cb(chunk)` could, if the
  callback itself tries to lock `on_audio` — it won't in this test, but if you
  see a hang, report it rather than restructuring locking).
- `mw5_integration_v3` fails after the change — this plan should not affect the
  command pipeline; a failure means something unexpected.

## Maintenance notes

- During a device switch there is a brief window where the old consumer thread
  (draining the old channel) and the new one both hold an `Arc` to the same
  callback `Mutex`; calls are serialized by the lock, so at most a few late
  chunks from the old device may interleave before its channel disconnects. This
  is acceptable (and vastly better than total silence). If strict ordering ever
  matters, add a generation counter to `SharedState` and have stale consumers
  self-exit.
- A reviewer should confirm the callback is stored **before** the consumer is
  spawned in `start()`, and that `set_device` passes `self.on_audio.clone()`.
- Follow-up deferred: there is no explicit join of the old consumer thread; it
  self-terminates via channel disconnect. Adding join/handles is out of scope.
