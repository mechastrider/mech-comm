---
name: rust-egui-desktop-development
description: Use when implementing, refactoring, reviewing, or debugging Rust desktop UI code that uses egui or eframe. Covers immediate-mode UI architecture, app/view state separation, repaint control, background jobs, persistence, layout hygiene, testing, and egui-specific performance issues.
---

# Rust egui Desktop Development

## Purpose

This skill guides development of native desktop applications written in Rust with `egui` / `eframe`.

Use it to keep agent work aligned with the architectural constraints of egui:

- immediate-mode UI;
- cheap per-frame rendering;
- explicit application state;
- careful repaint scheduling;
- non-blocking background work;
- clean separation between domain logic and UI code;
- testable state transitions and business logic.

## When to use

Use this skill for tasks involving Rust desktop UI code based on `egui` or `eframe`, especially when:

- implementing new screens, panels, windows, widgets, dialogs, menus, toolbars, or sidebars;
- refactoring UI code that mixes rendering, app state, and domain logic;
- fixing UI freezes, high CPU usage, repaint loops, or sluggish interactions;
- adding background work such as file scanning, indexing, network calls, parsing, image processing, or database operations;
- adding persistence for settings, filters, recent files, window layout, UI preferences, or app configuration;
- reviewing agent-generated Rust/egui code for maintainability and correctness;
- diagnosing ownership, borrowing, cloning, state synchronization, or lifetime issues in egui UI code.

## When not to use

Do not use this skill as the primary guide for:

- generic Rust backend/library development unrelated to UI;
- Tauri, Slint, Iced, GTK, Qt, or web UI work unless egui is also involved;
- release packaging, installers, code signing, native OS integration, file associations, or cross-platform distribution.

For broad desktop concerns, use a generic Rust desktop/application packaging skill. If both skills are relevant, use this skill for egui-specific UI architecture and implementation decisions.

## Core mental model

egui is an immediate-mode GUI library.

The UI is rebuilt from application state every frame. Widgets are not long-lived objects that own their own durable state in the same way as retained-mode UI frameworks. The application must keep durable state explicitly, and UI functions should render and mutate that state in a predictable way.

Prefer this mental model:

```text
current app state
    ↓
draw UI for this frame
    ↓
collect user interactions
    ↓
mutate app state
    ↓
next frame renders from updated state
```

Avoid this mental model:

```text
create widget tree once
    ↓
store business state inside widgets
    ↓
expect callbacks/components to own application behavior
```

## Architectural principles

### 1. Separate domain, app state, and UI

Use at least three conceptual layers:

```text
domain/
  Business entities, validation, calculations, commands, policies.

app/
  Application state, selected entities, filters, job state, persistence DTOs.

ui/
  egui panels, windows, widgets, layout, interaction handling.
```

Rules:

- Domain code must not depend on `egui`, `eframe`, or UI-specific types.
- UI code may call app/domain services, but should not embed complex business logic.
- App state should be ordinary Rust data that can be tested without launching a GUI.
- View state should be explicit and separated from durable domain entities.
- Keep egui types near the UI boundary.

Good shape:

```rust
pub struct MyApp {
    state: AppState,
    jobs: JobController,
}

pub struct AppState {
    selected_project: Option<ProjectId>,
    filter: ProjectFilter,
    settings: UserSettings,
    ui: UiState,
}

pub struct UiState {
    show_settings_window: bool,
    selected_tab: MainTab,
}
```

Avoid:

```rust
// Bad: domain model now depends on egui.
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub color: egui::Color32,
}
```

Prefer:

```rust
pub struct Project {
    pub id: ProjectId,
    pub name: String,
}

pub struct ProjectViewStyle {
    pub project_id: ProjectId,
    pub color: egui::Color32,
}
```

### 2. Keep UI functions small and composable

Prefer UI functions with one clear layout responsibility.

```rust
fn show_sidebar(ui: &mut egui::Ui, state: &mut AppState) {
    // navigation and filters
}

fn show_main_panel(ui: &mut egui::Ui, state: &mut AppState) {
    // main content area
}

fn show_settings_window(ctx: &egui::Context, state: &mut AppState) {
    // modal/window rendering
}
```

Rules:

- Avoid one giant `update` function.
- Avoid deeply nested closures over large mutable state.
- Extract reusable widgets when interaction logic repeats.
- Keep widget functions easy to scan top-to-bottom.
- Prefer explicit state mutation over hidden side effects.

### 3. Keep each frame cheap

`eframe::App::update` can run many times per second. Treat it as a hot path.

Do not perform heavy or blocking work inside UI rendering code:

- no blocking network calls;
- no large filesystem scans;
- no long database queries;
- no expensive parsing/indexing;
- no image decoding for large assets;
- no repeated sorting/filtering of large collections unless cached;
- no repeated large allocations in every frame.

Move expensive work to background tasks or cache derived values.

Bad:

```rust
fn show_files(ui: &mut egui::Ui, state: &mut AppState) {
    let files = std::fs::read_dir(&state.current_dir).unwrap();
    for file in files {
        ui.label(file.unwrap().path().display().to_string());
    }
}
```

Better:

```rust
fn show_files(ui: &mut egui::Ui, state: &mut AppState) {
    match &state.file_scan {
        FileScanState::Idle => {
            if ui.button("Scan files").clicked() {
                state.commands.push(AppCommand::StartFileScan);
            }
        }
        FileScanState::Running => {
            ui.spinner();
            ui.label("Scanning files...");
        }
        FileScanState::Done(files) => {
            for file in files {
                ui.label(file.display_name());
            }
        }
        FileScanState::Failed(error) => {
            ui.colored_label(egui::Color32::RED, error);
        }
    }
}
```

### 4. Use repaint intentionally

Do not call `ctx.request_repaint()` unconditionally unless the UI truly needs continuous animation or real-time updates.

Use:

- `ctx.request_repaint()` when new data has arrived and the UI must refresh immediately;
- `ctx.request_repaint_after(duration)` for timers, clocks, polling, progress updates, and periodic refresh;
- no explicit repaint request when normal input-driven repainting is enough.

Bad:

```rust
fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
    self.show_ui(ctx);
    ctx.request_repaint(); // Bad unless deliberate continuous animation.
}
```

Better:

```rust
fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
    self.drain_worker_messages();

    if self.jobs.has_running_jobs() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    self.show_ui(ctx);
}
```

### 5. Use stable ids for dynamic UI

When rendering dynamic lists, grids, collapsible sections, drag/drop targets, or custom widgets, use stable domain identifiers.

Bad:

```rust
for (idx, item) in items.iter().enumerate() {
    ui.push_id(idx, |ui| {
        ui.label(&item.name);
    });
}
```

Better:

```rust
for item in items {
    ui.push_id(item.id, |ui| {
        ui.label(&item.name);
    });
}
```

Rules:

- Prefer domain ids over array indexes.
- Avoid unstable ids for reorderable lists.
- Be explicit with `push_id` when repeated widgets can collide.
- Keep UI memory identity stable across filtering, sorting, and reordering.

### 6. Keep background work outside rendering

For long-running work:

- spawn a worker thread, task, or runtime outside UI rendering;
- send commands from UI to the worker;
- send results back to app state through channels;
- store job status explicitly;
- request repaint when new results arrive;
- render progress/errors from app state.

Recommended state shape:

```rust
pub enum JobStatus<T> {
    Idle,
    Running {
        started_at: std::time::Instant,
        progress: Option<f32>,
    },
    Done(T),
    Failed(String),
}
```

Recommended message shape:

```rust
pub enum AppCommand {
    StartIndexing { root: PathBuf },
    CancelCurrentJob,
}

pub enum WorkerMessage {
    Progress { job_id: JobId, progress: f32 },
    Finished { job_id: JobId, result: IndexResult },
    Failed { job_id: JobId, error: String },
}
```

UI should submit commands and render status. Workers should not directly mutate egui widgets.

### 7. Make state transitions explicit

For non-trivial UI behavior, prefer explicit events/commands over ad hoc mutation scattered through layout code.

Example:

```rust
pub enum AppEvent {
    ProjectSelected(ProjectId),
    FilterChanged(ProjectFilter),
    SettingsSaved(UserSettings),
    FileDropped(PathBuf),
}
```

Then handle transitions in one place:

```rust
impl AppState {
    pub fn apply_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::ProjectSelected(id) => {
                self.selected_project = Some(id);
            }
            AppEvent::FilterChanged(filter) => {
                self.filter = filter;
                self.cached_view.invalidate();
            }
            AppEvent::SettingsSaved(settings) => {
                self.settings = settings;
            }
            AppEvent::FileDropped(path) => {
                self.pending_imports.push(path);
            }
        }
    }
}
```

This makes behavior testable without egui.

### 8. Cache derived data deliberately

If UI needs filtered/sorted/grouped/projected data, avoid recomputing it every frame for large collections.

Use a cache when:

- the source collection is large;
- filtering/sorting is non-trivial;
- the result is needed in many UI functions;
- the operation allocates heavily.

Example shape:

```rust
pub struct CachedView<T> {
    version: u64,
    items: Vec<T>,
}

impl<T> CachedView<T> {
    pub fn invalidate(&mut self) {
        self.version += 1;
    }
}
```

Do not over-engineer caching for small lists or cheap operations. Prefer simple code until there is a real hot path.

### 9. Treat persistence as a boundary

Persist durable user/application state:

- settings;
- recent files or recent projects;
- window layout and UI preferences;
- filters and selected workspace;
- theme preferences;
- custom shortcuts or app configuration.

Do not persist transient runtime state:

- thread handles;
- channels;
- cancellation tokens;
- network connections;
- cached derived views;
- current progress of temporary jobs;
- temporary selection state that should not survive restart.

Use `eframe::Storage` / `App::save` for lightweight eframe app persistence. For larger application data, define explicit storage modules and DTOs.

Recommended split:

```text
settings.rs (или SettingsUseCase в application)
  UserSettings
  SettingsDto
  load_settings()
  save_settings()

app_view_state.rs
  AppViewState
  SharedViewState
  UiFrameSnapshot
```

### 10. Handle errors visibly

Do not hide errors in UI code.

Avoid:

```rust
let _ = save_settings(&self.settings);
```

Avoid `unwrap()` and `expect()` in user-triggered UI paths unless failure is genuinely impossible and documented.

Prefer:

```rust
if let Err(error) = save_settings(&self.settings) {
    self.state.last_error = Some(format!("Failed to save settings: {error}"));
}
```

Rules:

- Surface recoverable errors to the user.
- Add context to I/O, parsing, persistence, and network errors.
- Use `thiserror` for typed domain errors.
- Use `anyhow` for application orchestration where exact error matching is not needed.
- Keep panic paths out of normal UI interaction.

### 11. Prefer testable non-UI logic

Do not try to unit test every egui layout detail.

Prioritize tests for:

- domain logic;
- validation;
- state transitions;
- event/command handling;
- persistence serialization/deserialization;
- filtering/sorting/searching;
- background worker logic;
- error mapping;
- cache invalidation rules.

UI code should be thin enough that most correctness is tested outside egui.

Example:

```rust
#[test]
fn selecting_project_updates_selected_project() {
    let mut state = AppState::default();
    let id = ProjectId::new("demo");

    state.apply_event(AppEvent::ProjectSelected(id.clone()));

    assert_eq!(state.selected_project, Some(id));
}
```

## Implementation workflow

Before changing code:

1. Identify whether the task is primarily domain logic, app state, UI layout, persistence, or background work.
2. Inspect existing module boundaries before adding new dependencies.
3. Keep `egui` and `eframe` imports out of domain modules.
4. Check whether the feature needs persistent state or only runtime view state.
5. Check whether any operation can block the UI frame.
6. Implement the smallest vertical slice.
7. Add or update tests for state/domain behavior.
8. Run formatting, linting, type checking, and tests.

Recommended commands:

```bash
cargo fmt
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo check --all-targets --all-features
```

If the app has platform-specific features, also run the relevant feature combinations used by the project.

## Review checklist

When reviewing Rust + egui code, flag these issues:

- [ ] Blocking work inside `App::update` or UI rendering functions.
- [ ] Unconditional `ctx.request_repaint()` without a clear animation/realtime reason.
- [ ] Domain modules importing `egui` or `eframe`.
- [ ] Domain entities polluted with view-only state.
- [ ] Persistent storage includes transient runtime resources.
- [ ] Dynamic lists use indexes instead of stable ids.
- [ ] Large UI functions with deeply nested closures.
- [ ] Repeated heavy sorting/filtering/allocation in hot UI paths.
- [ ] Background workers directly mutate UI instead of sending messages.
- [ ] Errors are hidden with `let _ =`, `unwrap`, or `expect`.
- [ ] Important state transitions are not testable without egui.
- [ ] Cache invalidation is implicit or missing.
- [ ] User-visible errors lack context.

## Common refactoring moves

### Extract UI panels

Before:

```rust
fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
    egui::SidePanel::left("sidebar").show(ctx, |ui| {
        // 200 lines
    });

    egui::CentralPanel::default().show(ctx, |ui| {
        // 300 lines
    });
}
```

After:

```rust
fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
    egui::SidePanel::left("sidebar").show(ctx, |ui| {
        show_sidebar(ui, &mut self.state);
    });

    egui::CentralPanel::default().show(ctx, |ui| {
        show_main_panel(ui, &mut self.state);
    });
}
```

### Move business logic out of widgets

Before:

```rust
if ui.button("Apply discount").clicked() {
    order.total = order.items.iter().map(|item| item.price).sum::<Money>() * 0.9;
}
```

After:

```rust
if ui.button("Apply discount").clicked() {
    match self.order_service.apply_discount(order.id, Discount::percent(10)) {
        Ok(updated) => self.state.order = updated,
        Err(error) => self.state.last_error = Some(error.to_string()),
    }
}
```

### Convert hidden UI behavior into events

Before:

```rust
if ui.selectable_label(is_selected, &project.name).clicked() {
    self.state.selected_project = Some(project.id);
    self.state.details_panel_open = true;
    self.state.filter.clear_temp();
}
```

After:

```rust
if ui.selectable_label(is_selected, &project.name).clicked() {
    self.state.apply_event(AppEvent::ProjectSelected(project.id));
}
```

## Performance guidance

Start simple, but investigate when the app shows:

- high idle CPU usage;
- constant repainting while idle;
- lag when opening panels or lists;
- slow filtering/searching;
- slow startup;
- memory growth during normal UI interactions;
- repeated image/texture loading.

Possible fixes:

- remove unnecessary `request_repaint`;
- use `request_repaint_after` for periodic updates;
- move blocking work off the UI thread;
- cache filtered/sorted views;
- avoid cloning large collections every frame;
- use stable texture handles rather than reloading images;
- virtualize or paginate very large lists where appropriate;
- profile before large rewrites.

## Agent behavior rules

When using this skill, the agent should:

- inspect the existing project structure before proposing a new architecture;
- preserve project conventions unless they clearly conflict with egui constraints;
- prefer small, reviewable changes;
- avoid broad rewrites without evidence;
- keep domain logic independent from egui;
- add tests for non-UI behavior where practical;
- run the project’s existing validation commands;
- explain any repaint, background worker, or persistence decisions in the final summary.

The agent should not:

- introduce a new async runtime or actor framework without a concrete need;
- convert the app to another GUI framework;
- hide errors to make compilation pass;
- add global mutable state for UI convenience;
- add unconditional repaint loops;
- over-abstract simple UI code prematurely.

## Interaction with a generic Rust desktop skill

If a generic `rust-desktop-applications` skill is also available:

- Use `rust-egui-desktop-development` for egui/eframe implementation, UI architecture, state handling, repainting, background jobs, and UI performance.
- Use the generic desktop skill for packaging, release distribution, installers, OS integration, file associations, native menus, platform conventions, and framework comparison.
- If both are loaded, this skill has priority for egui-specific decisions.

## Expected outcome

Code produced under this skill should be:

- idiomatic Rust;
- responsive under normal desktop workloads;
- explicit about durable state vs runtime view state;
- conservative with repainting;
- robust around persistence and background tasks;
- testable outside egui where possible;
- readable for future agents and human maintainers.

## References

These references explain the technical assumptions behind this skill:

- egui crate documentation: https://docs.rs/egui/latest/egui/
- eframe crate documentation: https://docs.rs/eframe/latest/eframe/
- eframe `App` trait: https://docs.rs/eframe/latest/eframe/trait.App.html
- egui `Context` repaint APIs: https://docs.rs/egui/latest/egui/struct.Context.html
- eframe `Storage` trait: https://docs.rs/eframe/latest/eframe/trait.Storage.html
- Agent Skills overview: https://agentskills.io/home
- Anthropic engineering article on Agent Skills and progressive disclosure: https://www.anthropic.com/engineering/equipping-agents-for-the-real-world-with-agent-skills
