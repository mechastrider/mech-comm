# Proposal

## Why

The public beta needs short immersive voice aliases for MW5 Clans campaigns and Coyote aviation support. Generic slot aliases must remain usable throughout campaign roster changes.

## What Changes

- Add RU/EN Smoke Jaguar roster aliases except Alexander, whose slot changes.
- Add a bundled Ghost Bear: Flash Storm profile and extend Wolves of Tukayyid aliases.
- Add Multi-Role and Striker calls on Numpad2/1 and fleet-wide recall on Numpad3, with short localized names.
- Reduce analyzer index memory through streaming construction and shared fragments without reducing supported commands.
- Preserve universal aliases and cover gated text-to-key execution.

## Capabilities

### New Capabilities

- `game-profile-aliases`: Localized campaign addresses and mod aviation commands.

### Modified Capabilities

None.

## Impact

Analyzer index storage, profile JSON, bootstrap resource manifest, integration tests and Russian profile documentation. No new dependencies or runtime schema changes.
