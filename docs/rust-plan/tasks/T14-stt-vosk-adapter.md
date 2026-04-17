# T14 — STT: Vosk adapter (streaming)

**Этап:** 4. STT adapter
**Ветка:** `rust/t14-stt-vosk-adapter`
**Зависит от:** T04.

## Цель

Реализовать адаптер `VoskSttEngine` порта `SttEngine`.

## Область изменений

`crates/infrastructure/src/stt/vosk_adapter.rs`:

- Зависимость: `vosk = "0.3"` (FFI-биндинги). Путь к модели — из `SttConfig.model_path`.
- `pub struct VoskSttEngine { recognizer: Recognizer, on_result: Option<Box<...>>, ... }`.
- `start_streaming(on_result)`:
  - проверяет, что модель подгружена (lazy init на `new(config)`);
  - сохраняет callback.
- `process_audio(chunk)`:
  - конверсия `&[i16]` → `&[u8]` (little-endian).
  - `AcceptWaveform(...)`:
    - `true` → `result()` → `RecognitionResult { is_final: true }` → `on_result(...)`.
    - `false` → `partial_result()` → `RecognitionResult { is_final: false }`.
- `finalize_utterance()`: `recognizer.final_result()` → `on_result`.
- `stop_streaming()`: drop callback, `recognizer.reset()`.

## Definition of Done

- [ ] Успешный запуск с dummy-моделью (tiny) на CI-фикстурах.
- [ ] Ошибки FFI (модель не загружена, пустой аудио) возвращают `AppError::Stt` с контекстом.
- [ ] Юнит-тесты на парсинг JSON-ответов Vosk (partial/final).
- [ ] Интеграционный тест (`#[ignore]`): прогон WAV-файла → итоговый текст совпадает с ожидаемым.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Vosk выдаёт JSON — парсим через `serde_json`, чтобы не тащить свою модель.
- Модель держим в `Arc<Model>` чтобы можно было создавать новые `Recognizer` без релоада.
- Vosk — sync API; в use case оборачиваем вызов в отдельный поток (см. T23).
