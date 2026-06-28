# Plan 005: Fold `ё` → `е` in command-analyzer input and collapse duplicate confusion patterns

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- crates/infrastructure/src/command/phonetic_analyzer_v3 tests/mw5_integration_v3.rs`
> If any of these changed since this plan was written, compare the "Current
> state" excerpts against the live code before proceeding.

## Status

- **Priority**: P3
- **Effort**: S–M
- **Risk**: MED
- **Depends on**: none
- **Category**: tech-debt
- **Planned at**: commit `a27b383`, 2026-06-13

## Scope decision (already made for this plan)

`docs/techdebt/yo-e-normalization.md` lists four options (A: fold only in the
analyzer's input normalizer; B: a shared normalization function across the whole
text pipeline incl. STT adapters; C: phonetic-encoder only; D: do nothing). **This
plan implements Option A only** — the minimal, self-contained change that the doc
itself recommends as "одна точка для командного анализа" (a single point for
command analysis). STT adapters (vosk/sherpa hotwords) and the phonetic encoder
are explicitly **out of scope** (Options B/C) because they touch FFI paths that
can't be verified without models and risk breaking model-bound exact strings.

## Why this matters

Russian STT and manual input emit the same phrase sometimes with `ё`, sometimes
with `е` (`даёт`/`дает`, `чёрда`/`черда`). The analyzer's input normalizer does
**not** fold `ё`→`е`, and the `STT_CONFUSION_PATTERNS` table compares tokens
literally. The result: the table carries duplicate `ё`/`е` pairs, and any new
case risks being added in only one spelling — so half of real recognitions miss.
Folding `ё`→`е` at input time lets the table use a single canonical (`е`)
spelling and removes the duplicates.

## Current state

The input normalizer (`crates/infrastructure/src/command/phonetic_analyzer_v3/input.rs:6-11`):

```rust
pub(super) fn normalize_source_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
}
```

`to_lowercase()` maps `Ё`→`ё` but **not** to `е`, so `ё` survives normalization.

Confusion patterns are matched against these normalized tokens
(`input.rs:183-222`, `apply_confusion_once` iterates `STT_CONFUSION_PATTERNS` and
compares `pattern.from` slices to the token window literally; the table is also
read at `index.rs:600`). The table
(`crates/infrastructure/src/command/phonetic_analyzer_v3/confusion.rs`) contains
**four `ё`/`е` duplicate pairs** whose `from` arrays differ only in `ё` vs `е`:

| `ё` entry | `confusion.rs` line | `е` twin | line |
|-----------|---------------------|----------|------|
| `from: &["чёрда", "такой"]` | 55-58 | `["черда", "такой"]` | 59-62 |
| `from: &["а", "даёт"]` | 91-94 | `["а", "дает"]` | 95-98 |
| `from: &["даёт", "заменить"]` | 99-102 | `["дает", "заменить"]` | 103-106 |
| `from: &["даёт", "занять"]` | 107-110 | `["дает", "занять"]` | 111-114 |

All `to` arrays use only `е`-side words (`отряд`, `занять`, …) — no `ё`. There are
no other `ё` occurrences in `confusion.rs`.

**Consequence to handle:** after folding input `ё`→`е`, an input `чёрда` becomes
`черда`, so a pattern with `from: &["чёрда", ...]` would never match. The `ё`
spellings in `from` must therefore be converted to `е`, which makes them
duplicates of the existing `е` twins — so we convert-and-deduplicate in one move.

### Conventions

- `docs/` is Russian; AGENTS.md/skills are English. The concept doc you'll update
  (`docs/PHONETIC_ANALYZER_V3_CONCEPT.md`) is Russian — write the update in
  Russian to match.
- Avoid narrative comments; comment only non-trivial "why".

## Commands you will need

| Purpose | Command | Expected |
|---------|---------|----------|
| Analyzer unit tests | `cargo test -p mech-comm-infrastructure phonetic` | all pass |
| Critical suite | `cargo test --test mw5_integration_v3` | all pass |
| Tests (this crate) | `cargo test -p mech-comm-infrastructure` | all pass |
| Format | `cargo fmt --all --check` | exit 0 |

> **System-dependency note:** `mech-comm-infrastructure` and the
> `mw5_integration_v3` test link `cpal` → need `libasound2-dev` (+ the deps in
> `.github/workflows/ci.yml`) on Linux. If `alsa-sys` fails with "Package alsa
> was not found", the headers are missing — do **not** install them; make the
> change, `cargo fmt --all --check`, and verify via CI. `mw5_integration_v3` is
> a **release blocker** (AGENTS.md): it MUST be confirmed green (locally or CI)
> before this plan is done. `ort` linker workaround if needed:
> `export LIBRARY_PATH="/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"`.

## Scope

**In scope**:

- `crates/infrastructure/src/command/phonetic_analyzer_v3/input.rs`
  (`normalize_source_text` only)
- `crates/infrastructure/src/command/phonetic_analyzer_v3/confusion.rs`
  (convert `ё`→`е` in `from`, remove duplicates)
- `docs/PHONETIC_ANALYZER_V3_CONCEPT.md` (document the fold)
- Analyzer test file(s):
  `crates/infrastructure/src/command/phonetic_analyzer_v3/tests.rs` (add a test)

**Out of scope** (do NOT touch — these are Options B/C, deferred by the decision
doc):

- `crates/infrastructure/src/command/phonetic_encoder.rs` (the `ё`→`o` mapping
  stays as is).
- `crates/infrastructure/src/stt/*adapter*.rs` (vosk/sherpa/whisper hotwords &
  grammar — model-bound exact strings).
- `crates/infrastructure/src/command/grammar.rs`.
- `SLOT_SUBJECT_CONFUSION_PATTERNS` (`confusion.rs:213-216`) — it contains no `ё`,
  leave it untouched.

## Git workflow

- Work on the current branch.
- Commit style: `feat(command): fold ё→е in analyzer input; dedupe confusion patterns`.
- Do NOT push or open a PR unless instructed.

## Steps

### Step 1: Fold `ё`/`Ё` → `е` in `normalize_source_text`

Edit `input.rs:6-11` so the fold happens after lowercasing. Since `to_lowercase()`
already maps `Ё`→`ё`, mapping `'ё' => 'е'` in the char map is sufficient:

```rust
pub(super) fn normalize_source_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'ё' => 'е',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
}
```

### Step 2: Canonicalize confusion patterns to `е` and remove duplicates

In `confusion.rs`, for each of the four `ё` entries in the table above:

- change the `ё` in the `from` array to `е`, and
- delete the resulting **duplicate** entry (the pre-existing `е` twin) so the
  table has one canonical entry per case.

Concretely, after this step the table should contain (once each):
`["черда", "такой"]`, `["а", "дает"]`, `["дает", "заменить"]`,
`["дает", "занять"]` — and the former `ё` lines (55-58, 91-94, 99-102, 107-110)
plus their now-redundant twins collapsed to a single entry each. Net: 4 entries
removed.

Double-check no other `ё` remains: `grep -n "ё" crates/infrastructure/src/command/phonetic_analyzer_v3/confusion.rs`
should return nothing.

### Step 3: Add a regression unit test

In `crates/infrastructure/src/command/phonetic_analyzer_v3/tests.rs`, add a test
asserting that `ё` and `е` inputs are treated identically by the normalizer (and,
if the test module already builds a full analyzer over a small profile, that a
`ё`-spelled phrase recognizes the same command as its `е` spelling). At minimum,
pin the normalizer:

```rust
#[test]
fn normalize_folds_yo_to_e() {
    let a = PhoneticCommandAnalyzerV3::normalize_source_text("Чёрда даёт копьё");
    let b = PhoneticCommandAnalyzerV3::normalize_source_text("Черда дает копье");
    assert_eq!(a, b);
    assert!(!a.contains('ё'));
}
```

`normalize_source_text` is `pub(super)`, so the test must be within the
`phonetic_analyzer_v3` module tree — `tests.rs` is (`super::*` is already imported
there; confirm and mirror the existing test imports in that file). If `tests.rs`
cannot see the function, place the test in the same submodule that already tests
input handling and follow its import style. If you cannot resolve visibility
without changing it, STOP and report (do not widen `pub(super)` to `pub`).

### Step 4: Update the concept doc

In `docs/PHONETIC_ANALYZER_V3_CONCEPT.md`, update the input-normalization
description (Russian) to state that `ё`/`Ё` is folded to `е` at
`normalize_source_text`, and that confusion patterns use only `е`. Keep it brief.

### Step 5: Format and run the full verification

**Verify**:
- `cargo fmt --all --check` → exit 0
- `cargo test -p mech-comm-infrastructure phonetic` → all pass incl. new test
- `cargo test --test mw5_integration_v3` → **all pass** (or confirmed green in CI)

## Test plan

- New unit test `normalize_folds_yo_to_e` (Step 3) pins the fold and the absence
  of `ё` post-normalization.
- The release-critical `tests/mw5_integration_v3.rs` is the safety net for the
  confusion-table edits: any `ё`-input case there should still match because both
  spellings now normalize to `е` and the canonical pattern is `е`.
- Verification: `cargo test -p mech-comm-infrastructure` and
  `cargo test --test mw5_integration_v3` → all pass.

## Done criteria

ALL must hold:

- [ ] `normalize_source_text` folds `ё`→`е` (`grep -n "'ё' => 'е'" crates/infrastructure/src/command/phonetic_analyzer_v3/input.rs` matches).
- [ ] `grep -n "ё" crates/infrastructure/src/command/phonetic_analyzer_v3/confusion.rs` returns nothing.
- [ ] The four duplicate pairs are collapsed (table has one entry per former
      `ё`/`е` case).
- [ ] New normalizer test passes.
- [ ] `cargo test --test mw5_integration_v3` passes (locally or confirmed in CI).
- [ ] `cargo fmt --all --check` exits 0.
- [ ] `docs/PHONETIC_ANALYZER_V3_CONCEPT.md` mentions the `ё`→`е` fold.
- [ ] `git status` shows only in-scope files modified.
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- `mw5_integration_v3` fails after the change and the failure is **not** a simple
  `ё`-spelled expectation that should be re-canonicalized to `е`. If a test feeds
  a `ё` input and asserts on the old `ё`-pattern, update the input/expectation to
  the canonical `е` form (the doc anticipates this) — but if a *command match
  result* changes (a command that used to be recognized no longer is, or vice
  versa), STOP and report; that means the fold altered behavior beyond canonical
  spelling.
- Removing a confusion duplicate changes which `to` substitution applies for some
  input (the twins should be identical except spelling — if they have different
  `to` arrays, STOP; that is not a pure duplicate).
- `normalize_source_text` visibility blocks the test (see Step 3).

## Maintenance notes

- After this lands, the rule is: **confusion patterns use only `е`**. A reviewer
  of future pattern additions should reject any `ё` in `from`.
- Options B (shared pipeline normalization incl. STT adapters) and C (phonetic
  encoder folds `ё`/`е`) remain open in `docs/techdebt/yo-e-normalization.md`;
  this plan deliberately does not address them. If STT adapters later start
  emitting `ё` into hotwords/grammar that must match profiles, revisit Option B.
- The phonetic encoder still maps `ё`→`o` and `е`→`e` (different phonemes); since
  input is now folded before encoding in the analyzer path, `ё` no longer reaches
  the encoder *from analyzer input*, but the encoder is unchanged for other
  callers — note this if encoder behavior is ever audited.
