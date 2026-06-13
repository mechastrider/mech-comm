# Plan 002: Cover the command execution gate with unit tests beyond the rejection case

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md`.
>
> **Drift check (run first)**: `git diff --stat a27b383..HEAD -- crates/application/src/ports/gated_command_analyzer.rs`
> If that file changed since this plan was written, compare the "Current state"
> excerpts against the live code before proceeding; on a mismatch, treat it as a
> STOP condition.

## Status

- **Priority**: P2
- **Effort**: S
- **Risk**: LOW
- **Depends on**: none
- **Category**: tests
- **Planned at**: commit `a27b383`, 2026-06-13

## Why this matters

`GatedCommandAnalyzer` is the release-critical "execution gate": it suppresses
commands accidentally recognized inside long, noisy utterances. AGENTS.md makes
the gate mandatory in the command-pipeline test loop. Yet its unit tests contain
**exactly one** case — `rejects_long_utterance_with_low_coverage`. The accept
path, the gate-disabled path, the short-utterance pass-through, the
compound-command path, and the word-span boundary logic are all unit-untested.
An inverted comparison or a boundary off-by-one could ship and only be caught (if
at all) by the broader `mw5_integration_v3` suite.

This plan adds focused unit tests so each branch of `allows_span` is pinned.
**No production code changes.**

## Current state

File: `crates/application/src/ports/gated_command_analyzer.rs` — the gate and its
single test.

The gate logic (`gated_command_analyzer.rs:26-79`):

```rust
fn allows_span(&self, utterance_words: usize, span: Option<(usize, usize)>, schema_ids: &[&str]) -> bool {
    if !self.execution_gate.enabled
        || utterance_words < self.execution_gate.long_utterance_min_words {
        return true;                                  // gate off OR short utterance -> allow
    }
    let Some((start, end)) = span else { return false };  // long utterance, no span -> reject
    let end = end.min(utterance_words);
    if start >= end { return false }                       // invalid span -> reject
    let matched_words = end - start;
    let extra_words = utterance_words.saturating_sub(matched_words);
    let coverage_ratio = matched_words as f32 / utterance_words as f32;
    let allowed = coverage_ratio >= self.execution_gate.min_coverage_ratio
        && extra_words <= self.execution_gate.max_extra_words;
    allowed
}
```

`analyze` filters flat commands through `allows_span` using each command's
`word_span`; `analyze_compound` filters compound matches using
`Some(cmd.word_span)` and the leaf schema ids
(`gated_command_analyzer.rs:82-107`).

The existing test and its mock (`gated_command_analyzer.rs:110-154`):

```rust
struct FlatOnlyAnalyzer { commands: Vec<RecognizedCommand> }
impl CommandAnalyzer for FlatOnlyAnalyzer {
    fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> { self.commands.clone() }
}
#[test]
fn rejects_long_utterance_with_low_coverage() { /* ... asserts result.is_empty() ... */ }
```

### Key APIs (inlined — the executor has not seen these)

- `CommandAnalyzer` trait (`crates/application/src/ports/command_analyzer.rs:3-9`)
  has a **default** `analyze_compound` returning `Vec::new()`, so a mock may
  implement only the method it needs:
  ```rust
  pub trait CommandAnalyzer: Send + Sync {
      fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand>;
      fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> { Vec::new() }
  }
  ```
- `CommandExecutionGateConfig { enabled: bool, long_utterance_min_words: usize, min_coverage_ratio: f32, max_extra_words: usize }`
  (constructed inline in the existing test — see `gated_command_analyzer.rs:139-144`).
- `RecognizedCommand::new_with_word_span(schema_id, confidence: f32, source_text, word_span: Option<(usize,usize)>) -> Result<_, _>`
  (`crates/domain/src/entities/recognition_result.rs:28`). `word_span` is
  inclusive-start / exclusive-end.
- `CompoundRecognizedCommand::new(root_id, matched_leaves: Vec<RecognizedCommand>, total_confidence: f32, matched_words: Vec<String>, word_span: (usize,usize)) -> Result<_, _>`
  (`crates/domain/src/entities/recognition_result.rs:62`). Requires
  non-empty `root_id`, non-empty `matched_leaves`, and `word_span.0 < word_span.1`.

### Conventions to follow

- Tests live inline in `#[cfg(test)] mod tests` in the same file (project style).
- Helper words: build a `Vec<String>` via
  `"a b c".split_whitespace().map(String::from).collect()` like the existing test.
- `.unwrap()` on constructors is fine in tests (matches the file).

## Commands you will need

| Purpose | Command | Expected on success |
|---------|---------|---------------------|
| Tests (this crate, this module) | `cargo test -p mech-comm-application gated_command_analyzer` | all pass |
| Tests (this crate) | `cargo test -p mech-comm-application` | all pass |
| Format | `cargo fmt --all` then `cargo fmt --all --check` | exit 0 |

> The `mech-comm-application` crate depends only on `mech-comm-domain` (no
> `cpal`/ONNX), so these commands build and run **without** ALSA or any system
> media libraries — verifiable in any environment.

## Scope

**In scope**:

- `crates/application/src/ports/gated_command_analyzer.rs` (test module only)

**Out of scope** (do NOT modify):

- The production `GatedCommandAnalyzer` / `allows_span` logic. This is a
  characterization/coverage plan — pin current behavior, do not change it. If you
  believe the logic is wrong, STOP and report instead of editing it.
- `tests/mw5_integration_v3.rs` and any other file.

## Git workflow

- Work on the current branch.
- Commit message style (conventional commits, per `git log`):
  `test(application): cover execution gate accept/disabled/compound paths`.
- Do NOT push or open a PR unless instructed.

## Steps

### Step 1: Add a compound-capable mock analyzer

In the test module (`gated_command_analyzer.rs:110`), alongside `FlatOnlyAnalyzer`,
add a mock that returns a compound result so `analyze_compound` can be exercised:

```rust
struct CompoundAnalyzer { compounds: Vec<CompoundRecognizedCommand> }
impl CommandAnalyzer for CompoundAnalyzer {
    fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> { Vec::new() }
    fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> {
        self.compounds.clone()
    }
}
```

Add the import for `CompoundRecognizedCommand` to the test module if not already
in scope (`use mech_comm_domain::{RecognizedCommand, CompoundRecognizedCommand};`).

### Step 2: Add the missing flat-path tests

Add these `#[test]` functions. Use `long_utterance_min_words: 4`,
`min_coverage_ratio: 0.65`, `max_extra_words: 3` (same config as the existing
test) unless a case needs otherwise. Build a helper if you like, e.g.
`fn gate(cfg) -> GatedCommandAnalyzer` wrapping a `FlatOnlyAnalyzer`.

1. `gate_disabled_allows_all` — `enabled: false`; a flat command with a tiny span
   in a long utterance still passes (`result.len() == 1`).
2. `short_utterance_allows_all` — `enabled: true`, utterance with **fewer** words
   than `long_utterance_min_words`; low-coverage command still passes.
3. `long_utterance_high_coverage_accepts` — long utterance where the command's
   span covers enough words (e.g. utterance of 4 words, span `(0, 3)` →
   coverage 0.75 ≥ 0.65, extra_words = 1 ≤ 3) → command passes.
4. `long_utterance_missing_span_rejected` — long utterance, command with
   `word_span: None` → rejected (`result.is_empty()`).
5. `coverage_just_below_threshold_rejected` and
   `coverage_at_threshold_accepted` — pin the `>=` boundary (pick word counts so
   `coverage_ratio` lands exactly on / just under `min_coverage_ratio`).
6. `extra_words_over_limit_rejected` — coverage OK but `extra_words > max_extra_words`
   → rejected (e.g. long utterance of 10 words, span covering 7 → extra = 3 ok;
   adjust to force extra = 4 → rejected).

Each test follows the shape of `rejects_long_utterance_with_low_coverage`:
construct inner analyzer → wrap in `GatedCommandAnalyzer::new` → build `words` →
call `gated.analyze(&words)` → assert on the result vector.

### Step 3: Add compound-path tests

1. `compound_high_coverage_accepted` — `CompoundAnalyzer` returns one
   `CompoundRecognizedCommand` whose `word_span` covers enough of a long
   utterance → `gated.analyze_compound(&words)` returns it.
2. `compound_low_coverage_rejected` — compound whose span covers too little of a
   long utterance → `analyze_compound` returns empty.
3. `compound_short_utterance_allows` — gate enabled but utterance shorter than
   `long_utterance_min_words` → compound passes.

Remember `CompoundRecognizedCommand::new` requires `word_span.0 < word_span.1`
and at least one matched leaf; build a leaf with
`RecognizedCommand::new_with_word_span("leaf", 0.9, "x", Some((0,1))).unwrap()`.

### Step 4: Format and run

**Verify**:
- `cargo fmt --all --check` → exit 0
- `cargo test -p mech-comm-application gated_command_analyzer` → all pass, with
  the new tests visible in the output.

## Test plan

- New unit tests as enumerated in Steps 2–3, covering: gate disabled, short
  utterance, accept on high coverage, reject on missing span, coverage `>=`
  boundary (both sides), `extra_words` limit, and the three compound cases.
- Structural pattern: model after the existing
  `rejects_long_utterance_with_low_coverage` (`gated_command_analyzer.rs:126`).
- Verification: `cargo test -p mech-comm-application` → all pass, including the
  ~10 new tests.

## Done criteria

ALL must hold:

- [ ] `cargo test -p mech-comm-application` exits 0 with the new tests present.
- [ ] At least one accept-path, one disabled-path, one missing-span, both
      coverage-boundary, and all three compound tests exist.
- [ ] `cargo fmt --all --check` exits 0.
- [ ] `git status` shows only `gated_command_analyzer.rs` modified.
- [ ] `plans/README.md` status row updated.

## STOP conditions

Stop and report back if:

- A test you wrote to pin *current* behavior fails — that may indicate a real
  gate bug. Report the case and the observed vs. expected; do **not** "fix" the
  production logic in this plan (that would be a separate bug plan).
- The "Current state" excerpts don't match the live file (drift).

## Maintenance notes

- If `allows_span`'s formula changes (e.g. coverage computed over significant
  words only), the boundary tests in Step 2.5 will need their numbers updated —
  that is intended (the tests document the exact boundary).
- A reviewer should check that the accept-path tests assert a **non-empty**
  result with the expected `schema_id`, not merely "not panicked".
