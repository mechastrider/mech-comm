## Automated checks
Workspace tests including critical mw5_integration_v3; deterministic delayed preparation, duplicate rejection, rollback, stale queued/late STT text, stop/mute during loading and wizard readiness. cargo fmt and Linux clippy baseline. Explicit frontend build and excluded Tauri/bootstrap checks.
## Desktop checks
Use fake adapters and controlled snapshots for loading/ready/error rendering, retry, disabled controls, long-wait text, narrow width and reduced motion. Validate no busy loop or blocking snapshot. State Windows/model coverage limits honestly.

## Results (2026-10-07)
- Workspace: 409 passed, 0 failed, 9 ignored (existing optional/diagnostic cases and the opt-in memory probe). Release-critical mw5_integration_v3: 11 passed / 1 existing diagnostic ignored; English: 6 passed.
- Final presentation_core rerun after adding language handover coverage: 76 passed. Final targeted profile transaction tests: 5 passed, including failure after schemas were read.
- cargo fmt checks passed for the workspace and excluded desktop manifests. Workspace/all-target Clippy completed with only the existing Linux keyboard and pipeline_e2e warnings; strict -D warnings remains blocked by that baseline.
- Frontend tsc/Vite build passed. Explicit Tauri all-target and bootstrap cargo checks passed on Linux.
- Playwright interacted with the real frontend and mocked Tauri snapshots: profile selection, loading controls, mute, long-wait text, error details/retry, Stop cancelling resume intent, ready disappearing, RU/EN and reduced motion. At 800 px no horizontal overflow. Wizard stayed on profile preparation and started the microphone only after the matching request became ready. No console errors/warnings after installing the mock bridge.
- Review covered all entry points, staged data/index activation, session invalidation and queued final cutoff, persistence rollback, worker completion and wizard generation handling. Removed an unnecessary command-tree clone from the worker result.

## Limits
Browser QA uses controlled IPC snapshots, not a native Windows WebView. No real microphone/STT or in-game SendInput validation. Existing profile ordering and Coyote toggle assumptions still need the user's pre-release test. Switching peak RSS with both old and prepared indexes was not measured; single-index memory figures are not that peak. No distribution was signed or published.
