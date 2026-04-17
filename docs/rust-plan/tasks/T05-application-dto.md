# T05 — Application: DTO (AppConfig, события)

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t05-application-dto`
**Зависит от:** T02, T03.

## Цель

Ввести структуры конфигурации и событий пайплайна, которыми пользуются use case
и presentation-слой.

## Область изменений

`crates/application/src/dto/`:

- `app_config.rs`
  - `AppConfig { audio, vad, stt, keyboard, active_preset_id }`
  - `AudioConfig { device_id, sample_rate, channels, frame_ms }`
  - `VadConfig { threshold, pre_buffer_ms, min_speech_ms, min_silence_ms }`
  - `SttConfig { engine: SttEngineKind, model_path, language }`
  - `KeyboardConfig { mode: KeyInputMode (VK/ScanCode), default_delay_ms, profile: Option<String> }`
- `events.rs`
  - `enum PipelineEvent`:
    - `AudioStarted { device: String }`
    - `AudioStopped`
    - `SpeechStart { at_ms: u64 }`
    - `SpeechEnd { at_ms: u64 }`
    - `PartialText { text }`
    - `FinalText { text, latency_ms: u64 }`
    - `CommandRecognized { schema_id, confidence }`
    - `CommandExecuted { schema_id, action: String }`
    - `Error { source: String, context: String }`

`serde::{Serialize, Deserialize}` на все DTO, feature-flag не делать — serde обязателен.

## Definition of Done

- [ ] Добавлен `serde = { version = "1", features = ["derive"] }` в `application/Cargo.toml`.
- [ ] Все DTO реализуют `Debug`, `Clone`, `Serialize`, `Deserialize`.
- [ ] Юнит-тест roundtrip (JSON) на `AppConfig` и `PipelineEvent`.
- [ ] `cargo clippy -p application -- -D warnings` чисто.

## Подсказки

- YAML-сериализацию подключаем в T18 (config repo) — здесь только structs.
- Не допускать дубля полей с domain — если типу есть место в domain, он ссылается туда.
