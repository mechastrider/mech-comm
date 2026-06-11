# GUI Desktop Tech Debt Backlog

Tracked technical debt for `crates/presentation_desktop` and related bootstrap wiring.

**Source:** thermo-nuclear code quality review (2026-06-10), aligned with `rust-egui-desktop-development` and `rust-desktop-applications` skills.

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

## P0 — Structural (behavior-preserving)

### TD-GUI-001 — Decompose `app.rs` into UI modules

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** medium (mechanical refactor)
- **Depends on:** —
- **Blocks:** TD-GUI-007 (easier once modules exist)

**Problem:** `crates/presentation_desktop/src/app.rs` is ~1700 lines and holds the entire screen graph (title bar, panels, modals, helpers). Violates the 1k-line maintainability bar and `docs/RUST_ARCHITECTURE_DRAFT.md` expectation of a `ui/` tree.

**Goal:** Split into focused modules without behavior changes.

**Proposed layout:**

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

**Acceptance criteria:**

- [x] `app.rs` under ~200 lines (orchestration only).
- [x] No new public API surface unless required for module boundaries.
- [x] `cargo fmt --check`, `cargo test --workspace` pass.
- [x] `mw5_integration_v3` unchanged (no command-pipeline impact expected).
- [x] Visual behavior unchanged (manual smoke: `cargo run -p mech-comm-bootstrap -- --fake`).

**Skills:** `rust-egui-desktop-development`, `rust-skills`.

---

### TD-GUI-002 — Move preset orchestration out of presentation

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** medium
- **Depends on:** —
- **Blocks:** —

**Problem:** `UiController` imports `mech_comm_infrastructure::command` (`merge_schemas_with_system`, `merge_nodes_with_system`, `whole_command_phrases`). Presentation must not depend on infrastructure (Clean Architecture / `AGENTS.md`).

**Goal:** Preset load + STT grammar update lives in the application layer; `UiController` calls a single use-case/port method.

**Suggested approach:**

1. Add `LoadPresetUseCase` (or extend existing preset-related use case) in `application`.
2. Port accepts `PresetRepository`, preset buffers, and `SttEngine` mut access via injected dependencies.
3. Remove `mech_comm_infrastructure` from `presentation_desktop/Cargo.toml` if no other imports remain (demo `main.rs` may need bootstrap-style wiring or a thin test helper).

**Acceptance criteria:**

- [x] `presentation_desktop` has no `mech_comm_infrastructure` dependency.
- [x] `on_preset_changed` / `reload_selected_preset` delegate to application layer.
- [x] Preset switch + grammar update behavior unchanged.
- [x] `cargo test --workspace` pass; `mw5_integration_v3` pass.

**Skills:** `rust-skills`, architecture draft in `docs/RUST_ARCHITECTURE_DRAFT.md`.

---

### TD-GUI-003 — Local modal draft editing (stop per-frame `AppConfig` clone)

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P0
- **Effort:** small–medium
- **Depends on:** TD-GUI-001 (recommended; modals in separate files)
- **Blocks:** —

**Problem:** While Advanced Settings or First-run wizard is open, every frame clones `settings_draft` from `SharedViewState`, mutates locally, then writes back with another clone (`app.rs` advanced/first-run modals).

**Goal:** Draft edits stay in frame-local or controller-owned state until Apply / Finish / Cancel / Close.

**Acceptance criteria:**

- [x] No per-frame `settings_draft` clone/write in modal render paths.
- [x] Apply still calls `on_apply_risky_clicked` with correct draft snapshot.
- [x] Cancel/close restores draft from `SettingsUseCase` as today.
- [x] First-run Finish persists expected fields.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development`.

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

**Problem:** `ModelScanCache::suggestions` runs `scan_model_suggestions()` (filesystem walk) on the UI thread every 2s while a modal is open.

**Goal:** Scan on a worker thread; UI reads cached `JobStatus` / `ModelSuggestions`.

**Acceptance criteria:**

- [x] No `fs::read_dir` / recursive scan on UI thread during `App::update`.
- [x] Suggestions still refresh ~every 2s while modal active.
- [x] Unit tests for cache/state transitions (idle → running → done).
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development` (background work pattern).

---

### TD-GUI-005 — Single snapshot read per frame in `update()`

- **Status:** `done`
- **Started:** 2026-06-10
- **Completed:** 2026-06-10
- **Priority:** P1
- **Effort:** small–medium
- **Depends on:** TD-GUI-001 (recommended)
- **Blocks:** —

**Problem:** Panel functions acquire `state.read().unwrap()` many times per frame; event-processor writes contend on the same `RwLock`.

**Goal:** One read (or short-lived guard) at start of `update`, pass `&AppViewState` into panel functions; writes only on user interaction.

**Acceptance criteria:**

- [x] `update()` and panel entry points do not call `state.read()` more than once per frame (except intentional writes on interaction).
- [x] No functional regression in pipeline status, metrics, or event log.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development`.

---

### TD-GUI-006 — Event log rendering cache or virtualization

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P1
- **Effort:** medium
- **Depends on:** TD-GUI-001 (recommended)
- **Blocks:** —

**Problem:** Up to 1000 events × `format_event()` allocation every frame at ~30 FPS while pipeline is running.

**Goal:** Reduce per-frame work — e.g. preformatted lines in `push_event`, dirty flag, or virtualized scroll.

**Acceptance criteria:**

- [x] `format_event` not called for every visible line every frame while idle.
- [x] Filter toggles still work; copy-to-clipboard unchanged.
- [x] Tests for cache invalidation on new events / filter change.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development`.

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

**Acceptance criteria:**

- [x] Command enum covers start/stop, preset change, modal open/close, apply/discard, filter persist, side-panel persist.
- [x] At least 5 unit tests for non-egui transitions.
- [x] Existing UI behavior unchanged.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development`, `rust-skills`.

---

### TD-GUI-008 — Unit tests for controller and view-state logic

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P2
- **Effort:** small–medium
- **Depends on:** TD-GUI-007 (recommended, not strict)
- **Blocks:** —

**Problem:** `controller.rs` and `app.rs` helpers (`apply_event_to_stages`, `format_event`, `poll_apply_job`) have no tests.

**Goal:** Targeted tests with noop/mock dependencies.

**Minimum test list:**

- [x] `apply_event_to_stages` — stage transitions per event type
- [x] `poll_apply_job` — success / failure updates `config_save_state`
- [x] `format_event` / `EventFilter::matches` edge cases
- [x] `push_event` duplicate partial (already covered; keep green)

**Acceptance criteria:**

- [x] New tests in `presentation_desktop` (no egui harness required).
- [x] `cargo test -p mech-comm-presentation-desktop` pass.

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

**Problem:** `docs/RUST_ARCHITECTURE_DRAFT.md` references `app_state.rs` and `ui/` under presentation_desktop; actual code uses `app_view_state.rs` and monolithic `app.rs`.

**Goal:** Update Russian architecture doc to match post-refactor structure (after TD-GUI-001).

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

**Problem:** `UiController::new` has 12 parameters and `#[allow(clippy::too_many_arguments)]`.

**Goal:** Single `UiDependencies` (or builder) struct; bootstrap and demo `main.rs` updated.

**Acceptance criteria:**

- [x] No `too_many_arguments` allow on constructor.
- [x] Bootstrap and `mech-comm-ui` binary compile and run with `--fake`.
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

**Problem:** Many failures only `tracing::error` (device change, preset load, manual execute).

**Goal:** Last recoverable error visible in status bar or a dismissible banner (`AppViewState::last_error`).

**Acceptance criteria:**

- [x] User-visible message for preset load failure, device set failure, apply failure (some already via `ConfigSaveState`).
- [x] No new panics; errors clear on successful action or dismiss.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development` (error visibility).

---

### TD-GUI-012 — Stable `push_id` for device and preset lists

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small
- **Depends on:** TD-GUI-001 (side panel module)
- **Blocks:** —

**Problem:** Combo rows use index-based `selectable_label`; unstable if device list order changes.

**Goal:** `ui.push_id(device_id, …)` / `push_id(preset_name, …)` for list rows.

**Acceptance criteria:**

- [x] Device and preset combo rows use stable domain ids.
- [x] Selection behavior unchanged when list refreshes.
- [x] `cargo test --workspace` pass.

**Skills:** `rust-egui-desktop-development`.

---

### TD-GUI-013 — Split `retro_theme.rs` into theme / widgets / paint

- **Status:** `done`
- **Started:** 2026-06-11
- **Completed:** 2026-06-11
- **Priority:** P3
- **Effort:** small (mechanical)
- **Depends on:** TD-GUI-001 (optional ordering)
- **Blocks:** —

**Problem:** `retro_theme.rs` ~700 lines mixing colors, widgets, and custom painting.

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
| 2026-06-10 | TD-GUI-002 done: `LoadPresetUseCase` + `PresetComposition` port; removed infrastructure dep from presentation |
| 2026-06-10 | TD-GUI-003 done: modal-owned drafts (`advanced_settings_draft`, `first_run_draft`) with take/put; `on_apply_risky_clicked(draft)` |
| 2026-06-10 | TD-GUI-004 done: `ModelScanCache` background worker (`ModelScanStatus` idle/running/done), `tick`/`poll` API |
| 2026-06-10 | TD-GUI-005 done: `UiFrameSnapshot::capture` (one read, no lock during render); filter persist via `apply_event_filter_change` |
| 2026-06-11 | TD-GUI-006 done: `LoggedPipelineEvent` preformats at `push_event`; `FilteredEventLogCache` for copy; `event_log` module |
| 2026-06-11 | TD-GUI-007 done: `AppUiCommand` + `UiController::handle`; pure transitions in `app_ui_command.rs`; UI call sites routed through handle |
| 2026-06-11 | TD-GUI-008 done: unit tests for `apply_event_to_stages`, `poll_apply_job`, `format_pipeline_event`, `EventFilter::matches`; `test_controller_with_apply_job` helper |
| 2026-06-11 | TD-GUI-009 done: `RUST_ARCHITECTURE_DRAFT.md` — актуальное дерево `presentation_desktop`, раздел Presentation с правилами зависимостей |
| 2026-06-11 | TD-GUI-009 follow-up: синхронизированы деревья application/infrastructure/bootstrap; уточнены правила UI-only I/O; egui skill → `app_view_state` |
| 2026-06-11 | TD-GUI-010 done: `UiDependencies` struct; `UiController::new(deps)`; bootstrap + demo `main.rs` updated |
| 2026-06-11 | TD-GUI-011 done: `AppViewState::last_error`, dismissible bottom banner, errors wired for preset/device/apply/command |
| 2026-06-11 | TD-GUI-012 done: `push_id(device_id)` / `push_id(preset_name)` in side panel combos; `device_ids` on `UiFrameSnapshot` |
| 2026-06-11 | TD-GUI-013 done: `retro_theme/` → `theme.rs`, `widgets.rs`, `paint.rs` + `mod.rs` re-exports; paint helpers extracted for physical button and voice scope |
