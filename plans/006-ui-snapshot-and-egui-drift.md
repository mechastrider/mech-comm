# Plan 006: Make the UI snapshot test meaningful and resolve the egui version drift

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. **This plan begins with a decision gate (Step 0)** — if you cannot
> satisfy it, STOP and report rather than guessing. When done, update the status
> row for this plan in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- tests/ui_snapshot.rs Cargo.toml crates/presentation_desktop/Cargo.toml crates/bootstrap/Cargo.toml`

## Status

- **Priority**: P3
- **Effort**: S (docs/test-honesty path) to L (real version upgrade)
- **Risk**: LOW (documentation path) / MED–HIGH (upgrade path)
- **Depends on**: none
- **Category**: tests / tech-debt
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

Two related issues:

1. **The UI snapshot test asserts on a mock, not the app.** `tests/ui_snapshot.rs`
   renders a hand-built three-widget UI (a heading "Snapshot Test UI", a "Run"
   button, a "Status: READY" label) — none of the real `presentation_desktop`
   screen graph (panels, modals, retro theme). It therefore provides **false
   confidence**: a regression in the actual UI cannot fail this test.
2. **egui version drift.** The production crates pin `egui`/`eframe` **0.31**
   (`crates/presentation_desktop/Cargo.toml:13-14`,
   `crates/bootstrap/Cargo.toml:22-23`), while the root test crate pins
   `egui`/`egui_kittest` **0.34.1** (`Cargo.toml:23-24`). Two egui major-ish
   versions are compiled into the workspace, and the snapshot harness renders
   with a different egui than ships.

The drift's *test/prod-divergence* harm is currently moot precisely because the
snapshot test doesn't exercise prod UI — but the duplication is real (build size,
maintenance) and the placeholder test is misleading.

## Decision gate — Step 0 (do this first)

This plan has two viable end-states. Pick based on what you can verify; if
unsure, STOP and ask the operator.

- **Path A — De-risk the placeholder (default, S, LOW risk).** Keep the snapshot
  test rendering a self-contained UI, but make its *intent honest*: rename it and
  document (in-file) that it is a wgpu/egui rasterization smoke test, not an app
  snapshot. Then **align the egui versions** by either (a) bumping the test
  dependencies down to match prod (`egui`/`egui_kittest` to `0.31`), or (b)
  leaving them and documenting why. This removes the "drift + false confidence"
  trap without a full UI rewrite.
- **Path B — Real app snapshot + upgrade (L, MED–HIGH risk).** Upgrade the
  production crates `presentation_desktop` and `bootstrap` from egui/eframe 0.31
  to 0.34.x (matching the test stack), then make the snapshot test render the
  actual app UI. This is a genuine framework migration (egui has breaking changes
  across 0.31→0.34) and should only be taken if the operator wants the upgrade.

**Recommended: Path A.** It resolves the audit finding (misleading test + version
drift) cheaply and safely. Do Path B only on explicit instruction.

The steps below implement **Path A**. If the operator chose Path B, STOP and
request a dedicated migration plan instead — do not attempt the upgrade under
this plan's verification gates.

## Current state

`tests/ui_snapshot.rs` (`tests/ui_snapshot.rs:26-66`) builds a synthetic UI via
`egui_kittest::Harness::builder().wgpu()...build_ui(|ui| { /* heading, Run
button, Status label */ })`, renders it, and diff-compares against
`tests/snapshots/main_ui.png` with a `MAX_DIFF_PERCENT = 0.2` tolerance. The test
function is `main_ui_matches_snapshot` (`tests/ui_snapshot.rs:150`).

Dependency pins:

- Root (`Cargo.toml:22-25`, `[dev-dependencies]`):
  `egui = "0.34.1"`, `egui_kittest = { version = "0.34.1", features = ["wgpu"] }`,
  `image = "0.25.6"`.
- `crates/presentation_desktop/Cargo.toml:13-14`: `eframe = "0.31"`, `egui = "0.31"`.
- `crates/bootstrap/Cargo.toml:22-23`: `eframe = "0.31"`, `egui = "0.31"`.

## Commands you will need

| Purpose | Command | Expected |
|---------|---------|----------|
| Build snapshot test | `cargo test --test ui_snapshot --no-run` | exit 0 |
| Run snapshot test | `cargo test --test ui_snapshot` | pass |
| Build UI crates | `cargo build -p mech-comm-presentation-desktop -p mech-comm-bootstrap` | exit 0 |
| Format | `cargo fmt --all --check` | exit 0 |
| Tests | `cargo test --workspace` | all pass |

> **System-dependency note:** the snapshot test uses `egui_kittest` with **wgpu**
> and the root test crate also links `infrastructure` (→ `cpal`). On Linux this
> needs the full `.github/workflows/ci.yml` dep set (`libasound2-dev`,
> `libvulkan-dev`, `mesa-vulkan-drivers`, `libxkbcommon-dev`, the xcb libs). If
> these are missing locally, the test cannot build/run — do **not** install
> them; make changes, `cargo fmt --all --check`, and verify in CI. `ort` linker:
> `export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"`.

## Scope (Path A)

**In scope**:

- `tests/ui_snapshot.rs` (rename test, add an in-file doc comment clarifying it is
  a rasterization smoke test, not an app snapshot)
- `Cargo.toml` (root `[dev-dependencies]` — align egui/egui_kittest version with
  prod if you take the downgrade sub-option)
- `tests/snapshots/main_ui.png` (only if a version change shifts rendering and the
  baseline must be regenerated via `UPDATE_SNAPSHOTS=true`)

**Out of scope (Path A)**:

- `crates/presentation_desktop/**`, `crates/bootstrap/**` production code and their
  egui pins — no upgrade under Path A.
- Rewriting the test to render the real app (that is Path B).

## Git workflow

- Work on the current branch.
- Commit style: `test(ui): clarify snapshot is a render smoke test; align egui versions`.
- Do NOT push or open a PR unless instructed.

## Steps (Path A)

### Step 1: Make the test's intent honest

In `tests/ui_snapshot.rs`:

- Rename `main_ui_matches_snapshot` →
  `egui_wgpu_render_smoke_matches_baseline` (and `SNAPSHOT_NAME` accordingly if
  you also rename the baseline; if you rename the baseline file, regenerate it in
  Step 3).
- Add a module-level doc comment stating plainly: this test renders a synthetic,
  self-contained egui scene to validate the wgpu/egui rasterization pipeline and
  catch gross rendering breakage across deps/toolchains; it does **not** render
  the production `presentation_desktop` UI, and a passing result does not imply
  the app UI is unchanged.

Keep the rendering body and diff logic as-is (it works).

### Step 2: Resolve the version drift

Choose one and record which in the commit message:

- **2a (recommended): align test deps to prod (0.31).** In root `Cargo.toml`
  `[dev-dependencies]`, change `egui` and `egui_kittest` from `0.34.1` to the
  `0.31`-compatible versions (`egui = "0.31"`, `egui_kittest = { version = "0.31", features = ["wgpu"] }`).
  Confirm a `0.31`-line `egui_kittest` exists on crates.io; if the kittest 0.31
  API differs (e.g. `Harness` builder methods), adjust the test calls minimally
  to compile. If kittest has no 0.31 release compatible with egui 0.31, STOP and
  report — then sub-option 2b is the fallback.
- **2b (fallback): keep versions, document why.** If aligning is infeasible
  (kittest version availability), leave the pins and add a comment in root
  `Cargo.toml` above the egui dev-deps explaining that the snapshot test
  intentionally uses a newer egui *only* for rasterization smoke-testing and does
  not share types with the prod UI crates. This at least records the divergence
  as intentional.

### Step 3: Regenerate the baseline if rendering shifted

If you renamed the baseline or changed the egui version, regenerate:

```
UPDATE_SNAPSHOTS=true cargo test --test ui_snapshot
```

then run without the env var to confirm it passes. Commit the updated
`tests/snapshots/*.png`. (The test auto-writes a baseline when none exists —
`tests/ui_snapshot.rs:159-171`.)

### Step 4: Format and verify

**Verify**:
- `cargo fmt --all --check` → exit 0
- `cargo test --test ui_snapshot` → pass (or confirmed green in CI)
- `cargo test --workspace` → all pass (or CI)

## Test plan

- No new test logic; the existing render+diff test is retained but renamed and
  honestly documented.
- If versions changed, the regenerated baseline is the new ground truth.
- Verification: `cargo test --test ui_snapshot` passes; `cargo test --workspace`
  unaffected.

## Done criteria (Path A)

ALL must hold:

- [ ] `tests/ui_snapshot.rs` has a doc comment stating it is a rasterization
      smoke test, not an app snapshot; the test function is renamed accordingly.
- [ ] egui version drift is resolved: either root dev-deps aligned to `0.31`
      (2a), or an explanatory comment documents the intentional divergence (2b).
- [ ] `cargo test --test ui_snapshot` passes (locally or CI).
- [ ] `cargo fmt --all --check` exits 0; `cargo test --workspace` passes.
- [ ] No production UI crate (`presentation_desktop`/`bootstrap`) source or egui
      pin changed.
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- The operator wants the real app rendered in the snapshot or a 0.31→0.34 upgrade
  — that is Path B and needs its own migration plan.
- `egui_kittest` has no release compatible with egui `0.31` (blocks 2a) — fall
  back to 2b and note it, or report.
- Aligning versions cascades into compile errors across the workspace (it should
  not affect prod crates, which already pin 0.31) — report rather than editing
  prod crates.

## Maintenance notes

- The honest framing in Step 1 prevents future readers from trusting this test as
  app coverage. If real app-UI snapshot coverage is desired later, that is a
  separate (Path B) effort that should render `MechCommApp` via `eframe`/kittest
  at the *prod* egui version.
- A reviewer should confirm no production behavior or dependency changed and that
  the baseline PNG (if regenerated) was produced by `UPDATE_SNAPSHOTS=true`, not
  hand-edited.
