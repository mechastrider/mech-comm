# T11 — Audio: `cpal`-адаптер захвата

**Этап:** 3. Audio capture и VAD
**Ветка:** `rust/t11-audio-cpal`
**Зависит от:** T04.

## Цель

Реализовать `CpalAudioCapture` — адаптер порта `AudioCapture` на базе `cpal`.

## Область изменений

`crates/infrastructure/src/audio/cpal_capture.rs`:

- Зависимость `cpal = "0.15"` (проверить актуальную stable-версию).
- `pub struct CpalAudioCapture { stream: Option<Stream>, config: StreamConfig, ... }`.
- `start(on_audio)`:
  - выбор host/device (по `device_id` или дефолтное);
  - построение `StreamConfig` (моно, 16 кГц — согласовать с VAD/STT);
  - resampling (если устройство не отдаёт 16 кГц) — через `rubato` (добавить позже, пока требовать 16k).
  - callback преобразует `&[f32]` → `i16` PCM → `AudioChunk` → `on_audio`.
- `stop()`: `drop(stream.take())`.
- `is_listening()`: по состоянию поля `stream`.
- Обработка `StreamError` в отдельном callback → `tracing::error!` + (опц.) очередь `PipelineEvent::Error`.

## Definition of Done

- [ ] Запуск/остановка потока без panic'ов.
- [ ] Callback вызывается с непустыми чанками в ручном smoke-тесте (`#[ignore]`).
- [ ] Корректное поведение при отсутствии входных устройств (возврат `AppError::Audio`).
- [ ] Unit-тесты на конверсию f32 → i16 (клиппинг на границах).
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Размер чанка согласовать с VAD (`frame_ms` в `VadConfig`), обычно 20–30 мс.
- Конверсия: `(sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16`.
- `cpal::Stream` — `!Send` на некоторых платформах; держать стрим в том же потоке, что и `start/stop`.
