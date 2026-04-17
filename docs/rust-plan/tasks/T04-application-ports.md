# T04 — Application: ports (traits)

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t04-application-ports`
**Зависит от:** T02, T03.

## Цель

Зафиксировать контракты между application и infrastructure через trait-ы.

## Область изменений

Создать `crates/application/src/ports/`:

- `audio_capture.rs` — `AudioCapture`
- `vad.rs` — `VoiceActivityDetector`, `VadResult`
- `stt_engine.rs` — `SttEngine`
- `command_analyzer.rs` — `CommandAnalyzer`
- `keyboard_controller.rs` — `KeyboardController`
- `config_repository.rs` — `ConfigRepository`
- `preset_repository.rs` — `PresetRepository`

Сигнатуры — согласно [`RUST_ARCHITECTURE_DRAFT.md`](../../RUST_ARCHITECTURE_DRAFT.md).
В `application/Cargo.toml` подключить `domain`.

## Контракты ошибок и поведения

- Все фальибельные методы возвращают `AppResult<T>`.
- `start()`-методы не должны блокировать дольше, чем нужно для запуска фонового потока.
- `stop()` идемпотентен — повторный вызов не ошибка.
- Все колбэки должны быть `Send + 'static`.

## Definition of Done

- [ ] Все trait-ы компилируются, помечены `Send` где требуется.
- [ ] Для каждого trait есть hand-written "mock" тест в `#[cfg(test)] mod tests` (пустая реализация + проверка сигнатуры).
- [ ] `cargo clippy -p application -- -D warnings` чисто.
- [ ] `application` не тянет никаких инфраструктурных crates (нет cpal/windows/egui).

## Подсказки

- Для `on_audio`/`on_result` использовать `Box<dyn FnMut(...) + Send + 'static>`.
- Позже можно добавить async-варианты — пока остаёмся на sync API.
