# GUI Desktop Tech Debt Backlog

Tracked technical debt for `crates/presentation_core` (framework-agnostic UI logic) and
`crates/presentation_tauri` (Tauri v2 + React/Vite shell), plus related bootstrap wiring.

> **Formerly** the egui desktop backlog for the now-deleted `crates/presentation_desktop`.
> The desktop UI was migrated from egui/eframe to **Tauri v2 + React/Vite**; see the
> [Migration note](#migration-note) for how the old items map onto the new crates.

**Source:** thermo-nuclear code quality review (2026-06-10), aligned with `rust-tauri-desktop-development` and `rust-desktop-applications` skills.

**How to work items:** use the [`gui-tech-debt-backlog`](../skills/gui-tech-debt-backlog/SKILL.md) skill.

## Status legend

| Status | Meaning |
|--------|---------|
| `todo` | Not started |
| `in_progress` | Actively being worked (only one at a time) |
| `blocked` | Waiting on dependency or decision |
| `done` | Merged; acceptance criteria met |

## Priority overview

| Priority | Theme | Items |
|----------|-------|-------|
| **P0** | Structural decomposition, layer boundaries | TD-GUI-001 … TD-GUI-003 |
| **P1** | UI thread responsiveness | TD-GUI-004 … TD-GUI-006 |
| **P2** | Testability and documentation | TD-GUI-007 … TD-GUI-009 |
| **P3** | Polish and ergonomics | TD-GUI-010 … TD-GUI-013 |

---

## Migration note

The egui/eframe desktop UI (`crates/presentation_desktop`) was migrated to **Tauri v2 + React/Vite**.
The crate was deleted and its responsibilities split in two:

- **`crates/presentation_core`** — framework-agnostic UI logic with no GUI deps:
  `UiController`, `AppViewState`/`SharedViewState` behind `Arc<RwLock>`, `AppUiCommand` pure
  transitions, `snapshot_dto.rs` (`UiSnapshotDto`), `event_log.rs`, `background_job.rs`,
  `model_scan.rs`, `muted_command_cue.rs`, `desktop_system_command_effects.rs`,
  `problem_report.rs`, `recoverable_error.rs`, `controller_test_support.rs`.
  Tested via `cargo test -p mech-comm-presentation-core`.
- **`crates/presentation_tauri`** — the Tauri v2 + React/Vite shell: `src/lib.rs` (`run(controller)`),
  `src/state.rs` (`AppState { controller }`), `src/commands.rs` (`#[tauri::command]` handlers
  including `tick()` and `get_snapshot()`), and `ui/` (React + Vite frontend with `cockpit.css`
  and `components/`).

`crates/bootstrap` is the composition root and calls `presentation_tauri::run(controller)`.
`presentation_tauri` and `bootstrap` are **excluded** from the cargo workspace (they need Node and
an embedded frontend) and are built via `--manifest-path`; run them with `cargo app` or
`scripts/run.ps1` / `scripts/run.sh`, **not** `cargo run -p mech-comm-bootstrap`.

**Model:** `spawn_event_processor` is the single mutator of `AppViewState`; the React frontend polls
`tick()` + `get_snapshot()` on an adaptive cadence (~30fps active / ~4fps idle); user actions are
`invoke(<command>)` calls mapped 1:1 to `AppUiCommand`. The serde IPC boundary (`UiSnapshotDto`)
replaced the egui draw boundary.

**Impact on the items below.** All TD-GUI items were already `done` before the migration. Items
about decomposition, layer boundaries, state/command/event-log/background-job logic, controller
construction, error surfacing, and tests carried over into `presentation_core` and remain valid
(paths updated). Items that were **purely egui immediate-mode concerns** (per-frame snapshot reads,
per-frame `format_event` allocation, immediate-mode `push_id`, custom `retro_theme` painting) are
**obsolete**: the egui draw loop they targeted no longer exists. They are kept for history, marked
`obsolete (egui)`, with a one-line note on what (if anything) replaced them under the new model.

The egui snapshot tests (`tests/ui_snapshot.rs`, `tests/snapshots/`) were removed with the migration.

---

## P0 — Structural (behavior-preserving)

### TD-GUI-001 — Decompose `app.rs` into UI modules

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** medium (mechanical refactor)
- **Depends on:** —
- **Blocks:** TD-GUI-007 (easier once modules exist)

> **Migration:** the egui `app.rs` / `ui/` screen graph no longer exists. The screen graph now
> lives in the React/Vite frontend under `crates/presentation_tauri/ui/components/`; the original
> egui module split is obsolete. Kept for history.

**Problem (historical):** `crates/presentation_desktop/src/app.rs` was ~1700 lines and held the entire egui screen graph (title bar, panels, modals, helpers). Violated the 1k-line maintainability bar and the `docs/RUST_ARCHITECTURE_DRAFT.md` expectation of a `ui/` tree.

**Goal:** Split into focused modules without behavior changes.

**Historical layout (egui, now removed):**

```text
presentation_desktop/src/
  app.rs                 # MechCommApp + thin update() orchestration
  ui/
    mod.rs
    top_panel.rs         # window_title_bar, top_panel_controls, stage_indicator
    side_panel.rs        # side_panel_settings, side_panel_metrics
    central_events.rs    # central_panel_events, format_event, filter_toggle
    chrome.rs            # window_resize_handles, modal_header, section_box
    modals/
      mod.rs
      advanced_settings.rs
      first_run.rs
    widgets/
      mod.rs
      settings_rows.rs   # stt_engine_row, sherpa_*_row, combo_selected_text_fit
```

**Acceptance criteria (historical):**

- [x] `app.rs` under ~200 lines (orchestration only).
- [x] No new public API surface unless required for module boundaries.
- [x] `cargo fmt --check`, `cargo test --workspace` pass.
- [x] `mw5_integration_v3` unchanged (no command-pipeline impact expected).
- [x] Visual behavior unchanged (manual smoke run).

**Skills:** `rust-tauri-desktop-development`, `rust-skills`.

---

### TD-GUI-002 — Move profile orchestration out of presentation

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** medium
- **Depends on:** —
- **Blocks:** —

**Problem:** `UiController` (now in `presentation_core`) imported `mech_comm_infrastructure::command` (`merge_schemas_with_system`, `merge_nodes_with_system`, `whole_command_phrases`). Presentation must not depend on infrastructure (Clean Architecture / `AGENTS.md`).

**Goal:** Profile load + STT grammar update lives in the application layer; `UiController` calls a single use-case/port method.

**Suggested approach:**

1. Add `LoadProfileUseCase` (or extend existing profile-related use case) in `application`.
2. Port accepts `ProfileRepository`, profile buffers, and `SttEngine` mut access via injected dependencies.
3. Remove `mech_comm_infrastructure` from `presentation_core/Cargo.toml` if no other imports remain (bootstrap wires the concrete deps).

**Acceptance criteria:**

- [x] `presentation_core` has no `mech_comm_infrastructure` dependency.
- [x] `on_profile_changed` / `reload_selected_profile` delegate to application layer.
- [x] Profile switch + grammar update behavior unchanged.
- [x] `cargo test --workspace` pass; `mw5_integration_v3` pass.

**Skills:** `rust-skills`, architecture draft in `docs/RUST_ARCHITECTURE_DRAFT.md`.

---

### TD-GUI-003 — Local modal draft editing (stop per-frame `AppConfig` clone)

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** small–medium
- **Depends on:** TD-GUI-001 (recommended; modals in separate files)
- **Blocks:** —

> **Migration:** the per-frame clone was a symptom of the egui immediate-mode draw loop, which no
> longer exists. Under Tauri the frontend owns transient draft inputs and only `invoke`s on
> Apply / Finish / Cancel / Close; controller-owned draft state lives in `presentation_core`. The
> per-frame clone concern is obsolete; the draft-ownership outcome carried over.

**Problem (historical):** While Advanced Settings or First-run wizard was open, every egui frame cloned `settings_draft` from `SharedViewState`, mutated locally, then wrote back with another clone (egui `app.rs` advanced/first-run modals).

**Goal:** Draft edits stay frontend-local or controller-owned until Apply / Finish / Cancel / Close.

**Acceptance criteria:**

- [x] No per-frame `settings_draft` clone/write in modal render paths.
- [x] Apply still calls `on_apply_risky_clicked` with correct draft snapshot.
- [x] Cancel/close restores draft from `SettingsUseCase` as today.
- [x] First-run Finish persists expected fields.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-tauri-desktop-development`.

---

## P1 — UI thread responsiveness

### TD-GUI-004 — Background model directory scan

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P1
- **Effort:** medium
- **Depends on:** —
- **Blocks:** —

**Problem:** `ModelScanCache::suggestions` ran `scan_model_suggestions()` (filesystem walk) synchronously on each poll while a modal is open, blocking the snapshot path.

**Goal:** Scan on a worker thread; the snapshot reads cached `JobStatus` / `ModelSuggestions`.
Now lives in `presentation_core` (`model_scan.rs` + `background_job.rs`).

**Acceptance criteria:**

- [x] No `fs::read_dir` / recursive scan on the snapshot/`tick()` path.
- [x] Suggestions still refresh ~every 2s while modal active.
- [x] Unit tests for cache/state transitions (idle → running → done).
- [x] `cargo test -p mech-comm-presentation-core` pass.

**Skills:** `rust-tauri-desktop-development` (background work pattern).

---

### TD-GUI-005 — Single snapshot read per frame in `update()`

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P1
- **Effort:** small–medium
- **Depends on:** TD-GUI-001 (recommended)
- **Blocks:** —

> **Migration:** the egui per-frame `update()` draw loop with repeated `state.read()` calls no
> longer exists. Under Tauri the frontend polls `get_snapshot()`, which takes a single
> `SharedViewState` read and serializes a `UiSnapshotDto` (`snapshot_dto.rs`); the lock contention
> this item targeted is structurally resolved by the snapshot boundary. Obsolete.

**Problem (historical):** egui panel functions acquired `state.read().unwrap()` many times per frame; the event-processor writes contended on the same `RwLock`.

**Goal:** One read (or short-lived guard) at start of `update`, pass `&AppViewState` into panel functions; writes only on user interaction.

**Acceptance criteria:**

- [x] `update()` and panel entry points do not call `state.read()` more than once per frame (except intentional writes on interaction).
- [x] No functional regression in pipeline status, metrics, or event log.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-tauri-desktop-development`.

---

### TD-GUI-006 — Event log rendering cache or virtualization

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P1
- **Effort:** medium
- **Depends on:** TD-GUI-001 (recommended)
- **Blocks:** —

> **Migration:** the egui immediate-mode redraw that re-ran `format_event()` for every visible line
> every frame is gone. Event-log model logic now lives in `presentation_core::event_log`; the React
> frontend renders (and can virtualize) the log from `UiSnapshotDto`, and DOM diffing replaces the
> per-frame formatting concern. The original egui-render optimization is obsolete; the preformatted
> log model carried over.

**Problem (historical):** Up to 1000 events × `format_event()` allocation every egui frame at ~30 FPS while the pipeline is running.

**Goal:** Reduce per-frame work — e.g. preformatted lines in `push_event`, dirty flag, or virtualized scroll.

**Acceptance criteria:**

- [x] `format_event` not called for every visible line every frame while idle.
- [x] Filter toggles still work; copy-to-clipboard unchanged.
- [x] Tests for cache invalidation on new events / filter change.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-tauri-desktop-development`.

---

## P2 — Testability and documentation

### TD-GUI-007 — Introduce `AppUiCommand` and central handler

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P2
- **Effort:** medium
- **Depends on:** TD-GUI-001, TD-GUI-002 (recommended)
- **Blocks:** TD-GUI-008

**Problem:** UI transitions are scattered across many `UiController` methods; duplicated draft/filter sync logic.

**Goal:** Typed command enum + `UiController::handle(command)` (or `AppUiState::apply`) with testable transitions.
Now in `presentation_core` (`AppUiCommand`); under Tauri each frontend `invoke(<command>)` maps 1:1 to an `AppUiCommand`.

**Acceptance criteria:**

- [x] Command enum covers start/stop, profile change, modal open/close, apply/discard, filter persist, side-panel persist.
- [x] At least 5 unit tests for pure (framework-agnostic) transitions.
- [x] Existing UI behavior unchanged.
- [x] `cargo test -p mech-comm-presentation-core` pass.

**Skills:** `rust-tauri-desktop-development`, `rust-skills`.

---

### TD-GUI-008 — Unit tests for controller and view-state logic

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P2
- **Effort:** small–medium
- **Depends on:** TD-GUI-007 (recommended, not strict)
- **Blocks:** —

**Problem:** `controller.rs` and the view-state helpers (`apply_event_to_stages`, `format_event`, `poll_apply_job`) had no tests.

**Goal:** Targeted tests with noop/mock dependencies. These now live in `presentation_core` and
need no GUI harness (`controller_test_support.rs`).

**Minimum test list:**

- [x] `apply_event_to_stages` — stage transitions per event type
- [x] `poll_apply_job` — success / failure updates `config_save_state`
- [x] `format_event` / `EventFilter::matches` edge cases
- [x] `push_event` duplicate partial (already covered; keep green)

**Acceptance criteria:**

- [x] New tests in `presentation_core` (no GUI harness required).
- [x] `cargo test -p mech-comm-presentation-core` pass.

**Skills:** `rust-skills`.

---

### TD-GUI-009 — Align architecture doc with actual GUI layout

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P2
- **Effort:** small
- **Depends on:** TD-GUI-001
- **Blocks:** —

**Problem (historical):** `docs/RUST_ARCHITECTURE_DRAFT.md` referenced `app_state.rs` and `ui/` under presentation_desktop; the egui code used `app_view_state.rs` and a monolithic `app.rs`.

**Goal:** Keep the Russian architecture doc matching the repository. Note: after the Tauri migration the
presentation layer is `presentation_core` (framework-agnostic logic) + `presentation_tauri` (Tauri/React
shell); the doc must reflect that split rather than the old `presentation_desktop` tree.

**Acceptance criteria:**

- [x] Module tree in doc matches repository.
- [x] Layer dependency rules for presentation documented (no infrastructure import).
- [x] No stale file names.

**Skills:** — (docs only, Russian per language policy).

---

## P3 — Polish

### TD-GUI-010 — `UiDependencies` struct for controller construction

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small
- **Depends on:** TD-GUI-002 (if constructor signature changes again)
- **Blocks:** —

**Problem:** `UiController::new` (in `presentation_core`) has 12 parameters and `#[allow(clippy::too_many_arguments)]`.

**Goal:** Single `UiDependencies` (or builder) struct; bootstrap wiring updated.

**Acceptance criteria:**

- [x] No `too_many_arguments` allow on constructor.
- [x] Bootstrap compiles and runs with `--fake` (via `cargo app` / `scripts/run.sh`).
- [x] `cargo test --workspace` pass.

---

### TD-GUI-011 — Surface recoverable errors in UI

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small–medium
- **Depends on:** TD-GUI-001 (status area in UI modules)
- **Blocks:** —

**Problem:** Many failures only `tracing::error` (device change, profile load, manual execute).

**Goal:** Last recoverable error visible in a status area or dismissible banner (`AppViewState::last_error`).
The recoverable-error model lives in `presentation_core` (`recoverable_error.rs`) and surfaces through
`UiSnapshotDto`; the React frontend renders the banner.

**Acceptance criteria:**

- [x] User-visible message for profile load failure, device set failure, apply failure (some already via `ConfigSaveState`).
- [x] No new panics; errors clear on successful action or dismiss.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-tauri-desktop-development` (error visibility).

---

### TD-GUI-012 — Stable `push_id` for device and profile lists

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small
- **Depends on:** TD-GUI-001 (side panel module)
- **Blocks:** —

> **Migration:** egui `ui.push_id(...)` widget-identity handling is gone. The React frontend
> renders device/profile lists from `UiSnapshotDto` and keys rows by stable domain ids (the React
> `key` prop). `device_ids` is still carried on the snapshot; the egui-specific concern is obsolete.

**Problem (historical):** egui combo rows used index-based `selectable_label`; unstable if the device list order changes.

**Goal:** `ui.push_id(device_id, …)` / `push_id(profile_name, …)` for list rows.

**Acceptance criteria:**

- [x] Device and profile combo rows use stable domain ids.
- [x] Selection behavior unchanged when list refreshes.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-tauri-desktop-development`.

---

### TD-GUI-013 — Split `retro_theme.rs` into theme / widgets / paint

- **Status:** `done` — _obsolete (egui)_
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small (mechanical)
- **Depends on:** TD-GUI-001 (optional ordering)
- **Blocks:** —

> **Migration:** the egui `retro_theme` (colors, custom widgets, immediate-mode painting) was
> removed. Theming/painting is now CSS in `crates/presentation_tauri/ui/cockpit.css` with React
> components under `ui/components/`. This egui-only item is obsolete.

**Problem (historical):** egui `retro_theme.rs` ~700 lines mixing colors, widgets, and custom painting.

**Goal:** `theme.rs`, `widgets.rs`, `paint.rs` (or `retro_theme/` module) with re-exports from `retro_theme/mod.rs` if needed.

**Acceptance criteria:**

- [x] No file in `retro_theme/` over ~400 lines.
- [x] Public API unchanged for call sites (or thin re-export layer).
- [x] Visual smoke unchanged (`--fake` run).
- [x] `cargo test --workspace` pass.

---

## Suggested execution order

Work top-to-bottom within each priority; respect **Depends on** links.

```text
P0:  TD-GUI-001 → TD-GUI-003
     TD-GUI-002 (parallel with 001)

P1:  TD-GUI-004, TD-GUI-005, TD-GUI-006 (after or parallel with P0)

P2:  TD-GUI-007 → TD-GUI-008
     TD-GUI-009 (after 001)

P3:  any order after P2 items that matter to the task
```

## Changelog

| Date | Change |
|------|--------|
| 2026-06-10 | Initial backlog from GUI thermo-nuclear review |
| 2026-06-10 | TD-GUI-001 done: `app.rs` → `ui/` modules (top_panel, side_panel, central_events, chrome, modals, widgets) |
| 2026-06-10 | TD-GUI-002 done: `LoadProfileUseCase` + `ProfileComposition` port; removed infrastructure dep from presentation |
| 2026-06-10 | TD-GUI-003 done: modal-owned drafts (`advanced_settings_draft`, `first_run_draft`) with take/put; `on_apply_risky_clicked(draft)` |
| 2026-06-10 | TD-GUI-004 done: `ModelScanCache` background worker (`ModelScanStatus` idle/running/done), `tick`/`poll` API |
| 2026-06-10 | TD-GUI-005 done: `UiFrameSnapshot::capture` (one read, no lock during render); filter persist via `apply_event_filter_change` |
| 2026-06-11 | TD-GUI-006 done: `LoggedPipelineEvent` preformats at `push_event`; `FilteredEventLogCache` for copy; `event_log` module |
| 2026-06-11 | TD-GUI-007 done: `AppUiCommand` + `UiController::handle`; pure transitions in `app_ui_command.rs`; UI call sites routed through handle |
| 2026-06-11 | TD-GUI-008 done: unit tests for `apply_event_to_stages`, `poll_apply_job`, `format_pipeline_event`, `EventFilter::matches`; `test_controller_with_apply_job` helper |
| 2026-06-11 | TD-GUI-009 done: `RUST_ARCHITECTURE_DRAFT.md` — актуальное дерево `presentation_desktop`, раздел Presentation с правилами зависимостей |
| 2026-06-11 | TD-GUI-009 follow-up: синхронизированы деревья application/infrastructure/bootstrap; уточнены правила UI-only I/O; egui skill → `app_view_state` |
| 2026-06-27 | Migration: egui/eframe → Tauri v2 + React/Vite. `presentation_desktop` deleted; logic split into `presentation_core` (framework-agnostic) + `presentation_tauri` (shell). Backlog reframed: paths updated; egui immediate-mode items (TD-GUI-001/003/005/006/012/013) marked `obsolete (egui)`; skill ref `rust-egui-desktop-development` → `rust-tauri-desktop-development`; egui snapshot tests removed |
| 2026-06-11 | TD-GUI-010 done: `UiDependencies` struct; `UiController::new(deps)`; bootstrap + demo `main.rs` updated |
| 2026-06-11 | TD-GUI-011 done: `AppViewState::last_error`, dismissible bottom banner, errors wired for profile/device/apply/command |
| 2026-06-11 | TD-GUI-012 done: `push_id(device_id)` / `push_id(profile_name)` in side panel combos; `device_ids` on `UiFrameSnapshot` |
| 2026-06-11 | TD-GUI-013 done: `retro_theme/` → `theme.rs`, `widgets.rs`, `paint.rs` + `mod.rs` re-exports; paint helpers extracted for physical button and voice scope |
