# Plan 007: Document Linux dev setup and annotate `config.example.yaml`

> **Executor instructions**: Follow this plan step by step. Confirm each
> verification before moving on. These are documentation-only edits — no code,
> no build behavior changes. When done, update the status row for this plan in
> `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- README.md config.example.yaml .github/workflows/ci.yml`

## Status

- **Priority**: P3
- **Effort**: S
- **Risk**: LOW
- **Depends on**: none
- **Category**: docs
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

1. **No Linux dev-setup section in the README.** Building on Linux (CI, cloud
   VMs, WSL) requires system packages (`libasound2-dev`, `pkg-config`,
   `libxkbcommon-dev`, vulkan/xcb libs). Today these appear only inside
   `.github/workflows/ci.yml` and an AGENTS.md "Cursor Cloud" note. A first-time
   Linux developer hits a cryptic `alsa-sys` / `pkg-config` build failure with no
   documented fix. (This was confirmed firsthand: a fresh container without
   `libasound2-dev` cannot compile the workspace.)
2. **`config.example.yaml` has zero comments.** Newer/less-obvious options
   (`dev.diagnostics.*`, `stt.sherpa.hotwords_score`/`hotwords_mode`) are
   undocumented, so users copy the file without understanding them.

Both are cheap, high-clarity fixes.

## Current state

`README.md` is in Russian (project language policy: `docs/**` and README are
Russian; AGENTS.md/skills are English). It has a "## Быстрый старт" section and a
"## Платформы" note that Linux is for development/CI, but **no system-dependency
setup steps**.

The CI Linux deps (`.github/workflows/ci.yml`, the `test` job) are:

```
libasound2-dev libvulkan-dev libxcb-render0-dev libxcb-shape0-dev \
libxcb-xfixes0-dev libxkbcommon-dev mesa-vulkan-drivers
```

AGENTS.md "Cursor Cloud" section additionally mentions `libssl-dev`,
`pkg-config`, `libxkbcommon-x11-0`, and the `ort`/`libstdc++` `LIBRARY_PATH`
workaround.

`config.example.yaml` (42 lines) lists `audio`, `stt` (incl. `sherpa.*`), `vad`,
`keyboard`, `active_profile_id`, `ui`, `command_analyzer` (incl.
`execution_gate.*`), and `dev.diagnostics.*` — all without comments. Reference
context for the diagnostics/hotwords options exists in
`docs/dev/STT_COMPOUND_ISSUES_AND_OPTIONS.md` and the README "Dev diagnostics"
subsection.

## Commands you will need

| Purpose | Command | Expected |
|---------|---------|----------|
| Confirm YAML still parses (sanity) | `cargo build -p mech-comm-bootstrap --no-run 2>/dev/null; true` | n/a — see note |
| Render check | open `README.md` and confirm markdown is well-formed | visual |

> No build is required for this plan; `config.example.yaml` is only a template
> (the app's defaults live in `AppConfig::default()`; the example is not loaded
> by tests). YAML comments (`#`) do not affect parsing. There is **nothing to
> compile**, so the ALSA/system-dep limitation of other plans does not apply
> here.

## Scope

**In scope**:

- `README.md` (add a Linux dev-setup subsection)
- `config.example.yaml` (add inline `#` comments)

**Out of scope**:

- Any source code or CI file.
- Translating existing Russian docs or changing the language policy.
- AGENTS.md (its Cursor Cloud note already covers the cloud case; you may
  optionally cross-link but do not duplicate wholesale).

## Git workflow

- Work on the current branch.
- Commit style: `docs: add Linux dev setup and annotate config.example.yaml`.
- Do NOT push or open a PR unless instructed.

## Steps

### Step 1: Add a Linux dev-setup subsection to the README

Add a subsection (in **Russian**, to match the README) after "## Быстрый старт"
or near "## Платформы". Include the exact `apt-get` package list from
`ci.yml`, plus `pkg-config` and `libssl-dev` (from the AGENTS.md cloud note), and
reference that CI uses the same list. Example shape (translate/adjust wording to
match the README's tone):

```markdown
### Сборка под Linux (dev/CI)

Для сборки на Linux нужны системные пакеты (тот же набор используется в CI —
см. `.github/workflows/ci.yml`):

```bash
sudo apt-get update
sudo apt-get install -y \
  pkg-config libssl-dev \
  libasound2-dev libvulkan-dev mesa-vulkan-drivers \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev
```

Без `libasound2-dev`/`pkg-config` сборка падает на `alsa-sys`
(`Package alsa was not found`). Подробности для облачных окружений — в
`AGENTS.md` (раздел Cursor Cloud), включая обходной путь для линковки `ort`
через `LIBRARY_PATH`.
```

Keep the fenced code block intact. Do not remove existing README content.

### Step 2: Annotate `config.example.yaml`

Add concise `#` comments above the non-obvious options. Match the documentation
language (Russian) for consistency with `docs/**`. Prioritize:

- `stt.engine` — допустимые значения и соответствующая Cargo feature
  (`vosk` / `sherpa`).
- `stt.sherpa.hotwords_score` and `hotwords_mode` — кратко, со ссылкой на
  `docs/dev/STT_COMPOUND_ISSUES_AND_OPTIONS.md`.
- `vad.threshold`, `pre_buffer_ms`, `min_speech_ms`, `min_silence_ms` — одна
  строка на каждый.
- `command_analyzer.execution_gate.*` — что делает гейт длинных фраз
  (`enabled`, `long_utterance_min_words`, `min_coverage_ratio`,
  `max_extra_words`).
- `dev.enabled` and `dev.diagnostics.*` (`dir`, `max_sessions`, `log_jsonl`,
  `write_audio_segments`, `include_prebuffer_in_audio`) — назначение каждого.

Keep comments short (one line each). Do not change any values or keys — comments
only, so the file remains a faithful template of the current schema.

### Step 3: Verify formatting

**Verify**:
- The README renders (no broken code fences / headings).
- `config.example.yaml` still contains every original key with unchanged values
  (`git diff config.example.yaml` shows only added `#` comment lines, no value
  changes).

## Test plan

- No automated tests. The verification is the `git diff` review in Step 3
  (comments-only, no value/key changes) and a readability pass over the README
  section.

## Done criteria

ALL must hold:

- [ ] README has a Linux dev-setup subsection listing the `ci.yml` package set
      (plus `pkg-config`/`libssl-dev`) and naming the `alsa-sys` failure symptom.
- [ ] `config.example.yaml` has comments on `dev.diagnostics.*`, the sherpa
      hotwords options, the execution gate, and VAD timings — with **no** value
      or key changes (`git diff` shows only added comment lines).
- [ ] No source/CI files modified (`git status`).
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- The README has been substantially restructured since this plan was written and
  there is no clear place for the subsection (drift).
- Adding comments would require changing a key/value to stay valid (it should
  not — `#` comments are inert in YAML).

## Maintenance notes

- If the CI Linux dependency list changes, keep the README list in sync (they now
  intentionally mirror each other; consider a comment in `ci.yml` pointing at the
  README, though that edit is out of scope here).
- A reviewer should confirm `config.example.yaml` still matches the live config
  schema (no drift between the example and `AppConfig`).
