---
name: gui-tech-debt-backlog
description: Pick and execute the next GUI desktop tech-debt item from .agents/tech-debt/gui-desktop-backlog.md. Use when working through presentation_desktop refactoring, egui architecture cleanup, or when the user asks for the next tech-debt task.
---

# GUI Tech Debt Backlog

## Purpose

Drive incremental, reviewable improvements to `crates/presentation_desktop` using the tracked backlog in [`.agents/tech-debt/gui-desktop-backlog.md`](../../tech-debt/gui-desktop-backlog.md).

Each session should complete **one backlog item** end-to-end (implement, test, update backlog status) unless the user explicitly asks for a broader scope.

## When to use

- User says "next tech-debt task", "pick from backlog", "continue GUI refactor", or similar.
- User references TD-GUI-* item ids.
- After a GUI code quality review, when executing the remediation plan.
- When refactoring `presentation_desktop` and you need the canonical priority order.

## When not to use

- Command analyzer / preset phrase tuning → use `analyzer-v3-tuning`.
- General Rust style unrelated to GUI → use `rust-skills`.
- New product features not listed in the backlog → do not add to this skill; ask the user or update the backlog first.

## Backlog location

```text
.agents/tech-debt/gui-desktop-backlog.md
```

Always read this file at the start of a backlog session. It is the single source of truth for status, dependencies, and acceptance criteria.

## Workflow

### 1. Select the next task

1. Read `gui-desktop-backlog.md`.
2. Find items with status `todo`.
3. Pick the **lowest priority number** (P0 before P1 before P2 before P3).
4. Within the same priority, prefer items with **no unmet dependencies** (`Depends on` field).
5. If multiple candidates qualify, pick the **lowest TD-GUI-###** id.
6. If an item is `in_progress` and you are continuing the same branch/session, resume it instead of starting a new one.
7. If everything is `done` or `blocked`, report that and ask whether to add new items.

**Only one item may be `in_progress` at a time.** Do not mark a second item `in_progress` until the first is `done` or reverted to `todo`.

### 2. Mark task in progress

In `gui-desktop-backlog.md`, change the chosen item:

```markdown
- **Status:** `in_progress`
```

Add a short line under the item if useful:

```markdown
- **Started:** YYYY-MM-DD
```

Commit this status change before or together with the implementation commit (small "chore: start TD-GUI-00N" commit is fine).

### 3. Implement

Follow the item's **Goal**, **Suggested approach** (if any), and **Acceptance criteria**.

**Always apply these companion skills when relevant:**

| Topic | Skill |
|-------|-------|
| egui layout, repaint, background jobs, state | `rust-egui-desktop-development` |
| Rust ownership, tests, API design | `rust-skills` |
| Layer boundaries (application vs presentation) | `docs/RUST_ARCHITECTURE_DRAFT.md`, `AGENTS.md` |

**Repository rules (mandatory):**

- Behavior-preserving refactors: no intentional command-pipeline changes.
- If you touch command parsing, presets, or execution wiring, run `cargo test --test mw5_integration_v3` and treat failure as a blocker.
- Before finishing Rust changes: `cargo fmt --all`, then `cargo test --workspace` (on Linux CI-style; clippy only if environment supports it per `AGENTS.md`).
- Keep presentation free of `mech_comm_infrastructure` imports (target state; TD-GUI-002).
- Do not commit `config.yaml`, `target/`, or secrets.
- Create branches/PRs only when user or cloud agent policy requires it.

**Scope discipline:**

- Implement **only** the selected TD-GUI item.
- Do not bundle unrelated cleanups.
- If you discover extra debt, note it in the PR/commit message or ask to add a new backlog entry — do not expand scope silently.

### 4. Verify

Check every acceptance criterion checkbox in the backlog item:

- Run commands listed in the item and in `AGENTS.md`.
- For UI-only refactors: smoke `cargo run -p mech-comm-bootstrap -- --fake` when `DISPLAY` is available; mention if GUI smoke was skipped.
- For structural splits: confirm no file unintentionally crosses 1000 lines.

### 5. Mark task done

In `gui-desktop-backlog.md`:

1. Set `- **Status:** `done``.
2. Tick acceptance criteria checkboxes `[x]`.
3. Add to the item or changelog:

```markdown
- **Completed:** YYYY-MM-DD
```

Optional one-line note on what changed (module paths, new types).

### 6. Hand off

End the session with:

- Task id and title
- Summary of changes (files/modules)
- Tests run and results
- Next recommended task id (from the same selection rules)

## Handling blockers

Mark item `blocked` only when work cannot proceed without a user decision or external dependency:

```markdown
- **Status:** `blocked`
- **Blocked reason:** <one sentence>
```

Pick the next eligible `todo` item only if the user agrees to skip; otherwise stop and report.

## Adding new backlog items

Add only when the user asks or when review uncovers **structural** GUI debt not already covered.

Use the next free id (`TD-GUI-014`, …), include all standard fields (Status, Priority, Effort, Depends on, Problem, Goal, Acceptance criteria), and append a changelog row.

## Quick reference — current P0 queue

| Id | Title |
|----|-------|
| TD-GUI-001 | Decompose `app.rs` into UI modules |
| TD-GUI-002 | Move preset orchestration out of presentation |
| TD-GUI-003 | Local modal draft editing |

Start here unless a dependency or user direction says otherwise.

## Anti-patterns

- Starting TD-GUI-007 (command enum) before TD-GUI-001/002 when decomposition would reduce churn.
- Marking items `done` without running listed tests.
- Leaving two items `in_progress`.
- Expanding `app.rs` further instead of executing TD-GUI-001.
- Re-introducing `mech_comm_infrastructure` into `presentation_desktop`.

## Expected outcome

A series of small, mergeable PRs that progressively align the GUI with egui best practices and Clean Architecture, with backlog status accurately reflecting repository state.
