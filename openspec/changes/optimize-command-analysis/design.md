# Design

## Context

See proposal.md. The executor currently invokes both analyzer methods; V3 repeats
the entire search. The gate filters each result independently. Search order and
f32 values matter because hypothesis deduplication and candidate ties are ordered.

## Goals / Non-Goals

Preserve commands, confidence bits, original spans and execution order for fixed
profile/language/input. Keep Unicode Levenshtein and RU/EN boundary semantics.
Do not change thresholds, pattern contents, ranking, shortlist size, fingerprint
contents, or known false-positive behavior. No dependencies or UI changes.

## Decisions

- Add `CommandAnalysis` and a default `CommandAnalyzer::analyze_all` that calls
  compound then flat for compatibility. V3 derives both views from one search;
  its flat view still includes compound leaves. Gate filters both views with the
  same existing predicates. Executor retains overlap filtering and action order.
- Existing diagnostic counters remain, but their phases become combined analysis
  plus compound filtering, then flat filtering; document that meaning explicitly.
- Keep two reusable DP rows per Levenshtein invocation, with the same char arrays
  and normalization. Do not add approximate pruning or ASCII assumptions.
- Compute the existing fingerprint while borrowing the tree and only clone on a
  cache miss. Release the tree lock before taking the cache write lock.
- Build ordered first-token buckets of static confusion pattern references.
  Preserve both token-position order and declaration order, including overlaps.
- Store prepared leaf text, phonemes and word count in the index. Prepare input
  spans lazily in a cache scoped to one variation and shared across its candidate
  scorings. Preserve spaces for leaf encoding; do not conflate them with the
  existing space-free retrieval representation. Cache lifetime prevents stale
  data after profile/language changes and avoids shared mutable scratch state.

## Risks / Trade-offs

- Changed tie order or boundary encoding → compare full outputs against a captured
  baseline corpus and test prepared scoring against independent reference code.
- Mixed flat/compound adapters → test compatible defaults, gate filtering and
  actual execution with a recording keyboard; never skip flat results globally.
- Cache memory overhead → cache only requested spans, drop at each variation,
  and compare release replay on identical inputs.
- Local ONNX static binary needs newer glibc → use the already installed ONNX
  Runtime 1.24.2 shared library through build environment variables, without
  changing Cargo dependencies or disabling tests.

## Migration Plan

No persisted data migration. Implement the port with default methods before
switching its consumer. Run focused and workspace checks, then document results.
Rollback consists of reverting the implementation; profiles remain compatible.
