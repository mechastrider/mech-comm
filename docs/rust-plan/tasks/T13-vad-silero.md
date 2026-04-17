# T13 — VAD: Silero-адаптер с pre-buffer

**Этап:** 3. Audio capture и VAD
**Ветка:** `rust/t13-vad-silero`
**Зависит от:** T04, T11.

## Цель

Реализовать адаптер `SileroVad` порта `VoiceActivityDetector` с pre-buffer'ом и
конечным автоматом `Silence → Speech → Silence`.

## Область изменений

`crates/infrastructure/src/vad/silero_vad.rs`:

- Зависимость: `ort` (ONNX Runtime) или `tract-onnx`. Выбор зафиксировать в коммите
  и описать в модуле.
- Модель silero-vad v4 — путь берём из `VadConfig` (если нет — падаем с `AppError::Vad`).
- Параметры из `VadConfig`:
  - `threshold` (0.0–1.0);
  - `pre_buffer_ms` — кольцевой буфер, который отдаётся вместе с первой речевой фразой;
  - `min_speech_ms`, `min_silence_ms` — гистерезис переходов.
- API:
  - `process_chunk(chunk)` возвращает `VadResult::{Silence, SpeechStart{pre_audio: Vec<AudioChunk>}, SpeechContinue, SpeechEnd}`.
  - `reset()` сбрасывает state machine и буфер.

## Definition of Done

- [ ] Unit-тесты на синтетических сигналах (тишина, синус 300 Гц, шум):
  - тишина → только `Silence`;
  - синус+тишина → `SpeechStart → SpeechContinue* → SpeechEnd`;
  - короткие «щелчки» короче `min_speech_ms` игнорируются.
- [ ] Pre-buffer корректно конкатенируется в итоговое аудио для STT (unit-тест на длину в ms).
- [ ] Производительность: `process_chunk` не аллоцирует в hot path (`#[bench]`-тест или ручной замер).
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Silero ожидает 16 кГц моно. Если вход другой — либо возвращаем `InvalidArgument`, либо ресэмплим (позже).
- Кольцевой буфер держим на `VecDeque<AudioChunk>` с ограничением по сумме `timestamp_ms`.
