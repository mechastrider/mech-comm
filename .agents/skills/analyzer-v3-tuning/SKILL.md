---
name: analyzer-v3-tuning
description: Tune PhoneticCommandAnalyzerV3 for Russian STT misrecognitions by adding safe confusion patterns and integration regression tests for MW5 command pipeline.
---

# Analyzer V3 Tuning

## Purpose
Use this skill when the user reports a phrase-to-command mismatch in analyzer v3 and expects a stable fix in Rust logic plus regression coverage.

## Use When
- The request is about `PhoneticCommandAnalyzerV3`.
- STT output needs normalization like `raw phrase -> expected command phrase`.
- The fix should survive future refactors and avoid profile bloat.

## Primary Rule
For STT noise/misrecognition, prefer `STT_CONFUSION_PATTERNS` in:

`crates/infrastructure/src/command/phonetic_analyzer_v3.rs`

Do not add STT-noise aliases to profile JSON unless user explicitly asks for profile-level behavior.

## Workflow
1. Reproduce or encode the failing phrase in `tests/mw5_integration_v3.rs` (`analyze_exact_phrases_from_profile`).
2. Add the smallest safe pattern to `STT_CONFUSION_PATTERNS`.
3. Prefer contextual multi-token replacements over aggressive single-token rewrites.
4. Keep mapping direction explicit: `from` is noisy STT tokens, `to` is canonical tokens.
5. Run targeted test:
   - `cargo test --test mw5_integration_v3 analyze_exact_phrases_from_profile`
6. If behavior is broad/risky, add a nearby negative case (false-positive guard).
7. If requested, run full gate:
   - `cargo fmt --all`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`

## Pattern Design Heuristics
- Prefer longer `from` when ambiguity exists (`["ответ", "за"]` better than `["ответ"]`).
- Keep `to` minimal and meaningful; avoid injecting unrelated words.
- Avoid patterns that can hijack common conversational phrases.
- When two patterns overlap, place the more specific pattern first.
- Reuse existing conventions (`отряд`, `чарли`, `браво`) to stay consistent with current corpus.

## Regression Test Placement
Add requested phrase cases in the same table as other Sherpa/phonetic cases in:

`tests/mw5_integration_v3.rs`

Format:
- Input: raw STT phrase.
- Expected: `ExpectedCommand::compound("order", &[...])` or `vec![]` for blocked/invalid phrase.

## Output Checklist
- Pattern added/updated in analyzer v3.
- Integration case added/updated.
- Targeted test result reported.
- Mention residual risk if mapping is intentionally broad.

