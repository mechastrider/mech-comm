# Plan 003: Make `cargo clippy` run clean on Linux and enforce it in CI

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- .github/workflows/ci.yml crates/infrastructure/src/keyboard`
> If those changed since this plan was written, re-read them before proceeding.

## Status

- **Priority**: P2
- **Effort**: M (uncertain — see "Why effort is uncertain")
- **Risk**: MED
- **Depends on**: none
- **Category**: dx
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

CI runs only `cargo fmt --check` and `cargo test --workspace`
(`.github/workflows/ci.yml`). Clippy is **not** in CI. Per AGENTS.md:

> `cargo clippy --workspace --all-targets -- -D warnings` currently fails on
> Linux because Windows-only keyboard code in `infrastructure` is compiled but
> unused; use the CI commands above on Linux unless that is fixed.

So lint never runs on the primary CI/dev platform (Linux). Warnings accumulate
invisibly, and the Windows keyboard code is the documented blocker. This plan
makes clippy pass on Linux and adds it as a CI gate so the project gets lint
coverage going forward.

### Why effort is uncertain (read before estimating)

The advisor could **not** enumerate the actual clippy warnings while writing this
plan: this environment lacks the ALSA dev headers (`libasound2-dev`), so the
workspace does not even finish compiling under clippy here. The known blocker is
"Windows-only keyboard code compiled-but-unused on Linux" (dead-code/unused
warnings), but there may be additional warnings elsewhere. Therefore this plan is
**incremental and CI-driven**: first get clippy to *run and report* in CI
(non-blocking), read the real warning list from the CI logs, fix them, then flip
clippy to blocking. Do not assume the keyboard fix alone is sufficient.

## Current state

CI (`.github/workflows/ci.yml`) — two jobs, `fmt` and `test`. The `test` job
already installs the Linux media/X deps:

```yaml
      - name: Install Linux dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y \
            libasound2-dev libvulkan-dev libxcb-render0-dev \
            libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev \
            mesa-vulkan-drivers
```

The keyboard module is declared **unconditionally**
(`crates/infrastructure/src/keyboard/mod.rs`):

```rust
mod logging_keyboard;
mod noop_keyboard;
pub mod windows_send_input;

pub use logging_keyboard::LoggingKeyboardController;
pub use noop_keyboard::NoopKeyboardController;
pub use windows_send_input::{KeyboardProfile, WindowsSendInputKeyboard};
```

`windows_send_input.rs` (1019 lines) contains both cross-platform helpers
(`lookup_key`, scan-code tables) compiled everywhere and Windows-FFI code; the
`windows` crate itself is a Windows-only dependency
(`crates/infrastructure/Cargo.toml:28-32`, `[target.'cfg(target_os = "windows")'.dependencies]`).
On Linux the `WindowsSendInputKeyboard` type and its methods are compiled but
never constructed, producing dead-code/unused warnings under `-D warnings`.

## Commands you will need

| Purpose | Command | Expected |
|---------|---------|----------|
| Clippy (workspace) | `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 (the goal) |
| Clippy (no fail) | `cargo clippy --workspace --all-targets` | runs; lists warnings |
| Format | `cargo fmt --all --check` | exit 0 |
| Tests | `cargo test --workspace` | all pass |
| YAML sanity | `cat .github/workflows/ci.yml` | review |

> **System-dependency note:** clippy must compile the workspace, which needs the
> same Linux deps the CI `test` job installs (`libasound2-dev`, etc.). If they
> are missing locally you will see an `alsa-sys` build-script panic
> (`Package alsa was not found`) before any lint runs — that is an environment
> gap, **not** a clippy finding. Do not install system packages yourself. If you
> cannot compile locally, do Steps 1–2 (code + CI changes) and rely on CI to
> enumerate/verify warnings (Step 3), as described below. The `ort` linker may
> also need `export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"`.

## Scope

**In scope**:

- `.github/workflows/ci.yml` (add a clippy job)
- `crates/infrastructure/src/keyboard/mod.rs` and
  `crates/infrastructure/src/keyboard/windows_send_input.rs` (conditional
  compilation / targeted lint fixes only)
- Other source files **only** where clippy reports a warning that must be fixed
  to reach `-D warnings` clean. Prefer fixing the warning idiomatically; do
  **not** blanket-`#[allow]` (per AGENTS.md, do not bypass clippy with `#[allow]`
  without alignment).

**Out of scope**:

- Any behavior change. This is lint/CI only.
- Refactoring `windows_send_input.rs` structure beyond what's needed to silence
  warnings on non-Windows.

## Git workflow

- Work on the current branch.
- Commit style (conventional commits): `ci: run clippy with -D warnings` and, if
  separate, `fix(keyboard): gate windows-only keyboard code behind cfg`.
- Do NOT push or open a PR unless instructed.

## Steps

### Step 1: Stop the Windows-only keyboard code from warning on non-Windows

Pick the **minimal** approach that compiles cleanly. Recommended: gate the
Windows-specific implementation so it is only compiled on Windows, while keeping
the cross-platform helpers and the `Noop`/`Logging` controllers available
everywhere.

Concretely, in `crates/infrastructure/src/keyboard/mod.rs`, make the
Windows-only surface conditional:

```rust
mod logging_keyboard;
mod noop_keyboard;
pub mod windows_send_input;

pub use logging_keyboard::LoggingKeyboardController;
pub use noop_keyboard::NoopKeyboardController;

#[cfg(target_os = "windows")]
pub use windows_send_input::{KeyboardProfile, WindowsSendInputKeyboard};
```

Then, inside `windows_send_input.rs`, ensure the types that are unused on
non-Windows (`WindowsSendInputKeyboard` and any Windows-only `impl`/helpers that
trigger dead-code warnings) carry `#[cfg(target_os = "windows")]`, while keeping
genuinely cross-platform, **tested** helpers (e.g. `lookup_key`, the scan-code
tables, and their `#[cfg(test)]` tests) compiled on all platforms.

Important: check who constructs `WindowsSendInputKeyboard`. Likely only
`crates/bootstrap/src/main.rs` under a `#[cfg(target_os = "windows")]` path —
confirm with:

```
grep -rn "WindowsSendInputKeyboard\|KeyboardProfile" crates/ --include=*.rs
```

If a non-Windows code path references these types, gating the re-export will
break that build — in that case gate the *call site* too (it should already be
Windows-only since real key injection needs Windows). If you find a genuine
cross-platform use, STOP and report; do not invent a stub.

**Verify** (if you can compile locally): `cargo clippy --workspace --all-targets`
no longer reports unused/dead-code warnings originating in `windows_send_input.rs`
on this Linux host.

### Step 2: Add a clippy job to CI

Add a third job to `.github/workflows/ci.yml`, mirroring the `test` job's toolchain
and Linux-dependency install (clippy must compile the same crates). Make it
**non-blocking first** so the run surfaces the full warning list without failing
the pipeline while you triage:

```yaml
  clippy:
    name: Clippy
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust toolchain
        uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy

      - name: Install Linux dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y \
            libasound2-dev libvulkan-dev libxcb-render0-dev \
            libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev \
            mesa-vulkan-drivers

      - name: Cache cargo
        uses: Swatinem/rust-cache@v2

      - name: Clippy
        run: cargo clippy --workspace --all-targets -- -D warnings
```

> If you cannot enumerate warnings locally, push this job and read the CI logs to
> get the authoritative warning list, then proceed to Step 3. If you prefer not
> to land a red CI while triaging, temporarily drop `-- -D warnings` (so the job
> reports but passes), enumerate, fix in Step 3, then restore `-- -D warnings`.

### Step 3: Fix the remaining warnings to reach `-D warnings` clean

For each warning clippy reports (locally or from CI logs):

- Fix it idiomatically (e.g. `clippy::needless_return`, `redundant_clone`,
  `useless_conversion`). Reach for the `rust-skills` skill if available.
- Only use a scoped `#[allow(clippy::...)]` with a one-line `// why` comment when
  the lint is a genuine false positive; never a crate-wide blanket allow.

Keep fixes behavior-preserving. Re-run until clean.

**Verify**: `cargo clippy --workspace --all-targets -- -D warnings` → exit 0
(locally if deps available; otherwise the CI `clippy` job is green).

### Step 4: Confirm nothing else regressed

**Verify**:
- `cargo fmt --all --check` → exit 0
- `cargo test --workspace` → all pass (or confirmed green in CI)

### Step 5: Update the AGENTS.md note

AGENTS.md (the "Cursor Cloud" / "Lint" guidance) currently says clippy fails on
Linux and to skip it. Update that note to reflect that clippy now runs in CI and
is expected to pass on Linux. Keep the edit minimal and in English (AGENTS.md is
English per the language policy).

## Test plan

- No new unit tests (this is lint/CI work). The cross-platform keyboard helper
  tests in `windows_send_input.rs` (`#[cfg(test)]`, ~`windows_send_input.rs:412+`)
  must still compile and pass on Linux — do **not** gate them behind
  `target_os = "windows"`.
- Verification is the clippy + test commands above, and a green CI `clippy` job.

## Done criteria

ALL must hold:

- [ ] `.github/workflows/ci.yml` has a `clippy` job running
      `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] That clippy invocation exits 0 (verified locally or via a green CI job).
- [ ] `cargo test --workspace` still passes; keyboard helper unit tests still run
      on Linux.
- [ ] AGENTS.md no longer instructs developers to skip clippy on Linux.
- [ ] `cargo fmt --all --check` exits 0.
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- Reaching `-D warnings` clean would require changing runtime behavior, not just
  lint-level fixes.
- A non-Windows code path genuinely constructs `WindowsSendInputKeyboard` (gating
  it would break the build) — report the call site.
- The total warning count is large and clearly spans many modules (i.e. effort is
  L, not M): land Steps 1–2 (clippy reporting in CI, non-blocking) and report the
  warning inventory so the operator can decide how to phase the cleanup, rather
  than fixing dozens of unrelated lints under one plan.

## Maintenance notes

- Once clippy is a CI gate, new warnings fail the build — contributors must run
  `cargo clippy --workspace --all-targets -- -D warnings` locally (needs the
  Linux deps). Consider mentioning this in the README "dev setup" section (see
  plan 007).
- A reviewer should confirm no `#[allow(...)]` was added without a justifying
  comment, and that cross-platform keyboard tests still execute on Linux.
- Deferred: enabling clippy on a Windows runner to also lint the
  `target_os = "windows"` code is out of scope here; note it as a follow-up.
