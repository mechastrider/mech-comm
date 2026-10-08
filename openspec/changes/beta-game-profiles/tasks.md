# Tasks

## 1. Campaign and aviation profiles

- [x] 1.1 Extend RU/EN aliases, add Ghost Bear resources and document mappings; verify every alias through gated text-to-key integration tests and resource checks.

- [x] 1.2 Compact analyzer index storage without changing candidate order or scoring; verify regression behavior and compare profile memory.

## 2. Release verification and review

- [x] 2.1 Run formatting, workspace tests including mw5_integration_v3, and strict OpenSpec validation; record any platform limitations.
- [x] 2.2 Review the diff, commit the bounded change and open a pull request with validation evidence.

## Validation evidence

- Workspace tests: 405 passed, 0 failed, 8 pre-existing ignored tests. The memory probe was subsequently marked manual-only (`--ignored`).
- Release-critical mw5_integration_v3: 11 passed, 0 failed, 1 pre-existing diagnostic ignored; EN suite: 6 passed.
- Formatting and strict OpenSpec validation passed. Strict clippy remains blocked by existing Linux Windows-keyboard warnings; non-strict clippy reports only existing warnings, including pipeline_e2e chunks_exact.
- Debug Smoke Jaguar RU peak: 3,805 MiB before vs 429 MiB after. Release measurements and limitations: docs/COMMAND_INDEX_MEMORY.md.
- Pull request: https://github.com/mechastrider/mech-comm/pull/52
