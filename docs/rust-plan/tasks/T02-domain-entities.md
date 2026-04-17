# T02 — Domain: сущности и value-объекты

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t02-domain-entities`
**Зависит от:** T01.

## Цель

Перенести ключевые доменные типы из Python-прототипа в crate `domain`.

## Область изменений

Создать в `crates/domain/src/entities/`:

- `command.rs`
  - `CommandSchema` (id, фразы-синонимы, `CommandAction`, приоритет, описание).
  - `CommandAction`: `KeyPress { key }`, `KeyHold { key, duration_ms }`, `Combo { keys }`, `SystemAction { name }`.
- `recognition_result.rs`
  - `RecognitionResult { text, is_final, started_at, ended_at, latency_from_end_ms }`.
  - `RecognizedCommand { schema_id, confidence, source_text }`.
- `audio.rs`
  - `AudioChunk { samples: Vec<i16>, sample_rate: u32, channels: u16, timestamp_ms: u64 }`.
  - `AudioDevice { id, name, is_default }`.

Плюс `lib.rs` реэкспортирует публичные типы.

## Не делаем

- Traits/ports — это задача T04.
- Сериализацию через `serde` добавляет T05/T17 (где нужно).
- Ошибки — отдельная задача T03.

## Definition of Done

- [ ] Все типы реализуют `Debug`, `Clone` (где это уместно), `PartialEq` (для value-объектов).
- [ ] Unit-тесты на инварианты (напр. `CommandAction::KeyHold::duration_ms > 0`, если введён инвариант).
- [ ] `cargo clippy -p domain -- -D warnings` чисто.
- [ ] Нет зависимостей на `std::fs`, WinAPI, сеть, аудио — только `std`/`alloc`.

## Подсказки

- Внутри domain избегать `anyhow`/`thiserror` в публичном API — только собственные типы.
- Для `duration_ms` использовать `u64` (в миллисекундах) — единообразно с Python-прототипом.
- Не вводить Windows-specific key codes в domain — только строковые идентификаторы клавиш.
