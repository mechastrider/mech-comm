# T15 — STT: partial/final и `finalize_utterance`

**Этап:** 4. STT adapter
**Ветка:** `rust/t15-stt-streaming-events`
**Зависит от:** T14, T13.

## Цель

Склеить STT с VAD: по событию `SpeechEnd` из VAD вызывается `finalize_utterance`, а partial-результаты
доставляются в UI отдельным событием `PartialText`.

## Область изменений

- `crates/application/src/use_cases/start_listening.rs`: внутри основного цикла добавить реакцию на `VadResult`:
  - `SpeechStart { pre_audio }` → отправить pre-audio в STT, затем продолжающие чанки.
  - `SpeechEnd` → `stt.finalize_utterance()`.
- Преобразование `RecognitionResult` → `PipelineEvent::{PartialText, FinalText}`.
- Тайминг:
  - `FinalText.latency_ms` = now - `SpeechEnd.at_ms` (fail-safe: не отрицательный, иначе 0).
- Унификация для любого `SttEngine` — не специфично для Vosk.

## Definition of Done

- [ ] Тест use case с fake-VAD и fake-STT: после события `SpeechEnd` вызывается `finalize_utterance` ровно 1 раз.
- [ ] Partial-результаты доходят до `Sender<PipelineEvent>` в порядке поступления.
- [ ] `latency_ms` неотрицательный в 100% прогонов fuzz-теста.
- [ ] `cargo clippy -p application -- -D warnings` чисто.

## Подсказки

- В тестах время берём из инъектируемого `Clock` trait (`fn now_ms(&self) -> u64`), в проде — `std::time::Instant`.
- `Sender<PipelineEvent>` лучше сделать `Arc<dyn EventSink>` — упрощает мокинг.
