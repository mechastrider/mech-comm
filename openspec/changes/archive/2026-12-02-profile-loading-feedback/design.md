## Context
LoadProfileUseCase currently publishes buffers before lazy analyzer preparation. UI uses Rust snapshots and worker jobs.
## Decisions
Stage schemas/nodes without mutation. Prepare an opaque analyzer activation through the CommandAnalyzer port; commit while executor is suspended and serialized against in-flight execution. Keep old data until success. Stop recognition on the worker and invalidate old callbacks immediately; discard queued finals older than handover. Resume prior listening intent on completion unless stopped. Serialize profile submission with settings apply and track terminal state until polled. Preserve voice mute preference independently.
## Risks
Language changes must trigger preparation even through general settings apply. Errors and worker panics must terminate the loader; rollback keeps old profile. Memory temporarily includes old and prepared indexes. No cancellation button until cooperative cancellation exists.
## Validation
Delayed fake analyzer/repository tests, rollback and stale-text execution tests, critical MW5 suites, frontend build and desktop check. Probe real profile manually; no real game keyboard in Linux QA.
