---
name: rust-tauri-desktop-development
description: Use when implementing, refactoring, reviewing, or debugging the Mech-Comm desktop UI built on Tauri v2 + React/Vite over a framework-agnostic Rust core. Covers the Rust-owns-state / frontend-polls-snapshots architecture, the IPC/serde boundary, command/state-transition design, background jobs, persistence, poll-cadence control, testing, and Tauri/React-specific performance issues.
---

# Rust Tauri Desktop Development

## Purpose

This skill guides development of the Mech-Comm desktop application: a Rust core
(`presentation_core`) driving a Tauri v2 webview whose UI is React + Vite
(`presentation_tauri`).

Use it to keep agent work aligned with the architectural constraints of this stack:

- Rust owns durable UI state; the webview is a thin polling view;
- a single state mutator (the event processor) to avoid double-apply races;
- cheap snapshot capture and a thin command layer;
- an explicit IPC/serde boundary between Rust and the frontend;
- non-blocking background work on worker threads;
- clean separation between domain logic, application use cases, and UI;
- testable state transitions and business logic without Node or a webview.

## When to use

Use this skill for tasks involving Mech-Comm desktop UI code on `tauri` (v2) +
React/Vite, especially when:

- adding screens, panels, modals, controls, or event-log/status widgets;
- adding or changing a `#[tauri::command]` handler or its `AppUiCommand` mapping;
- refactoring UI code that mixes the controller, view state, and domain logic;
- fixing UI freezes, high CPU usage, runaway polling, or sluggish interactions;
- adding background work such as model scanning, settings persistence, or apply jobs;
- adding persistence for settings, filters, device/profile selection, or layout;
- reviewing agent-generated Rust/Tauri/React code for maintainability and correctness;
- diagnosing ownership, borrowing, locking, or serde-boundary issues in the UI path.

## When not to use

Do not use this skill as the primary guide for:

- generic Rust backend/library development unrelated to the UI;
- egui, Slint, Iced, GTK, Qt, or other GUI frameworks (this app no longer uses egui);
- release packaging, installers, code signing, native OS integration, file
  associations, or cross-platform distribution.

For broad desktop concerns, use the generic `rust-desktop-applications` skill. If
both skills are relevant, use this skill for Tauri/React-specific UI architecture
and implementation decisions.

## Core mental model

Tauri here is **not** an immediate-mode loop and **not** a frontend that owns
business state. The split is deliberate:

- **Rust owns durable state.** `AppViewState` lives behind
  `Arc<RwLock<…>>` (`SharedViewState`). It is the single source of truth.
- **One mutator.** `spawn_event_processor` is the *only* place that applies
  pipeline events to the view state (`push_event` + `apply_event_to_stages`,
  then `execute_uc.execute`). There is no second receiver, which avoids
  double-apply races.
- **The frontend is a thin view that polls.** Each React poll tick calls
  `invoke('tick')` (housekeeping) then `invoke('get_snapshot')` and re-renders
  from the returned `UiSnapshotDto`. It holds no durable domain state.
- **User actions are fire-and-forget commands.** A button calls
  `invoke(<command>)`, which maps 1:1 to an `AppUiCommand` handled by
  `UiController`. The result is observed on the *next* snapshot; errors surface
  via `last_error`.

Prefer this mental model:

```text
Rust SharedViewState (Arc<RwLock<AppViewState>>)   ← single source of truth
    ↑ mutated only by spawn_event_processor (pipeline events)
    ↑ and by UiController::handle(AppUiCommand) (user commands)
    ↓
get_snapshot → UiSnapshotDto (one RwLock read, serde across IPC)
    ↓
React renders from the snapshot
    ↓
user action → invoke(<command>) → AppUiCommand → UiController
    ↓
result appears in the next snapshot
```

Avoid this mental model:

```text
React owns the durable app state
    ↓
Rust is a passive RPC endpoint with no source of truth
    ↓
two paths mutate the same state and race
```

## Architectural principles

### 1. Separate domain, application, and presentation; keep the GUI framework out of core

Layering follows `docs/RUST_ARCHITECTURE_DRAFT.md`:

```text
domain        Business entities, validation, command schemas, policies.
application   Use cases (Start/Stop/Execute/LoadProfile/Settings), ports, DTOs.
presentation_core    Framework-agnostic UI logic: UiController, AppViewState,
                     AppUiCommand, UiSnapshotDto, event log, model scan.
presentation_tauri   The only Tauri-aware crate: run(), AppState, #[tauri::command]s,
                     and the React/Vite frontend under ui/.
```

Rules (enforced by AGENTS.md):

- `presentation_core` must **not** import any GUI framework — no `tauri`. It is
  tested with `cargo test -p mech-comm-presentation-core`, no Node or webview.
- `presentation_tauri` is the only crate that may import `tauri`.
- Neither presentation crate may import `infrastructure`.
- `domain` and `application` must **not** import `cpal`, `vosk`, `windows`, or
  `tauri`.
- Presentation crates reach use cases through ports/DI, not by importing
  `application::use_cases` construction directly.

Good shape (real names):

```rust
pub struct UiController {
    deps: UiDependencies, // use cases, ports, Arc<SharedViewState>, apply_job…
}

pub struct AppViewState {
    status: PipelineStatus,
    stages: StageStates,
    metrics: PipelineMetrics,
    events: Vec<LoggedPipelineEvent>,
    settings_draft: AppConfig,
    last_error: Option<String>,
    // …
}
```

Avoid: putting GUI-framework or webview-specific types into `domain`,
`application`, or even `presentation_core`. Keep `tauri` types inside
`presentation_tauri`.

### 2. Keep the command layer thin and state transitions explicit

Tauri commands are thin wrappers; they compute server-side values (like
`now_secs`) and delegate to `UiController`. They must not contain business logic.

```rust
#[tauri::command]
pub fn change_profile(state: State<'_, AppState>, name: String) {
    state.controller.handle(AppUiCommand::ProfileChanged {
        name,
        now_secs: now_secs(),
        log_switch: true,
    });
}
```

Behavior lives in two testable places:

- `AppUiCommand` variants describe every user-driven transition.
- Pure transition functions in `app_ui_command.rs` (e.g.
  `apply_open_advanced_settings`, `apply_stop`, `apply_event_to_stages`,
  `sync_discard_draft_to_view`) mutate `AppViewState` without any IPC or framework
  dependency.

Rules:

- One `AppUiCommand` per user intent; register it in `run()`'s `invoke_handler`
  and add a 1:1 `#[tauri::command]` wrapper and an `api.ts` export.
- Keep transitions as pure `fn(&mut AppViewState, …)` so they are unit-testable.
- Do not scatter ad hoc `view.write()` mutations across command handlers; route
  them through `UiController::handle` and the pure transition functions.

### 3. Keep snapshot capture cheap and the command layer thin

`get_snapshot` runs on every poll tick (up to ~30 times/second). Treat it and
`tick()` as hot paths.

`get_snapshot` must be **one RwLock read** that builds a `UiSnapshotDto`:

```rust
pub fn snapshot_dto(&self) -> UiSnapshotDto {
    let mut dto = {
        let view = self.deps.view_state.read().unwrap();
        UiSnapshotDto::capture(&view)
    };
    dto.voice_input_enabled = self.deps.voice_input_enabled.load(Ordering::SeqCst);
    dto.apply_running = self.deps.apply_job.is_running();
    dto
}
```

Do not perform heavy or blocking work inside command handlers or snapshot capture:

- no blocking model loads or STT/audio FFI;
- no large filesystem scans (model discovery runs on a worker thread);
- no long-held write locks during capture;
- no per-poll re-allocation of large derived data that could be precomputed.

Move expensive work to background jobs (principle 6) and precompute display data
at push time (see `LoggedPipelineEvent`, which stores `formatted` + `category`
when the event is logged, so `get_snapshot` only clones strings).

Bad:

```rust
#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> UiSnapshotDto {
    let models = scan_model_suggestions(); // Bad: filesystem scan on the hot poll path.
    state.controller.snapshot_dto_with(models)
}
```

Better: scan on demand from its own command on a worker thread, and keep
`get_snapshot` to a single lock read.

### 4. Use the adaptive poll cadence intentionally

The frontend polls on an adaptive cadence (`store.ts`): fast while active, slow
when idle.

```ts
const FAST_MS = 33;  // ~30 fps while running or a modal is open
const IDLE_MS = 250; // ~4 fps when idle

function cadence(snap: UiSnapshot | null): number {
  if (!snap) return FAST_MS;
  const busy =
    statusIsRunning(snap.status) ||
    snap.advanced_settings_open ||
    snap.first_run_wizard_open;
  return busy ? FAST_MS : IDLE_MS;
}
```

Rules:

- Poll fast only when the UI is actually changing (pipeline running, modal open);
  fall back to the idle cadence otherwise.
- Do not hardcode a single high-frequency interval "to be safe" — idle polling at
  30 fps wastes CPU for a static console.
- If polling latency is genuinely insufficient for some event (e.g. you must push
  only the new log tail where `id > last_seen`), prefer a targeted
  `app_handle.emit` push over raising the global poll rate. Do not add such a push
  channel unless there is a concrete need; the poll loop is the default.

### 5. Use stable domain ids for React list keys

React reconciliation needs stable keys. Use durable domain ids from the snapshot,
not array indexes.

Good (real code — event log lines carry an `id`):

```tsx
{snap.events
  .filter((e) => matches(filter, e.category))
  .map((e) => (
    <div key={e.id} className={logLineClass(e.category, e.event.type)}>
      {e.formatted}
    </div>
  ))}
```

Avoid:

```tsx
{snap.events.map((e, idx) => (
  <div key={idx}>{e.formatted}</div> // Bad: index key, unstable across ring-buffer rotation.
))}
```

Rules:

- Prefer the DTO's domain id (`LogLineDto.id`, device `id`, profile name) as `key`.
- Never use array index as `key` for lists that filter, rotate, or reorder.
- `LogLineDto.id` comes from `AppViewState::push_event`'s monotonic `next_event_id`
  and survives the 1000-entry ring-buffer eviction.

### 6. Keep background work outside commands and the poll loop

For long-running work, use a worker thread with a poll-on-tick completion slot
(`BackgroundJob<T>` in `background_job.rs`):

- spawn the work via `try_spawn` (rejects a second spawn while running);
- the worker writes its result into the shared slot;
- the UI thread drains it via `poll_done()` from `tick()` (e.g.
  `UiController::poll_apply_job`), never blocking;
- the next snapshot reflects the result.

Real example — risky-settings apply runs off the command thread:

```rust
self.deps.apply_job.try_spawn({
    let settings = self.deps.settings.clone();
    move || settings.apply_risky_draft_sync(now).err().map(|e| e.to_string())
});
```

Model discovery (`model_scan.rs`) follows the same pattern: scanning `./models`
happens on a worker, throttled, never inside `get_snapshot`. Commands and the poll
loop submit/poll; workers never touch the webview directly.

### 7. The IPC/serde boundary replaces the egui draw boundary

The serialization boundary is where Rust state crosses into the webview. It is the
analogue of the old per-frame draw call: it must stay cheap, total, and stable.

Rules:

- Keep types that cross the boundary `serde`-friendly. `domain::AudioDevice` is
  intentionally serde-free to keep the domain pure, so `snapshot_dto.rs` mirrors it
  into `AudioDeviceDto`. Follow this pattern: add a DTO in `presentation_core`
  rather than deriving `Serialize` on a domain type.
- DTOs that cross the boundary: `UiSnapshotDto`, `MetricsDto`, `LogLineDto`,
  `AudioDeviceDto`. Reuse `application::dto` types (`AppConfig`, `PipelineEvent`,
  `ConfigSaveState`, `SttModelStatus`) that are already serde-friendly.
- `PipelineMetrics` keeps a private latency window; expose derived values
  (`avg_latency_ms()`) through `MetricsDto`, not the internal buffer.
- Keep the TypeScript `types.ts` mirror in sync with `UiSnapshotDto` and round-trip
  the DTO through serde in a test (`snapshot_json_round_trips`).

### 8. Modals hold a local editable draft committed on Apply/Complete

Editing risky/durable settings uses a draft buffer, not live mutation of active
config:

- `AppViewState` holds `advanced_settings_draft` / `first_run_draft`
  (`Option<AppConfig>`), edited only while that modal is open.
- The React modal edits a local draft and sends it back on commit:
  `invoke('apply_risky_settings', { draft })` or
  `invoke('complete_first_run', { draft })`.
- Cancel discards via `CancelAdvancedSettings` →
  `sync_discard_draft_to_view`; the active config is untouched until apply succeeds.
- Apply runs as a background job (principle 6); the snapshot's
  `config_save_state` and `apply_running` reflect progress.

Do not let a modal write directly into active `AppConfig`. Keep the
draft → validate → apply boundary explicit so a cancelled or failed edit cannot
corrupt live settings.

### 9. Treat persistence as a boundary owned by the application layer

Persist durable user/application state through the application layer
(`SettingsUseCase` / `ConfigRepository`, YAML), **not** Tauri:

- settings, device/profile selection, event-log filter, side-panel state,
  first-run-completed, UI preferences.

Persistence is debounced and ticked from `tick()`:

```rust
#[tauri::command]
pub fn tick(state: State<'_, AppState>) {
    state.controller.tick_settings_persist(now_secs()); // debounced persist
    state.controller.poll_apply_job();
    state.controller.refresh_metrics();
}
```

Do not persist transient runtime state: thread handles, channels, job slots,
in-flight progress, momentary selection. Tauri does **not** own durable app config
here — the YAML repository in the application layer does. Only
`config.example.yaml` is tracked in git; the user `config.yaml` is gitignored and
created on first save.

### 10. Handle errors visibly

Surface recoverable errors through the view state so they reach the snapshot and
the React `ErrorBanner`:

```rust
if let Err(e) = self.deps.settings.tick_persist(now_secs) {
    tracing::error!(error = %e, "settings persist tick failed");
    self.report_error(RecoverableError::PersistSettings(e.to_string()));
}
```

Rules:

- Map failures to `RecoverableError` and set `last_error`; the frontend renders it
  and offers `dismiss_last_error`.
- A failed command must leave state consistent (e.g. `change_profile` restores the
  previous selection on persist failure).
- Avoid `let _ =`, `unwrap`, and `expect` on user-triggered paths (the
  `event-processor` thread spawn `expect` at startup is the documented exception).
- Use `AppError`/`AppResult` from `domain::errors`; use `tracing` for logging.
- Command handlers return `()` or a DTO and should not panic the Tauri event loop.

### 11. Prefer testable non-UI logic

Do not try to test React layout or the webview. The Rust side is thin enough that
most correctness is verified with `cargo test -p mech-comm-presentation-core`.

Prioritize tests for:

- `AppUiCommand` handling and pure transitions in `app_ui_command.rs`;
- `UiController` methods (start/stop, device/profile change, apply job polling);
- `UiSnapshotDto::capture` correctness and serde round-trip;
- event-log formatting/filtering and ring-buffer rotation;
- background-job spawn/poll semantics;
- model-scan throttling and discovery heuristics.

Example (real shape):

```rust
#[test]
fn handle_stop_listening_sets_idle() {
    let view_state = Arc::new(RwLock::new(AppViewState::default()));
    view_state.write().unwrap().status = PipelineStatus::Running;
    let controller = test_controller(view_state.clone());

    controller.handle(AppUiCommand::StopListening);

    assert_eq!(view_state.read().unwrap().status, PipelineStatus::Idle);
}
```

## Implementation workflow

Before changing code:

1. Identify whether the task is domain logic, application use case, view state,
   a command/transition, the React view, persistence, or background work.
2. Confirm the layer: core logic in `presentation_core`; only Tauri wiring and the
   frontend in `presentation_tauri`.
3. Keep `tauri` out of `presentation_core`; keep `infrastructure` out of both.
4. For a new user action, add: `AppUiCommand` variant → `UiController::handle` arm
   (+ pure transition) → `#[tauri::command]` wrapper → `invoke_handler`
   registration in `run()` → `api.ts` export → React call. Update `types.ts` for
   any DTO change.
5. Check whether any operation can block `get_snapshot`/`tick`; if so, move it to a
   `BackgroundJob`.
6. Implement the smallest vertical slice and add tests for the Rust transition.
7. Run formatting, linting, and tests.

Recommended commands (run from the repository root):

```bash
# Core UI logic — no Node/webview needed:
cargo test -p mech-comm-presentation-core
cargo fmt --all
# CI parity (clippy with -D warnings currently fails on Linux for unrelated
# Windows-only keyboard code; see AGENTS.md):
cargo test --workspace

# presentation_tauri / bootstrap are excluded from the workspace — build via manifest:
npm --prefix crates/presentation_tauri/ui ci
npm --prefix crates/presentation_tauri/ui run build
cargo build --manifest-path crates/presentation_tauri/Cargo.toml
cargo fmt --manifest-path crates/presentation_tauri/Cargo.toml --all

# Run the app (frontend must be built first):
cargo app -- --fake          # or scripts/run.sh / scripts/run.ps1
```

If a change can affect command parsing, analyzers, profiles, command execution, or
their UI wiring, `tests/mw5_integration_v3.rs` is release-critical and must pass.

## Review checklist

When reviewing Mech-Comm Tauri/React code, flag these issues:

- [ ] `presentation_core` imports `tauri` (or any GUI framework).
- [ ] Either presentation crate imports `infrastructure`.
- [ ] `domain`/`application` import `cpal`, `vosk`, `windows`, or `tauri`.
- [ ] Blocking or filesystem/FFI work inside `get_snapshot`, `tick()`, or a command
      handler instead of a `BackgroundJob`.
- [ ] A second writer to `AppViewState` competing with `spawn_event_processor`.
- [ ] `get_snapshot` doing more than one RwLock read / holding a write lock.
- [ ] Business logic inside a `#[tauri::command]` rather than `UiController`/transitions.
- [ ] State transitions that bypass `AppUiCommand` and are not unit-testable.
- [ ] React list keys using array index instead of a stable domain id.
- [ ] Global high-frequency polling that ignores the adaptive cadence.
- [ ] A modal mutating active `AppConfig` instead of a local draft.
- [ ] Durable config persisted via Tauri instead of the application layer.
- [ ] Domain types given `Serialize` instead of a `*Dto` mirror in `presentation_core`.
- [ ] `types.ts` out of sync with `UiSnapshotDto`; no serde round-trip test.
- [ ] Errors hidden with `let _ =`, `unwrap`, or `expect` on user paths.
- [ ] A failed command leaving inconsistent state (e.g. selection not reverted).

## Common refactoring moves

### Add a new user action end-to-end

Define the command and transition in `presentation_core`:

```rust
// app_ui_command.rs
pub enum AppUiCommand {
    // …
    DismissLastError,
}

pub fn apply_dismiss_last_error(state: &mut AppViewState) {
    clear_last_error(state);
}

// controller.rs — UiController::handle
AppUiCommand::DismissLastError => {
    let mut s = self.deps.view_state.write().unwrap();
    apply_dismiss_last_error(&mut s);
}
```

Then wire the thin Tauri + React layer:

```rust
// commands.rs
#[tauri::command]
pub fn dismiss_last_error(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::DismissLastError);
}
```

```ts
// api.ts
export const dismissLastError = () => invoke<void>("dismiss_last_error");
```

Register `commands::dismiss_last_error` in `run()`'s `invoke_handler`.

### Move blocking work off the command path

Before:

```rust
#[tauri::command]
pub fn list_model_suggestions(state: State<'_, AppState>) -> ModelSuggestions {
    expensive_recursive_scan() // Bad: blocks the IPC thread on every call.
}
```

After: scan on a worker via `BackgroundJob`/`ModelScanCache`, poll completion from
`tick()`, and let the result reach the UI through the next snapshot or a cached
accessor.

### Convert hidden React state into a backend command

Before (React owns durable state — drifts from Rust):

```tsx
const [selectedProfile, setSelectedProfile] = useState("mw5"); // Bad: second source of truth.
```

After (Rust owns it; React reads the snapshot and fires a command):

```tsx
<select
  value={snap.selected_profile ?? ""}
  onChange={(e) => changeProfile(e.target.value)} // result appears next snapshot
/>
```

## Performance guidance

Start simple, but investigate when the app shows:

- high idle CPU (likely the poll loop running at the fast cadence while idle);
- jank when a modal opens (heavy work synchronously inside a command);
- slow `get_snapshot` (write-lock contention with the event processor, or large
  per-poll allocations);
- log lag or flicker (index keys instead of stable ids; re-rendering the whole
  list every poll);
- growing latency during long sessions (event ring buffer not bounded — it is
  capped at 1000, keep it so).

Possible fixes:

- ensure `cadence()` drops to the idle interval when nothing is happening;
- keep `get_snapshot` to a single read lock; precompute display strings at push
  time;
- move blocking work to `BackgroundJob` workers;
- use stable `key={e.id}` so React reconciles minimally;
- consider a targeted `app_handle.emit` of only the new log tail (`id > last_seen`)
  before raising the global poll rate;
- profile before large rewrites.

## Agent behavior rules

When using this skill, the agent should:

- inspect the existing module boundaries before proposing new structure;
- keep `presentation_core` free of `tauri`, and both presentation crates free of
  `infrastructure`;
- add new actions as `AppUiCommand` + pure transition first, then thin Tauri/React
  wrappers;
- keep `get_snapshot`/`tick` cheap and push heavy work to worker threads;
- add tests for non-UI behavior via `cargo test -p mech-comm-presentation-core`;
- keep `types.ts` in sync with the DTOs and round-trip them through serde;
- run the project's validation commands, including `mw5_integration_v3` when the
  command pipeline can be affected;
- explain any cadence, background-worker, persistence, or push-channel decision in
  the final summary.

The agent should not:

- give React durable domain state or make it a second mutator of `AppViewState`;
- add a second writer competing with `spawn_event_processor`;
- put business logic in `#[tauri::command]` handlers;
- block `get_snapshot`/`tick`/command handlers with FFI or filesystem work;
- add unconditional high-frequency polling or an emit push without a concrete need;
- persist durable config through Tauri instead of the application layer;
- convert the app to another GUI framework or reintroduce egui;
- hide errors to make compilation pass.

## Interaction with a generic Rust desktop skill

If a generic `rust-desktop-applications` skill is also available:

- Use `rust-tauri-desktop-development` for this app's Tauri/React architecture,
  state ownership, the IPC/serde boundary, command/transition design, poll cadence,
  background jobs, and UI performance.
- Use the generic desktop skill for packaging, release distribution, installers, OS
  integration, file associations, native menus, platform conventions, and framework
  comparison.
- If both are loaded, this skill has priority for Tauri/React-specific decisions in
  Mech-Comm.

## Expected outcome

Code produced under this skill should be:

- idiomatic Rust with `tauri` confined to `presentation_tauri`;
- responsive under normal desktop workloads with adaptive, not constant, polling;
- explicit about Rust-owned durable state vs the thin polling view;
- single-mutator safe (only `spawn_event_processor` and `UiController` touch
  `AppViewState`);
- cheap at the IPC boundary, with stable serde DTOs and a synced `types.ts`;
- robust around persistence, drafts, and background jobs;
- testable without Node or a webview;
- readable for future agents and human maintainers.

## References

These references explain the technical assumptions behind this skill:

- Tauri v2 documentation: https://v2.tauri.app/
- Tauri v2 commands (IPC): https://v2.tauri.app/develop/calling-rust/
- Tauri v2 calling the frontend (events/emit): https://v2.tauri.app/develop/calling-frontend/
- Tauri v2 state management: https://v2.tauri.app/develop/state-management/
- `@tauri-apps/api` (`invoke`, `event`): https://v2.tauri.app/reference/javascript/api/
- React documentation: https://react.dev/
- React list keys: https://react.dev/learn/rendering-lists#keeping-list-items-in-order-with-key
- Vite documentation: https://vite.dev/
- Mech-Comm architecture (Presentation слой): docs/RUST_ARCHITECTURE_DRAFT.md
- Agent Skills overview: https://agentskills.io/home
- Anthropic engineering article on Agent Skills and progressive disclosure: https://www.anthropic.com/engineering/equipping-agents-for-the-real-world-with-agent-skills
