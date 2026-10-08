# Tasks

## 1. Preserve recognition while reducing repeated work

- [x] 1.1 Capture baseline outputs and restore model-free MW5 test execution using compatible local ONNX linkage; verify baseline suites and save replay results.
- [x] 1.2 Reuse Levenshtein buffers, avoid profile clones on cache hits and index ordered confusion rules; verify Unicode distance, index refresh and rule-order equivalence tests.
- [x] 1.3 Prepare static leaf representations and cache input segments; verify cached scoring against a reference and corpus outputs against baseline.
- [x] 1.4 Add compatible combined analysis through V3, gate and executor; verify one combined call, legacy mixed results, gating and recorded execution order.

## 2. Verify and document

- [x] 2.1 Run formatting, applicable lint and workspace tests including all MW5 suites; compare captured outputs and release replay cost and document any platform limitations.
- [x] 2.2 Update Russian analyzer documentation with the five changes, diagnostic timing semantics and measured verification results; validate the OpenSpec change.
