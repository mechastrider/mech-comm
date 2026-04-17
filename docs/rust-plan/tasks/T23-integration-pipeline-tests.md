# T23 — Интеграционные тесты пайплайна

**Этап:** 7. Интеграция, регрессия, релиз
**Ветка:** `rust/t23-integration-pipeline-tests`
**Зависит от:** T11–T19.

## Цель

Склеить весь пайплайн на реальных адаптерах (кроме `NoopKeyboardController`) и
проверить сквозной сценарий на WAV-фикстурах.

## Область изменений

- Создать `mech-comm-rs/tests/pipeline_e2e.rs` (в workspace-корне).
- Утилиты:
  - `WavAudioSource` — подаёт PCM из файла в `Sender<AudioChunk>`, эмулирует реальный микрофон по таймингу.
  - `CollectingEventSink` — собирает все `PipelineEvent` для ассершенов.
- Сценарии:
  - `happy_path_tap`: wav со фразой "огонь" → в итоге `CommandExecuted { schema_id: "fire" }`.
  - `multi_phrase`: wav с двумя фразами подряд → две команды в правильном порядке.
  - `noise_only`: wav только с шумом → нет `FinalText`, нет `CommandExecuted`.
  - `partial_then_final`: хотя бы 1 `PartialText` до `FinalText`.

## Definition of Done

- [ ] Все 4 сценария зелёные локально.
- [ ] Тесты помечены как `#[ignore]` если требуют большие модели; по умолчанию — фикстуры маленькие.
- [ ] В CI есть отдельная job `integration` с нужными моделями (описать как TODO, если моделей нет).
- [ ] Время одного сценария ≤ 30s.
- [ ] `cargo clippy --tests -- -D warnings` чисто.

## Подсказки

- WAV-фикстуры хранить в `mech-comm-rs/tests/fixtures/` (16 кГц mono s16).
- Тайминг подачи чанков ускорить до x10 через "fast clock" в тестовой версии `Clock`.
