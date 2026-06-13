# Plan 004: Add unit tests for dev-diagnostics session rotation and WAV writing

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- crates/bootstrap/src/dev_diagnostics.rs`
> If that file changed since this plan was written, compare the "Current state"
> excerpts against the live code before proceeding.

## Status

- **Priority**: P3
- **Effort**: M
- **Risk**: LOW
- **Depends on**: none
- **Category**: tests
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

`crates/bootstrap/src/dev_diagnostics.rs` (406 lines) has **zero tests**. Two of
its functions are non-trivial and consequential:

- `rotate_sessions()` **deletes directories** (`fs::remove_dir_all`) — an
  off-by-one or wrong sort could delete the wrong sessions or the newest one.
- `write_wav_pcm16()` hand-writes a WAV/RIFF header — a wrong size field or byte
  order yields silently corrupt diagnostic audio.

These run only when `dev.enabled = true`, so breakage is invisible in normal use
and would only surface when someone is debugging STT with diagnostics on. This
plan pins both with unit tests. **No production code changes.**

## Current state

File: `crates/bootstrap/src/dev_diagnostics.rs`. The two target functions are
private module functions (testable from an in-file `#[cfg(test)] mod tests`).

`rotate_sessions` (`dev_diagnostics.rs:315-348`):

```rust
fn rotate_sessions(root: &Path, max_sessions: usize) {
    if max_sessions == 0 { return; }
    if let Err(e) = fs::create_dir_all(root) { /* warn; return */ return; }
    let Ok(read_dir) = fs::read_dir(root) else { return; };
    let mut entries: Vec<(PathBuf, SystemTime)> = read_dir
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path();
            let meta = e.metadata().ok()?;
            if !meta.is_dir() { return None; }          // only directories count
            let modified = meta.modified().unwrap_or(UNIX_EPOCH);
            Some((path, modified))
        })
        .collect();
    entries.sort_by_key(|(_, t)| *t);                    // oldest first
    if entries.len() <= max_sessions { return; }
    let remove_count = entries.len().saturating_sub(max_sessions);
    for (path, _) in entries.into_iter().take(remove_count) {  // remove the oldest `remove_count`
        if let Err(e) = fs::remove_dir_all(&path) { /* warn */ }
    }
}
```

`write_wav_pcm16` (`dev_diagnostics.rs:373-399`):

```rust
fn write_wav_pcm16(path: &Path, sample_rate: u32, channels: u16, samples: &[i16]) -> AppResult<()> {
    let mut file = File::create(path).map_err(/* AppError::Other */)?;
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;
    file.write_all(b"RIFF")?; file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVE")?; file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;     // fmt chunk size
    file.write_all(&1u16.to_le_bytes())?;      // PCM
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;     // bits per sample
    file.write_all(b"data")?; file.write_all(&data_bytes.to_le_bytes())?;
    for s in samples { file.write_all(&s.to_le_bytes())?; }
    Ok(())
}
```

(The `?`/`map_err(io_err)` detail is elided above; the real code maps each
`write_all` error via `io_err`. You do not need to change it.)

There is also a pure helper `event_type(event: &PipelineEvent) -> &'static str`
(`dev_diagnostics.rs:350-364`) that is trivial to pin and guards against an
unhandled `PipelineEvent` variant being mislabeled.

### Conventions / available dev-dependencies

- `tempfile = "3"` is **not** currently a dev-dependency of the `bootstrap`
  crate. Check `crates/bootstrap/Cargo.toml`. If absent, add under
  `[dev-dependencies]`:
  ```toml
  [dev-dependencies]
  tempfile = "3"
  ```
  `tempfile` is already used elsewhere in the workspace (root and other crates),
  so it is an approved dependency — this only adds it to this crate's dev-deps.
- Tests live inline in `#[cfg(test)] mod tests`. `.unwrap()` is fine in tests.

## Commands you will need

| Purpose | Command | Expected |
|---------|---------|----------|
| Tests (this crate) | `cargo test -p mech-comm-bootstrap` | all pass |
| Tests (filtered) | `cargo test -p mech-comm-bootstrap dev_diagnostics` | new tests pass |
| Format | `cargo fmt --all --check` | exit 0 |

> **System-dependency note:** `mech-comm-bootstrap` depends on
> `mech-comm-infrastructure`, which links `cpal` → needs `libasound2-dev` (and
> the other deps in `.github/workflows/ci.yml`) to compile on Linux. If you see
> an `alsa-sys` "Package alsa was not found" build-script panic, the headers are
> missing — do **not** install them yourself; make the change, run
> `cargo fmt --all --check`, and rely on CI for compile/test verification. The
> `ort` linker may need `export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"`.

## Scope

**In scope**:

- `crates/bootstrap/src/dev_diagnostics.rs` (add a test module)
- `crates/bootstrap/Cargo.toml` (only to add `tempfile` to `[dev-dependencies]`
  if missing)

**Out of scope**:

- The production functions in `dev_diagnostics.rs` — pin current behavior, do
  not change it. If a test reveals a bug, STOP and report (separate plan).
- Any other file.

## Git workflow

- Work on the current branch.
- Commit style: `test(bootstrap): cover diagnostics session rotation and wav writer`.
- Do NOT push or open a PR unless instructed.

## Steps

### Step 1: Ensure `tempfile` dev-dependency

Check `crates/bootstrap/Cargo.toml`; add `tempfile = "3"` under
`[dev-dependencies]` if not present.

### Step 2: Test `rotate_sessions`

Add `#[cfg(test)] mod tests` at the end of `dev_diagnostics.rs`. Cover:

1. `rotate_keeps_newest_n_and_removes_oldest` — create `tempfile::tempdir()`,
   make N+2 subdirectories, set distinct modification times so ordering is
   deterministic (use `filetime` only if already available; otherwise create them
   sequentially with a tiny `std::thread::sleep(Duration::from_millis(10))`
   between `fs::create_dir` calls so mtimes differ). Call
   `rotate_sessions(dir.path(), N)`. Assert exactly N directories remain and that
   the **newest** N survive (the oldest two were removed).
2. `rotate_noop_when_under_limit` — create 2 dirs, `rotate_sessions(dir, 5)`,
   assert both remain.
3. `rotate_max_zero_is_noop` — create 3 dirs, `rotate_sessions(dir, 0)`, assert
   all 3 remain (the `max_sessions == 0` early return).
4. `rotate_ignores_files` — create some plain files plus a couple dirs; confirm
   files are never counted/removed (only `is_dir()` entries participate).

To read remaining directories, use `fs::read_dir` and collect dir names.

### Step 3: Test `write_wav_pcm16`

1. `wav_header_and_size_are_correct` — write a small known sample buffer (e.g.
   `&[0i16, 1, -1, 32767, -32768]`) to a temp path with `sample_rate = 16000`,
   `channels = 1`. Then read the file bytes and assert:
   - bytes `0..4` == `b"RIFF"`, `8..12` == `b"WAVE"`, `12..16` == `b"fmt "`,
     `36..40` == `b"data"`.
   - `data_bytes` (LE u32 at offset 40) == `samples.len() * 2`.
   - `riff_size` (LE u32 at offset 4) == `36 + data_bytes`.
   - total file length == `44 + samples.len() * 2`.
   - The PCM samples round-trip: bytes from offset 44 decode (LE i16) back to the
     input buffer.
2. `wav_empty_samples` — empty slice: header still valid, `data_bytes == 0`,
   file length == 44.

### Step 4: (Optional, cheap) Test `event_type`

Add `event_type_maps_each_variant` — construct one `PipelineEvent` of a couple
variants and assert the returned string matches (e.g. `FinalText` →
`"final_text"`). This pins the mapping against an unhandled variant. Skip if the
`PipelineEvent` constructors are awkward to build; it is not required for done.

### Step 5: Format and run

**Verify**:
- `cargo fmt --all --check` → exit 0
- `cargo test -p mech-comm-bootstrap dev_diagnostics` → all new tests pass
  (or, if ALSA headers are unavailable locally, confirm green in CI).

## Test plan

- New unit tests per Steps 2–4. Use `tempfile::tempdir()` for filesystem
  isolation; no global state.
- There is no existing test in this crate to mirror structurally; follow the
  inline `#[cfg(test)] mod tests` convention used across the workspace (e.g.
  `crates/infrastructure/src/audio/cpal_capture.rs` tests).
- Verification: `cargo test -p mech-comm-bootstrap` → all pass including the new
  rotation and WAV tests.

## Done criteria

ALL must hold:

- [ ] `cargo test -p mech-comm-bootstrap` exits 0 with new `dev_diagnostics`
      tests present (or confirmed green in CI if ALSA is unavailable locally).
- [ ] Rotation tests cover: keep-newest-N, under-limit no-op, max=0 no-op,
      files-ignored.
- [ ] WAV tests cover: header/size correctness with sample round-trip, and empty
      buffer.
- [ ] `cargo fmt --all --check` exits 0.
- [ ] `git status` shows only `dev_diagnostics.rs` (and possibly
      `bootstrap/Cargo.toml`) modified.
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- A test written to pin current behavior fails — `rotate_sessions` deleting the
  wrong set, or `write_wav_pcm16` producing an inconsistent header, would be a
  real bug. Report it; do not "fix" production code under this test plan.
- mtime-based ordering proves flaky in the test environment even with the
  sleep-between-creates approach — report it; do not weaken the assertion to
  "some dir removed". (A robust alternative: set mtimes explicitly only if a
  time-setting dev-dependency is already in the lockfile; do not add a new one.)

## Maintenance notes

- If a new `PipelineEvent` variant is added, `event_type` must handle it; the
  Step 4 test (if included) is a reminder, but `event_type` is a non-exhaustive
  `match` only if it uses `_` — confirm it lists every variant explicitly
  (it does today, `dev_diagnostics.rs:350-364`).
- A reviewer should confirm the rotation test asserts **which** directories
  survive (newest), not merely the count.
