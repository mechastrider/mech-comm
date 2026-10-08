# Proposal

## Why

Command recognition repeats analysis and string preparation on every STT result.
Reduce CPU work and allocations while preserving recognized commands, confidence,
spans, execution gating and action order for the same profile and input.

## What Changes

- Reuse Levenshtein row buffers with identical Unicode distance and f32 arithmetic.
- Clone profile trees only on index cache misses.
- Index confusion rules by first token without changing match order.
- Prepare leaf phrase representations in the index and cache input segments locally.
- Add a compatible combined analysis method, override it in V3 and the gate, and
  consume it once in the executor.
- Add differential and executed-command regression coverage and measure replay cost.

## Capabilities

### New Capabilities

None. This is a behavior-preserving optimization; `skip_specs: true` is set.

### Modified Capabilities

None. Recognition thresholds, rules, profiles and execution semantics are unchanged.

## Impact

Application analyzer port, gate and executor; infrastructure V3 and encoder;
workspace tests and Russian documentation. No UI, IPC, persistence, dependency,
STT backend, packaging or platform-output changes. The existing analyzer methods
remain available and the new method has a default implementation for adapters.
