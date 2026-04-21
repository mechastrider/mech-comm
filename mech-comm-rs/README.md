# mech-comm-rs

Rust implementation of Mech-Comm — voice-controlled game input.

See [docs/](../docs/) for architecture and migration plan.

## Configuration

- Defaults live in code (`AppConfig::default()`).
- Tracked template: [`config.example.yaml`](config.example.yaml) — copy or compare when adding fields.
- **User `config.yaml`** is machine-local: listed in [`.gitignore`](.gitignore), created on first persisted change (see `YamlConfigRepository` + `SettingsUseCase`).
- Bootstrap loads via `ConfigRepository` (`--config` path, then search rules in `YamlConfigRepository`).
