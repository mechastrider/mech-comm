## Supported platform
Windows 11 x64; Tauri shell over framework-independent worker lifecycle. Linux used for tests and fake preview.
## Lifecycle and concurrency
One pending profile job including unconsumed completion. No heavy work in IPC or snapshot locks. Closing window remains possible. Old STT callbacks are invalidated; queued finals predating completion are dropped. Profile swapping never interleaves analysis with different action schemas.
