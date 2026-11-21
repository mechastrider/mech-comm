## Why

The previous Windows build failed to link Sherpa. First-run microphone checks can dispatch commands and interrupted model reinstalls can remove a working installation.

## What Changes

- Link the production executable on desktop PRs with a verified Windows SDK.
- Preview recognized commands throughout setup without dispatching actions.
- Prepare model replacements before moving the existing installation.
- Prepare portable release metadata and manual checks for alpha.2.

## Capabilities

### New Capabilities

- `alpha-release`: Windows candidate assembly and safe first-run checks.

## Impact

Command execution, first-run controller, model installation, Windows CI and portable distribution.
