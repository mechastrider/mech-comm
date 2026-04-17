# T06 — Application: скелеты use case

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t06-application-usecases-skeleton`
**Зависит от:** T04, T05.

## Цель

Собрать скелеты use case, через которые будет проходить пайплайн, без реальной логики
внутри адаптеров.

## Область изменений

`crates/application/src/use_cases/`:

- `start_listening.rs` — `StartListeningUseCase`
  - входы (DI): `Arc<Mutex<dyn AudioCapture>>`, `Arc<Mutex<dyn VoiceActivityDetector>>`,
    `Arc<Mutex<dyn SttEngine>>`, `Sender<PipelineEvent>`.
  - метод `execute(&self) -> AppResult<()>`.
- `stop_listening.rs` — `StopListeningUseCase` (зеркально).
- `execute_command.rs` — `ExecuteCommandUseCase`
  - входы: `Arc<dyn KeyboardController>`, `Arc<dyn CommandAnalyzer>`, `active_preset`.
  - метод `execute(&self, text: &str) -> AppResult<Vec<CommandExecution>>`.

Сигнатуры — стабильные. Внутри — stub с возвратом `Ok(())`/пустого вектора, но с корректным
wiring на подаваемые порты (чтобы при замене заглушки всё работало).

## Definition of Done

- [ ] Все три use case компилируются и имеют конструкторы `::new(...)`.
- [ ] Unit-тесты с fake-реализациями портов, проверяющие:
  - что `start_listening` вызывает `audio.start()` и `stt.start_streaming()`;
  - что `stop_listening` вызывает `audio.stop()` и `stt.stop_streaming()`;
  - что `execute_command` передаёт текст в `analyzer` и на каждую распознанную команду
    вызывает соответствующий метод `KeyboardController`.
- [ ] Нет прямого доступа к реальной инфраструктуре — только порты.
- [ ] `cargo clippy -p application -- -D warnings` чисто.

## Подсказки

- `Arc<Mutex<..>>` для stateful-портов (capture/vad/stt), `Arc<..>` для stateless (analyzer/keyboard).
- Сигнал `SPEECH_END` сейчас просто проксируется в `stt.finalize_utterance()` — реальный пайплайн склеится в T23.
