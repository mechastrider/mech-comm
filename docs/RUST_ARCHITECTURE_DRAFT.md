# Архитектура Rust-версии Mech-Comm

Документ описывает актуальную архитектуру desktop-приложения на Rust и бизнес-цели:

- потоковое распознавание речи;
- анализ команд;
- эмуляция клавиш для управления играми;
- GUI для мониторинга и настройки.

> **Актуальность:** дерево модулей ниже синхронизировано с репозиторием (2026-06). Сигнатуры trait в разделе «Контракты» — упрощённые примеры, не исчерпывающий список портов.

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
│   │       │   ├── mod.rs
│   │       │   ├── audio.rs
│   │       │   ├── command.rs
│   │       │   ├── recognition_result.rs
│   │       │   └── vad.rs
│   │       └── errors.rs
│   │
│   ├── application/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── command_grammar.rs
│   │       ├── ports/                  # trait-контракты
│   │       │   ├── audio_capture.rs
│   │       │   ├── clock.rs
│   │       │   ├── command_analyzer.rs
│   │       │   ├── config_repository.rs
│   │       │   ├── event_sink.rs
│   │       │   ├── gated_command_analyzer.rs
│   │       │   ├── keyboard_controller.rs
│   │       │   ├── memory_config_repository.rs
│   │       │   ├── preset_composition.rs
│   │       │   ├── preset_repository.rs
│   │       │   ├── risky_settings_executor.rs
│   │       │   ├── stt_engine.rs
│   │       │   ├── system_command_effects.rs
│   │       │   └── vad.rs
│   │       ├── dto/
│   │       │   ├── app_config.rs
│   │       │   ├── command_execution.rs
│   │       │   ├── events.rs
│   │       │   ├── settings_policy.rs
│   │       │   └── settings_state.rs
│   │       └── use_cases/
│   │           ├── execute_command.rs
│   │           ├── load_preset.rs
│   │           ├── manage_settings.rs
│   │           ├── start_listening.rs
│   │           └── stop_listening.rs
│   │
│   ├── infrastructure/
│   │   ├── Cargo.toml                  # опциональные features: vosk, sherpa, whisper
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── audio/
│   │       │   └── cpal_capture.rs
│   │       ├── stt/                    # за feature-флагами
│   │       │   ├── vosk_adapter.rs
│   │       │   ├── sherpa_adapter.rs
│   │       │   └── whisper_adapter.rs
│   │       ├── vad/
│   │       │   └── silero_vad.rs
│   │       ├── keyboard/
│   │       │   ├── windows_send_input.rs
│   │       │   ├── noop_keyboard.rs
│   │       │   └── logging_keyboard.rs
│   │       ├── command/
│   │       │   ├── phonetic_analyzer_v3/   # анализатор + подмодули
│   │       │   ├── preset_composition.rs
│   │       │   ├── preset_repository.rs
│   │       │   └── system_commands.rs
│   │       └── config/
│   │           ├── yaml_config_repository.rs
│   │           └── memory_config_repository.rs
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
│   │       ├── retro_theme/            # тема egui (цвета, виджеты, отрисовка)
│   │       │   ├── mod.rs
│   │       │   ├── theme.rs            # палитра, init, ButtonAccent
│   │       │   ├── widgets.rs          # кастомные виджеты egui
│   │       │   └── paint.rs            # отрисовка краёв, scanlines, paint-хелперы
│   │       ├── muted_command_cue.rs    # визуальная подсказка mute/unmute
│   │       ├── desktop_system_command_effects.rs
│   │       ├── window_options.rs       # native_options для eframe
│   │       ├── controller_test_support.rs  # #[cfg(test)] — хелперы для unit-тестов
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
│       └── src/
│           ├── main.rs                 # production composition root + DI wiring
│           ├── dev_diagnostics.rs
│           └── risky_executor.rs       # RiskySettingsExecutor для apply из UI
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

Полный список модулей — в дереве workspace выше. Помимо примеров ниже, в `ports/` также: `Clock`, `EventSink`, `GatedCommandAnalyzer`, `PresetRepository`, `PresetComposition`, `RiskySettingsExecutor`, `SystemCommandEffects`, `MemoryConfigRepository`.

Ниже пример сигнатур ключевых портов пайплайна.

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

Актуальные use case в `application/src/use_cases/`:

1. `StartListeningUseCase` — `AudioCapture` → `VAD` → `SttEngine`; на `SPEECH_END` вызывает `finalize_utterance()`.
2. `StopListeningUseCase` — останавливает захват и STT, очищает состояние пайплайна.
3. `ExecuteCommandUseCase` — `RecognizedCommand.action` → `KeyboardController` (+ gate, system commands).
4. `LoadPresetUseCase` — загрузка пресета, merge с system commands, обновление STT grammar через порты.
5. `SettingsUseCase` (`manage_settings.rs`) — черновик/активный конфиг, debounced persist, apply risky settings.

Рекомендуемый стиль: use case не держит GUI-ссылки, только callbacks/события (`EventSink`).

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

За Cargo features (`vosk`, `sherpa`, `whisper`):

- `vosk_adapter.rs` — Vosk API (FFI);
- `sherpa_adapter.rs` — Sherpa-ONNX;
- `whisper_adapter.rs` — Whisper/ONNX.

Все реализуют единый порт `SttEngine`.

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
| `event_log.rs` | Предформатирование строк журнала, кэш для copy/filter |
| `model_scan.rs`, `background_job.rs` | Фоновое сканирование `./models` (worker thread, не UI thread) |
| `model_picker.rs` | Виджеты выбора STT/VAD модели в модалках |
| `retro_theme/` | Тема egui: `theme.rs` (палитра), `widgets.rs` (виджеты), `paint.rs` (отрисовка) |
| `muted_command_cue.rs` | Визуальная подсказка mute/unmute |
| `desktop_system_command_effects.rs` | Реализация `SystemCommandEffects` для desktop |
| `window_options.rs` | `native_options` для eframe |
| `main.rs` | Standalone binary `mech-comm-ui` (см. Composition Root) |

### Поток данных (GUI)

```text
composition root (bootstrap или presentation_desktop/main.rs)
    → UiController + SharedViewState
    → MechCommApp::update()
        → UiFrameSnapshot::capture (одно чтение RwLock за кадр)
        → ui::* (рендер по snapshot)
        → UiController::handle(AppUiCommand) на действия пользователя
    → spawn_event_processor: PipelineEvent → push_event / execute
```

### Правила зависимостей presentation

1. **Разрешено:** `mech-comm-domain`, `mech-comm-application` (dto, ports, use_cases).
2. **Запрещено:** `mech-comm-infrastructure`; прямые вызовы WinAPI, cpal, vosk, STT FFI; загрузка/merge пресетов и обновление grammar вне use case.
3. **Допустимый UI-only I/O** (не preset pipeline): проверка `Path::exists` для индикатора статуса модели (`controller.rs`); сканирование `./models` для подсказок в picker (`model_scan.rs` на фоновом воркере, не в `App::update`). Это presentation-level discovery, не бизнес-логика пресетов.
4. Пресеты и STT grammar: только через `LoadPresetUseCase` и порты (`PresetRepository`, `PresetComposition` в application; реализация — в infrastructure, wiring — в bootstrap).
5. Платформенные эффекты системных команд (mute cue и т.д.): trait `SystemCommandEffects` из application; desktop-реализация в `desktop_system_command_effects.rs`, без infrastructure.

## Composition Root

Два entry point; production path — **bootstrap**.

| Binary | Crate | Назначение |
|--------|-------|------------|
| `mech-comm` | `bootstrap` | Production: реальные/ fake адаптеры, YAML config, `--fake` для CI/dev |
| `mech-comm-ui` | `presentation_desktop` | Standalone demo: inline noop-адаптеры в `main.rs`, in-memory config |

`bootstrap/src/main.rs` отвечает за сборку зависимостей:

1. загрузка конфига (`YamlConfigRepository` или `MemoryConfigRepository` при `--fake`);
2. создание инфраструктурных адаптеров (`InfrastructurePresetComposition`, STT/VAD/audio/keyboard);
3. создание use case и `UiController`;
4. запуск GUI (`MechCommApp`) + wiring событий (`ChannelEventSink`, `spawn_event_processor`);
5. настройка логирования (`tracing_subscriber`) и panic hook.

`presentation_desktop/src/main.rs` дублирует wiring с noop-реализациями портов — удобно для UI-only smoke без полного bootstrap; при изменении DI синхронизировать оба пути или вынести shared builder (см. backlog TD-GUI-010).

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

