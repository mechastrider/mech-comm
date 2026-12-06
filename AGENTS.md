# AGENTS.md

Guidelines for AI agents (Cursor, Claude Code, and others) working in this repository.
Keep this file short and practical.

## Project Context

**Mech-Comm** is voice control for games: real-time STT, command analysis,
and keyboard emulation (Windows). The **active codebase is Rust**, with the desktop GUI on
**Tauri v2 + React** (`crates/presentation_tauri`); framework-agnostic UI logic lives in
`crates/presentation_core`. The Rust workspace is in the **repository root**
(`Cargo.toml`, `crates/`, `tests/`).

Architecture and stack:

- [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md) - layers and dependencies.
- [`docs/RUST_RECOMMENDATIONS.md`](docs/RUST_RECOMMENDATIONS.md) - technology choices.
- [`docs/README.md`](docs/README.md) - documentation index (STT, tests, research).

## Repository Structure

```text
mech-comm/
├── Cargo.toml, Cargo.lock   # workspace + integration tests
├── crates/                  # domain, application, infrastructure, presentation_core, presentation_tauri, bootstrap
├── tests/
├── profiles/                 # JSON profiles (*.default.json tracked in git)
├── docs/
├── scripts/
├── .agents/
├── LICENSE, README.md
└── AGENTS.md
```

## Language Policy

- Keep **agent instructions and skills in English** (`AGENTS.md`, `.agents/skills/**/SKILL.md`, related instruction files).
- Keep **project documentation in Russian** (`docs/**`), unless a file is explicitly intended for another language.
- Reply to users in the language they use; keep crate names, API names, and core technical terms in English when needed.

## General Rules

- Do not change `git config`, do not amend already pushed commits, and do not force-push.
- Avoid adding dependencies unless clearly necessary; if added, use stable crates from crates.io.
- Avoid narrative comments in code. Comments should explain only non-trivial "why".
- Never commit secrets, `.env`, or keys.
- Create PRs/branches only when explicitly requested by the user (unless stated otherwise).
- For changes players or OBS operators will notice, update the Russian `[Unreleased]` section of `CHANGELOG.md` in the same PR. Follow the `changelog` skill.

## Agent Workflows

Managed skills live in `.agents/skills/`; read the relevant skill before acting.

| Skill | Use when |
|-------|----------|
| `changelog` | Recording user-visible changes and preparing versioned release notes |
| `release-announce` | Drafting Russian social posts about a release |
| `work-intake` | Research-first entry point for an idea, symptom, question, or underspecified request |
| `codex-orchestration` | Opt-in Codex-native workflow with Sol design/review, broad Terra slices, desktop QA, and OpenSpec closeout |
| `change-orchestration` | Opt-in Codex/Claude + Cursor workflow with broad Composer slices, desktop QA, fresh review, and closeout |
| `task-delegation` | Herdr-first Cursor delegation with executor-script recovery |
| `openspec-propose` | Create an apply-ready change using the configured schema |
| `openspec-apply-change` | Implement an existing OpenSpec change |

Cursor also installs the opt-in `/cursor-orchestration` route. Do not run two
outer orchestrators as concurrent writers.

## OpenSpec Workflow

Use OpenSpec for non-trivial behavior changes. The project default is
`desktop-change`, covering UI, platform integration, persistence, distribution,
QA, and tasks. Use OpenSpec's built-in `spec-driven` schema explicitly for a
bounded change that does not need the full profile. Other full profiles are not
vendored by default.

```bash
openspec new change "<name>"                         # desktop-change default
openspec new change "<name>" --schema spec-driven    # lightweight override
openspec status --change "<name>" --json
openspec validate "<name>"
```

OpenSpec behavior comes from the universal `.agents` skills and CLI; do not add
a second provider-specific OpenSpec workflow.

## Rust Work

### Where To Write Code

- All application Rust code goes into `crates/*` and top-level `tests/`.
- Layering: see `docs/RUST_ARCHITECTURE_DRAFT.md` -
  `domain <- application <- infrastructure, presentation_core, presentation_tauri`.
- **Forbidden:** importing `cpal`, `vosk`, `windows`, or `tauri` into `domain` or `application`;
  importing `application::use_cases` directly from the presentation crates (use ports/DI only).
- `presentation_core` holds framework-agnostic UI logic (controller, view state, event log)
  and must not depend on any GUI framework; `presentation_tauri` is the Tauri/React shell.

### Configuration (`config.yaml`)

- Only **`config.example.yaml`** is tracked in git; root-level user **`config.yaml`** must not be committed (see `.gitignore`).
- Defaults live in code (`AppConfig::default()`); YAML is an override; the file is created on first save from UI.

### Style And Quality

Before finishing Rust changes:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

(run from the **repository root**.)

Critical test requirement:
- `tests/mw5_integration_v3.rs` is a release-critical integration suite for command analysis/execution behavior.
- After completing any changes that can affect command parsing, analyzers, profiles, command execution, or related UI wiring, `mw5_integration_v3` must pass.
- Treat failing `mw5_integration_v3` as a blocker for task completion.

### Optional Cargo Features

See `infrastructure/Cargo.toml`. By default, heavy FFI is disabled:
**`cargo test`** and **`cargo clippy`** must pass without features.
For Vosk manually: `cargo test -p mech-comm-infrastructure --features vosk`.

### Other Rules

- Use `AppError` / `AppResult` from `domain::errors`; use `tracing` for logging.
- Keep `unsafe` minimal and isolated around WinAPI keyboard handling.
- Put integration tests in `tests/`; mark heavy scenarios with `#[ignore]`.

### Command Pipeline Testing Principle

- Critical quality loop: `STT text output -> command analysis/gating -> executed commands`.
- STT is tested separately as a complex integration component.
- `CommandExecutor` is covered mostly by unit tests.
- For regressions and problematic cases, prioritize integration tests in this format:
  input is recognized text, output is actually executed commands (or expected block).
- `execution_gate` is mandatory in this integration coverage; allow/block logic must remain inside the tested loop.

### Keyboard (Windows)

- Use `SendInput`; scan codes by default; extended keys use `E0`.
- Implementations must be swappable with `NoopKeyboardController` in tests.

## Git

- Use meaningful commits; keep subject line within ~72 characters; run `git status` before commit.
- Do not include local artifacts in commits (`target/`, `config.yaml`, `models/`).

## Blockers

- If clippy/fmt/tests fail, do not bypass with `#[allow]` without alignment; show command output.
- If WinAPI/models are unavailable, use `#[ignore]` and clearly mention it in your response.
- If behavior is unclear, ask the user or verify against `docs/` and tests; do not invent behavior.

## Quick Links

- Documentation: [`docs/README.md`](docs/README.md)
- Architecture: [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md)

## Cursor Cloud specific instructions

Linux cloud VMs need one-time system packages (see `.github/workflows/ci.yml` plus `libssl-dev`, `pkg-config`, `libxkbcommon-x11-0`). These are not installed by the update script.

**Linking:** ONNX Runtime (`ort`) links against `libstdc++`. If linking fails with `unable to find library -lstdc++`, export before build/test/run:

```bash
export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"
```

**Lint:** CI runs `cargo fmt --check` and `cargo test --workspace` only. `cargo clippy --workspace --all-targets -- -D warnings` currently fails on Linux because Windows-only keyboard code in `infrastructure` is compiled but unused; use the CI commands above on Linux unless that is fixed.

**Workspace scope:** `presentation_tauri` and `bootstrap` are **excluded** from the workspace
(they need Node + webkit2gtk and embed a built frontend), so `cargo test --workspace`,
`cargo fmt --all`, and `cargo clippy --workspace` do **not** cover them. Run/format/build them
explicitly via `--manifest-path` (see the `desktop-app` CI job).

**Desktop app (Tauri + React).** Linux needs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
`libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev` plus Node 22. The frontend lives in
`crates/presentation_tauri/ui` (build it first: `npm --prefix crates/presentation_tauri/ui ci`
then `npm --prefix crates/presentation_tauri/ui run build` — `generate_context!` embeds `ui/dist`).

- Dev loop (auto-builds the frontend): from `crates/presentation_tauri`, `cargo tauri dev`.
- Frontend-only demo with noop adapters (no models/mic), `DISPLAY` set: run a Vite dev server
  (`npm --prefix crates/presentation_tauri/ui run dev`) and
  `cargo run --manifest-path crates/presentation_tauri/Cargo.toml --bin mech-comm-tauri`.
- Production binary (real adapters, `--fake` for noop): build the frontend, then
  `cargo run --manifest-path crates/bootstrap/Cargo.toml -- --fake`.
- One-shot helpers that build the frontend and run the release binary:
  `scripts/run.ps1` / `scripts/run.sh` (e.g. `./scripts/run.ps1 --features sherpa -- --config config.yaml`).
  `cargo app -- <args>` is an alias for `cargo run --release --manifest-path crates/bootstrap/Cargo.toml`
  (build the frontend first). Excluded-crate builds land under `crates/bootstrap/target`.

**Background GUI:** use tmux (`tmux -f /exec-daemon/tmux.portal.conf`) for long-running `mech-comm` processes.

**Full voice pipeline:** requires downloaded models under `./models/` and optional Cargo features (`vosk`, `sherpa`, `whisper`); see `README.md` and `config.example.yaml`. Real keyboard output needs Windows.

<!-- agentmem:closeout:start -->
This repository is registered in agentmem as `mechastrider/mech-comm`.
Run `@closeout for mechastrider/mech-comm` after non-trivial work (skill: `.agents/skills/closeout/SKILL.md`).
Consult `.agents/skills/agent-memory-usage/SKILL.md` for MCP usage.
<!-- agentmem:closeout:end -->
