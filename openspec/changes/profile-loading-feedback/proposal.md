## Why
Profile readiness currently precedes lazy index construction, delaying the first spoken command by up to twelve seconds. Users need responsive feedback until voice commands really are ready.
## Users and Supported Platforms
Windows 11 x64 portable desktop users; Linux development checks.
## What Changes
Background transactional profile preparation, stale-utterance suppression and a localized inline loader for startup, selection, reload and language changes.
## Capabilities
### New Capabilities
- `profile-loading`: observable preparation and safe activation.
### Modified Capabilities
None.
## Scope / Non-Goals
Same branch and PR as beta profiles, as approved by the user. No scoring changes, fake percentages, new dependencies, installer or updater changes.
## Impact
Application analyzer/profile ports, presentation state/IPC, React view, tests. No secrets or new network traffic, persisted schema unchanged.
