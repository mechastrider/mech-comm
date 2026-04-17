# T07 — Bootstrap: логирование и panic hook

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t07-bootstrap-logging`
**Зависит от:** T01.

## Цель

В composition root подготовить инфраструктуру наблюдаемости: `tracing`, `tracing-subscriber`,
panic hook, чтение конфига через `ConfigRepository` (заглушка допустима).

## Область изменений

`crates/bootstrap/src/`:

- `main.rs`:
  - Инициализация `tracing_subscriber` с `EnvFilter` (default `info`, поддержка `RUST_LOG`).
  - Ротация лога в файл `./var/log/mech-comm.log` (через `tracing-appender`), дубликация в stdout.
  - `std::panic::set_hook` → лог через `tracing::error!`.
  - Чтение флагов CLI (минимум): `--config <path>`, `--log-level <lvl>`.
  - Вызов заглушки composition (пока — просто печать "ready").

## Definition of Done

- [ ] `cargo run -p bootstrap` стартует без ошибок и пишет лог в stdout и в файл.
- [ ] Namespace логов содержит `crate`, `module`.
- [ ] Panic в любом потоке приводит к записи `error`-лога с backtrace.
- [ ] `cargo clippy -p bootstrap -- -D warnings` чисто.

## Подсказки

- `tracing-subscriber`: включить `fmt`, `env-filter`, `json` (последний опционально под флаг).
- CLI можно сделать через `clap = { version = "4", features = ["derive"] }`.
- Для файлового лога — `tracing-appender::rolling::daily("var/log", "mech-comm.log")`.
