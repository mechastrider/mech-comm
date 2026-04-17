# T12 — Audio: устройства, переключение, метрики

**Этап:** 3. Audio capture и VAD
**Ветка:** `rust/t12-audio-device-switching`
**Зависит от:** T11.

## Цель

Расширить `CpalAudioCapture` полноценной поддержкой списка устройств, переключения
во время работы и базовыми метриками (backlog, drop count).

## Область изменений

- `list_devices()` → `Vec<AudioDevice>` (id как индекс по `input_devices()`, имя, is_default).
- `set_device(device_id)` — при активном стриме выполнить плавный перезапуск:
  - остановить текущий stream;
  - открыть новый;
  - при ошибке восстановить прежний и вернуть `AppError::Audio`.
- Метрики:
  - bounded-очередь между audio callback и consumer (`crossbeam-channel::bounded`);
  - счётчик `dropped_chunks`;
  - экспонируется через `AudioCaptureMetrics { captured, dropped, last_rms }` — геттер на структуру.
- Таймаут «молчания» устройства (ни одного чанка N мс) → `PipelineEvent::Error`.

## Definition of Done

- [ ] `list_devices` возвращает стабильные id (воспроизводимый порядок).
- [ ] `set_device` под нагрузкой не теряет callback-ссылки, не вешает поток.
- [ ] Метрики обновляются атомарно, без data race (тест под `--test-threads=4`).
- [ ] Интеграционный тест (`#[ignore]`) проверяет, что после `set_device` сессия продолжает отдавать чанки.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Используем `AtomicU64` для счётчиков, `parking_lot::Mutex` для стрима.
- Можно выделить внутренний `AudioWorker`-актор, чтобы start/stop/set_device шли через канал команд — упрощает тесты.
