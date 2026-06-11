# Архитектура Rust-версии Mech-Comm

Документ описывает актуальную архитектуру desktop-приложения на Rust и бизнес-цели:

- потоковое распознавание речи;
- анализ команд;
- эмуляция клавиш для управления играми;
- GUI для мониторинга и настройки.

## Цели архитектуры

1. Сохранить Clean Architecture и направленность зависимостей внутрь.
2. Изолировать платформенно-зависимые детали (`WinAPI`, аудио backend, STT движок) в инфраструктуре.
3. Сделать заменяемыми ключевые адаптеры: `STT`, `VAD`, `Keyboard`.
4. Упростить тестирование use case через mock-реализации trait-интерфейсов.

## Структура Rust workspace (корень репозитория)

```text
./
├── Cargo.toml                # [workspace] + корневой пакет интеграционных тестов
├── crates/
│   ├── domain/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── entities/
│   │       │   ├── command.rs
│   │       │   ├── recognition_result.rs
│   │       │   └── audio.rs
│   │       └── errors.rs
│   │
│   ├── application/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── ports/                  # trait-контракты
│   │       │   ├── audio_capture.rs
│   │       │   ├── stt_engine.rs
│   │       │   ├── vad.rs
│   │       │   ├── command_analyzer.rs
│   │       │   ├── keyboard_controller.rs
│   │       │   └── config_repository.rs
│   │       ├── dto/
│   │       │   ├── app_config.rs
│   │       │   └── events.rs
│   │       └── use_cases/
│   │           ├── start_listening.rs
│   │           ├── stop_listening.rs
│   │           └── execute_command.rs
│   │
│   ├── infrastructure/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── audio/
│   │       │   └── cpal_capture.rs
│   │       ├── stt/
│   │       │   ├── vosk_adapter.rs
│   │       │   └── faster_whisper_adapter.rs
│   │       ├── vad/
│   │       │   └── silero_vad.rs
│   │       ├── keyboard/
│   │       │   ├── windows_send_input.rs
│   │       │   └── noop_keyboard.rs
│   │       ├── command/
│   │       │   ├── phonetic_analyzer_v3.rs
│   │       │   └── preset_repository.rs
│   │       ├── config/
│   │       │   └── yaml_config_repository.rs
│   │       └── metrics/
│   │           └── recognition_metrics.rs
│   │
│   ├── presentation_desktop/
│   │   ├── Cargo.toml                  # только domain + application (без infrastructure)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── main.rs                 # бинарник mech-comm-ui (демо / UI-only)
│   │       ├── app.rs                  # MechCommApp + тонкий update() (orchestration)
│   │       ├── app_view_state.rs       # AppViewState, SharedViewState, метрики, журнал
│   │       ├── app_ui_command.rs       # AppUiCommand + чистые переходы состояния
│   │       ├── controller.rs           # UiController, EventSink, обработка команд UI
│   │       ├── event_log.rs            # кэш отформатированных строк журнала
│   │       ├── background_job.rs       # общий паттерн фоновых задач
│   │       ├── model_scan.rs           # фоновое сканирование каталога моделей
│   │       ├── model_picker.rs         # виджеты выбора STT-модели
│   │       ├── retro_theme.rs          # тема egui (цвета, виджеты, отрисовка)
│   │       ├── muted_command_cue.rs    # визуальная подсказка mute/unmute
│   │       ├── desktop_system_command_effects.rs
│   │       ├── window_options.rs       # native_options для eframe
│   │       └── ui/                     # egui-модули экрана (без бизнес-логики)
│   │           ├── mod.rs
│   │           ├── top_panel.rs        # title bar, controls, status bar
│   │           ├── side_panel.rs       # настройки, метрики
│   │           ├── central_events.rs   # журнал событий пайплайна
│   │           ├── chrome.rs           # resize handles, modal header, section_box
│   │           ├── modals/
│   │           │   ├── mod.rs
│   │           │   ├── advanced_settings.rs
│   │           │   └── first_run.rs
│   │           └── widgets/
│   │               ├── mod.rs
│   │               └── settings_rows.rs
│   │
│   └── bootstrap/
│       ├── Cargo.toml
│       └── src/main.rs                 # composition root + DI wiring
├── presets/                            # JSON-пресеты (в т.ч. *.default.json в репозитории)
├── tests/                              # интеграционные и parity-тесты workspace
└── docs/                               # markdown-документация проекта
```

## Слои и зависимости

```text
presentation_desktop
        ↓
application  ←  infrastructure (implements ports)
        ↓
domain
```

Правило: `domain` не знает о `application`, `infrastructure`, `presentation`.

## Ключевые доменные типы

Рекомендуется сохранять близкую модель к исходному дизайну продукта:

- `CommandSchema`, `CommandAction` (`KeyPress`, `KeyHold`, `SystemAction`);
- `RecognizedCommand` (что распознано + confidence/score + источник);
- `RecognitionResult` (partial/final текст + тайминг);
- `AudioChunk` (pcm bytes + sample rate + channels + timestamp).

## Контракты (ports) в `application`

Ниже пример сигнатур, на которые ориентироваться.

```rust
pub trait AudioCapture: Send {
    fn start(
        &mut self,
        on_audio: Box<dyn FnMut(AudioChunk) + Send>,
    ) -> Result<(), AppError>;
    fn stop(&mut self) -> Result<(), AppError>;
    fn set_device(&mut self, device: Option<u32>) -> Result<(), AppError>;
    fn list_devices(&self) -> Result<Vec<AudioDevice>, AppError>;
    fn is_listening(&self) -> bool;
}

pub trait VoiceActivityDetector: Send {
    fn process_chunk(&mut self, chunk: AudioChunk) -> VadResult;
    fn reset(&mut self);
}

pub trait SttEngine: Send {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send>,
    ) -> Result<(), AppError>;
    fn process_audio(&mut self, chunk: AudioChunk) -> Result<(), AppError>;
    fn finalize_utterance(&mut self) -> Result<(), AppError>;
    fn stop_streaming(&mut self) -> Result<(), AppError>;
    fn is_streaming(&self) -> bool;
}

pub trait CommandAnalyzer: Send + Sync {
    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand>;
}

pub trait KeyboardController: Send + Sync {
    fn tap(&self, key: &str) -> Result<(), AppError>;
    fn press(&self, key: &str) -> Result<(), AppError>;
    fn release(&self, key: &str) -> Result<(), AppError>;
    fn combo(&self, keys: &[String]) -> Result<(), AppError>;
    fn hold(&self, key: &str, duration_ms: u64) -> Result<(), AppError>;
}

pub trait ConfigRepository: Send + Sync {
    fn load(&self) -> Result<AppConfig, AppError>;
    fn save(&self, config: &AppConfig) -> Result<(), AppError>;
}
```

## Use case слой

Минимальный набор use case:

1. `StartListeningUseCase`
  - запускает `AudioCapture`;
  - прогоняет аудио через `VAD`;
  - передает speech-сегменты в `SttEngine`;
  - на `SPEECH_END` вызывает `finalize_utterance()`.
2. `StopListeningUseCase`
  - останавливает захват и STT;
  - очищает состояние пайплайна.
3. `ExecuteCommandUseCase`
  - переводит `RecognizedCommand.action` в вызов `KeyboardController`.

Рекомендуемый стиль: use case не держит GUI-ссылки, только callbacks/события.

## Потоки и очереди

Базовая модель конкурентности:

- поток GUI;
- поток/колбэк аудиодрайвера (`cpal`);
- воркер STT;
- необязательный воркер командного анализа (если потребуется разгрузка GUI).

Передача данных:

- `crossbeam-channel` для sync-пайплайна с низкими накладными расходами;
- или `tokio::sync::mpsc`, если принято решение строить runtime вокруг Tokio.

Для первой версии проще не смешивать две модели одновременно: выбрать одну.

## Инфраструктурные реализации

### Audio

- `cpal_capture.rs`: инициализация входного устройства, chunking PCM, device switching.

### VAD

- `silero_vad.rs`: адаптер + буфер pre-roll (`pre_buffer_duration_ms`) и конечный автомат состояний.

### STT

- `vosk_adapter.rs`: обертка над Vosk API (FFI или subprocess adapter).
- `faster_whisper_adapter.rs`: отдельная реализация с единым интерфейсом `SttEngine`.

### Keyboard (Windows)

- `windows_send_input.rs`: основной адаптер через WinAPI `SendInput`.
- режимы: `tap`, `press/release`, `hold`, `combo`.
- предпочтительно поддержать scan codes как режим по умолчанию для игровых профилей.

### Config

- `yaml_config_repository.rs`: загрузка/сохранение конфигурации через `serde_yaml`.

## Presentation слой

`presentation_desktop` — egui/eframe GUI. Зависит только от `domain` и `application`; **не** импортирует `infrastructure` (оркестрация пресетов, merge схем и т.п. — в `LoadPresetUseCase` и портах application).

### Разделение ответственности

| Модуль | Роль |
|--------|------|
| `app.rs` | `MechCommApp`: один кадр `update()` — snapshot состояния, вызов панелей, модалок, делегирование в `UiController` |
| `app_view_state.rs` | View model: `AppViewState`, `SharedViewState` (`RwLock`), метрики, стадии пайплайна, черновики модалок |
| `app_ui_command.rs` | `AppUiCommand` + чистые функции переходов (открытие модалок, persist фильтра, apply/discard) |
| `controller.rs` | `UiController`: use case (`Start`/`Stop`/`Execute`/`LoadPreset`/`Settings`), `EventSink`, фоновый процессор событий |
| `ui/*` | Отрисовка egui: панели, модалки, виджеты; без прямых вызовов infrastructure |
| `event_log.rs`, `model_scan.rs` | Кэши и фоновая работа, снижающие нагрузку на UI-поток |

### Поток данных (GUI)

```text
bootstrap (composition root)
    → UiController + SharedViewState
    → MechCommApp::update()
        → UiFrameSnapshot::capture (одно чтение RwLock за кадр)
        → ui::* (рендер по snapshot)
        → UiController::handle(AppUiCommand) на действия пользователя
    → spawn_event_processor: PipelineEvent → push_event / execute
```

### Правила зависимостей presentation

1. **Разрешено:** `mech-comm-domain`, `mech-comm-application` (dto, ports, use_cases).
2. **Запрещено:** `mech-comm-infrastructure` и прямые вызовы WinAPI, cpal, vosk, STT FFI.
3. Пресеты и STT grammar: только через `LoadPresetUseCase` и порты (`PresetRepository`, `PresetComposition` в application; реализация — в infrastructure, wiring — в bootstrap).
4. Платформенные эффекты системных команд (mute cue и т.д.): trait `SystemCommandEffects` из application; desktop-реализация в `desktop_system_command_effects.rs`, без infrastructure.

Важно: никакой прямой WinAPI/STT/файловой логики пресетов в UI crate.

## Composition Root (`bootstrap`)

`main.rs` отвечает за сборку зависимостей:

1. загрузка конфига;
2. создание инфраструктурных адаптеров;
3. создание use case;
4. запуск GUI + wiring событий;
5. настройка логирования (`tracing_subscriber`) и panic hook.

## Маппинг Python -> Rust (ориентир)


| Python                          | Rust (target)                          |
| ------------------------------- | -------------------------------------- |
| `src/domain/entities/*`         | `crates/domain/src/entities/*`         |
| `src/application/interfaces/*`  | `crates/application/src/ports/*`       |
| `src/application/use_cases/*`   | `crates/application/src/use_cases/*`   |
| `src/infrastructure/audio/*`    | `crates/infrastructure/src/audio/*`    |
| `src/infrastructure/stt/*`      | `crates/infrastructure/src/stt/*`      |
| `src/infrastructure/vad/*`      | `crates/infrastructure/src/vad/*`      |
| `src/infrastructure/keyboard/*` | `crates/infrastructure/src/keyboard/*` |
| `src/presentation/*`            | `crates/presentation_desktop/src/*`    |
| `main.py`                       | `crates/bootstrap/src/main.rs`         |


## Тестирование в Rust

Минимум:

- unit-тесты в `domain` и `application` (mock traits);
- integration-тесты пайплайна `VAD -> STT finalize -> analyzer -> execute`;
- smoke-тесты keyboard adapter (где возможно безопасно);
- snapshot/contract-тесты для загрузки preset и config.

Полезные crates:

- `mockall` (или hand-written fake implementations),
- `proptest` для property-based тестов анализатора,
- `rstest` для параметризованных сценариев.

## План первой технической итерации

1. Поднять workspace и пустые crates.
2. Перенести доменные типы и use case интерфейсы.
3. Реализовать `KeyboardController` через `SendInput`.
4. Реализовать `AudioCapture` (cpal) + заглушку STT.
5. Подключить реальный STT-адаптер.
6. Поднять минимальный GUI с индикацией и журналом.
7. Сравнить сценарии с Python-версией на одном наборе голосовых тест-кейсов.

## Критерии "архитектура готова к расширению"

- добавление нового STT без изменений use case;
- добавление нового GUI-фреймворка без изменений domain/application;
- минимум platform-specific кода за пределами `infrastructure::keyboard`;
- наличие автоматических тестов на ключевые use case и контракты ports.

