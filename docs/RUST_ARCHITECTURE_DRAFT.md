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
│   │       │   ├── profile_composition.rs
│   │       │   ├── profile_repository.rs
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
│   │           ├── load_profile.rs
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
│   │       │   ├── profile_composition.rs
│   │       │   ├── profile_repository.rs
│   │       │   └── system_commands.rs
│   │       └── config/
│   │           ├── yaml_config_repository.rs
│   │           └── memory_config_repository.rs
│   │
│   ├── presentation_core/              # framework-agnostic UI-логика (без GUI-зависимостей)
│   │   ├── Cargo.toml                  # только domain + application (без egui/tauri)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── app_view_state.rs       # AppViewState, SharedViewState, метрики, журнал
│   │       ├── app_ui_command.rs       # AppUiCommand + чистые переходы состояния
│   │       ├── controller.rs           # UiController, EventSink, обработка команд UI + snapshot_dto()
│   │       ├── snapshot_dto.rs         # сериализуемые DTO для IPC-снапшота
│   │       ├── event_log.rs            # кэш отформатированных строк журнала
│   │       ├── background_job.rs       # общий паттерн фоновых задач
│   │       ├── model_scan.rs           # фоновое сканирование каталога моделей
│   │       ├── muted_command_cue.rs    # звуковая подсказка mute/unmute (beep)
│   │       ├── desktop_system_command_effects.rs
│   │       ├── problem_report.rs       # запись STT problem report (FS/JSON)
│   │       ├── recoverable_error.rs
│   │       └── controller_test_support.rs  # #[cfg(test)] — хелперы для unit-тестов
│   │
│   ├── presentation_tauri/             # Tauri v2 + React/Vite оболочка (исключён из workspace)
│   │   ├── Cargo.toml                  # tauri + presentation_core + application + domain
│   │   ├── tauri.conf.json             # окно 900x600/min600x400, decorations:false, иконки
│   │   ├── build.rs                    # tauri_build::build()
│   │   ├── capabilities/               # разрешения окна (min/max/close/drag)
│   │   ├── icons/                      # icon.ico/icon.icns + png-размеры
│   │   ├── src/
│   │   │   ├── lib.rs                  # run(controller): Builder + manage + invoke_handler
│   │   │   ├── state.rs                # AppState { controller }
│   │   │   ├── commands.rs             # #[tauri::command] обёртки (1:1 к AppUiCommand)
│   │   │   └── bin/                    # mech-comm-tauri — frontend-only демо с noop-адаптерами
│   │   └── ui/                         # React + Vite фронтенд
│   │       ├── package.json, vite.config.ts, tsconfig.json
│   │       └── src/
│   │           ├── App.tsx, main.tsx, store.ts, api.ts, types.ts, draft.ts
│   │           ├── cockpit.css         # портированный retro-cockpit стиль (палитра verbatim)
│   │           └── components/         # Titlebar, TopControls, EventLog, SidePanel,
│   │               │                   # StatusBar, AudioScope, Lamp, Gauge, Modal,
│   │               └── …               # AdvancedSettingsModal, FirstRunModal, ErrorBanner
│   │
│   └── bootstrap/
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs                 # production composition root + DI wiring
│           ├── dev_diagnostics.rs
│           └── risky_executor.rs       # RiskySettingsExecutor для apply из UI
├── profiles/                            # JSON-профили (в т.ч. *.default.json в репозитории)
├── tests/                              # интеграционные и parity-тесты workspace
└── docs/                               # markdown-документация проекта
```

## Слои и зависимости

```text
presentation_tauri  →  presentation_core
        ↓                      ↓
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

Полный список модулей — в дереве workspace выше. Помимо примеров ниже, в `ports/` также: `Clock`, `EventSink`, `GatedCommandAnalyzer`, `ProfileRepository`, `ProfileComposition`, `RiskySettingsExecutor`, `SystemCommandEffects`, `MemoryConfigRepository`.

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
4. `LoadProfileUseCase` — загрузка профиля, merge с system commands, обновление STT grammar через порты.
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

Разделён на два crate:

- **`presentation_core`** — framework-agnostic UI-логика (контроллер, view-state, журнал, DTO снапшота). Зависит только от `domain` и `application`; **не** импортирует ни `infrastructure`, ни GUI-фреймворк. Тестируется обычным `cargo test -p mech-comm-presentation-core` без Node/webview.
- **`presentation_tauri`** — Tauri v2 + React/Vite оболочка: тонкие `#[tauri::command]`-обёртки над `UiController` и фронтенд в `ui/`. Исключён из workspace (нужны Node и встроенный фронтенд).

Ни один из них не импортирует `infrastructure` (оркестрация профилей, merge схем и т.п. — в `LoadProfileUseCase` и портах application).

### Разделение ответственности (`presentation_core`)

| Модуль | Роль |
|--------|------|
| `app_view_state.rs` | View model: `AppViewState`, `SharedViewState` (`RwLock`), метрики, стадии пайплайна, черновики модалок |
| `app_ui_command.rs` | `AppUiCommand` + чистые функции переходов (открытие модалок, persist фильтра, apply/discard) |
| `controller.rs` | `UiController`: use case (`Start`/`Stop`/`Execute`/`LoadProfile`/`Settings`), `EventSink`, фоновый процессор событий, `snapshot_dto()` |
| `snapshot_dto.rs` | Сериализуемые DTO (`UiSnapshotDto`, `MetricsDto`, `LogLineDto`) — снапшот view-state через IPC-границу |
| `event_log.rs` | Предформатирование строк журнала, кэш для copy/filter |
| `model_scan.rs`, `background_job.rs` | Фоновое сканирование `./models` (worker thread); `model_scan::tick` возвращает «changed: bool» (без egui-репейнта) |
| `muted_command_cue.rs` | Звуковая подсказка mute/unmute (beep) |
| `desktop_system_command_effects.rs` | Реализация `SystemCommandEffects` для desktop |
| `problem_report.rs`, `recoverable_error.rs` | STT problem report (FS/JSON), типы восстановимых ошибок |

### Tauri-оболочка (`presentation_tauri`)

| Часть | Роль |
|-------|------|
| `src/lib.rs` | `run(controller)`: строит `tauri::Builder`, `.manage(AppState)`, регистрирует команды, запускает loop |
| `src/state.rs` | `AppState { controller: Arc<UiController> }` |
| `src/commands.rs` | `#[tauri::command]`-обёртки 1:1 к `AppUiCommand`/методам контроллера; `get_snapshot() -> UiSnapshotDto`, `tick()`, `now_secs` считается на стороне Rust |
| `ui/` | React + Vite: poll-цикл (`tick` + `get_snapshot` на адаптивном интервале), локальные draft-ы модалок, `cockpit.css` (стиль portирован 1:1) |
| `tauri.conf.json`, `capabilities/`, `icons/` | Окно без OS-хрома, разрешения титлбара, иконки бандла |

### Поток данных (GUI)

```text
composition root (bootstrap)
    → UiController + SharedViewState
    → presentation_tauri::run(controller)
        фронтенд (poll-цикл ~30fps active / ~4fps idle):
            → invoke('tick')              # tick_settings_persist + poll_apply_job + refresh_metrics
            → invoke('get_snapshot')      # UiController::snapshot_dto (одно чтение RwLock)
            → рендер React по снапшоту
            → invoke(<команда>)           # действия пользователя → UiController::handle(AppUiCommand)
    → spawn_event_processor: PipelineEvent → push_event / execute (единственный мутатор AppViewState)
```

### Правила зависимостей presentation

1. **Разрешено:** `mech-comm-domain`, `mech-comm-application` (dto, ports, use_cases).
2. **Запрещено:** `mech-comm-infrastructure`; прямые вызовы WinAPI, cpal, vosk, STT FFI; загрузка/merge профилей и обновление grammar вне use case.
3. **Допустимый UI-only I/O** (не profile pipeline): проверка `Path::exists` для индикатора статуса модели (`controller.rs`); сканирование `./models` для подсказок в picker (`model_scan.rs` на фоновом воркере, не в poll-цикле). Это presentation-level discovery, не бизнес-логика профилей.
4. Профили и STT grammar: только через `LoadProfileUseCase` и порты (`ProfileRepository`, `ProfileComposition` в application; реализация — в infrastructure, wiring — в bootstrap).
5. Платформенные эффекты системных команд (mute cue и т.д.): trait `SystemCommandEffects` из application; desktop-реализация в `desktop_system_command_effects.rs`, без infrastructure.

## Composition Root

Два entry point; production path — **bootstrap**.

| Binary | Crate | Назначение |
|--------|-------|------------|
| `mech-comm` | `bootstrap` | Production: реальные/ fake адаптеры, YAML config, `--fake` для CI/dev |
| `mech-comm-tauri` | `presentation_tauri` | Frontend-only demo: inline noop-адаптеры, in-memory config (для UI-only smoke) |

`bootstrap/src/main.rs` отвечает за сборку зависимостей:

1. загрузка конфига (`YamlConfigRepository` или `MemoryConfigRepository` при `--fake`);
2. создание инфраструктурных адаптеров (`InfrastructureProfileComposition`, STT/VAD/audio/keyboard);
3. создание use case и `UiController`;
4. wiring событий (`ChannelEventSink`, `spawn_event_processor`) и запуск GUI через `presentation_tauri::run(controller)`;
5. настройка логирования (`tracing_subscriber`) и panic hook.

`presentation_tauri/src/bin` дублирует wiring с noop-реализациями портов — удобно для UI-only smoke без полного bootstrap; при изменении DI синхронизировать оба пути или вынести shared builder (см. backlog TD-GUI-010).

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
| `src/presentation/*`            | `crates/presentation_core/src/*` + `crates/presentation_tauri/*` |
| `main.py`                       | `crates/bootstrap/src/main.rs`         |


## Тестирование в Rust

Минимум:

- unit-тесты в `domain` и `application` (mock traits);
- integration-тесты пайплайна `VAD -> STT finalize -> analyzer -> execute`;
- smoke-тесты keyboard adapter (где возможно безопасно);
- snapshot/contract-тесты для загрузки profile и config.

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

