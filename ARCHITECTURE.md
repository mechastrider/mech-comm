# Архитектура приложения mech-comm

## Обзор

Приложение для голосового управления играми, построенное на принципах чистой архитектуры и ООП. Распознаёт речь (Vosk + VAD), сопоставляет фразы с командами (PhoneticCommandAnalyzer) и эмулирует нажатия клавиш (pynput).

## Основные компоненты

### 1. Domain Layer (Доменный слой)
**Назначение:** Содержит бизнес-сущности и протоколы репозиториев, не зависящие от внешних библиотек.

**Entities (`src/domain/entities/`):**
- **command.py**: `CommandSchema`, `RecognizedCommand`, `KeyPressAction`, `KeyHoldAction`, `SystemAction` — схемы команд, результат распознавания, типы действий.
- **recognition_result.py**: `RecognitionResult` — результат распознавания речи (текст, частичный текст, флаг финальности).

**Repositories (Protocols, `src/domain/repositories/`):**
- **ConfigRepository** — получение и сохранение настроек (аудио устройство, конфиг приложения).

**Принципы:**
- Не зависит от внешних библиотек.
- Использует Protocol для абстракций репозиториев.

### 2. Application Layer (Слой приложения)
**Назначение:** Интерфейсы (Protocols) и сценарии использования (Use Cases).

**Interfaces (`src/application/interfaces/`):**
- **STTEngine** — потоковое распознавание речи, `finalize_utterance()`.
- **VoiceActivityDetector** — детекция речи (VAD).
- **AudioCapture** — захват аудио с микрофона, выбор устройства.
- **CommandAnalyzer** — анализ списка слов и извлечение команд (`analyze(words) -> List[RecognizedCommand]`).
- **KeyboardSimulator** — симуляция нажатий и удержания клавиш.

**Use Cases (`src/application/use_cases/`):**
- **StartListeningUseCase** — запуск захвата аудио, VAD и STT; передача результатов в callback.
- **StopListeningUseCase** — остановка прослушивания.
- **ExecuteCommandUseCase** — выполнение распознанной команды (нажатие клавиш по действию из схемы).

### 3. Infrastructure Layer (Инфраструктурный слой)
**Назначение:** Реализация интерфейсов из Application и Domain.

**Модули:**
- **audio/** — `MicrophoneCapture` (захват через sounddevice), `AudioDeviceManager`.
- **stt/** — `VoskSTTEngine` (адаптер Vosk).
- **vad/** — `SileroVAD` (детектор голосовой активности).
- **keyboard/** — `PynputKeyboardSimulator` (симуляция через pynput).
- **command/** — анализ команд: `PhoneticCommandAnalyzer` (фонетика + Левенштейн), `CommandSchemaRepository` (загрузка пресетов), `EmptyCommandAnalyzer`, `system_commands`.
- **config/** — `ConfigLoader` (YAML + override), `ConfigRepositoryImpl`.
- **persistence/** — `FileConfigRepository` (сохранение настроек в файл).
- **metrics/** — `MetricsCollector` (метрики распознавания).

### 4. Presentation Layer (Слой представления)
**Назначение:** GUI и контроллеры.

**Компоненты:**
- **controllers/** — `MainWindowController` (связь GUI с use cases и конфигом).
- **gui/** — `MainWindow`, `SplashScreen`; компоненты: `StatusIndicator`, `AudioLevelIndicator`, `VadIndicator`, `RecognitionLog`, `RecognitionMetricsDisplay`, `CommandPopup`; диалоги: `SettingsDialog`.

## Поток данных

### Распознавание и выполнение команды

```
[Микрофон]
    ↓ (audio bytes)
[MicrophoneCapture] → callback
    ↓
[SileroVAD] — фильтрация по речи, pre-buffer, SPEECH_END → finalize_utterance
    ↓ (audio_to_process)
[VoskSTTEngine] — распознавание, при finalize_utterance() — финальный результат
    ↓ (RecognitionResult)
[MainWindowController / callback] — текст → слова
    ↓ (words)
[PhoneticCommandAnalyzer] — сопоставление с пресетом команд
    ↓ (List[RecognizedCommand])
[ExecuteCommandUseCase] — действие из CommandSchema (key_press / key_hold / system)
    ↓
[PynputKeyboardSimulator]
    ↓
[Игра]
```

### Загрузка приложения

```
[main.py]
    ↓
[ConfigLoader] → app_config (app_config.yaml + override)
    ↓
[ConfigRepositoryImpl] — при необходимости загрузка сохранённых настроек
    ↓
[CommandSchemaRepository] — загрузка пресета (presets/mw5mercs.default.json)
[PhoneticCommandAnalyzer] — создание с порогами из command_analyzer
    ↓
[MainWindow] → [MainWindowController] → [StartListeningUseCase] при нажатии «Включить микрофон»
```

## Зависимости между слоями

```
Presentation
    ↓ зависит от
Application (interfaces + use cases)
    ↓ зависит от
Domain
    ↑ реализуется через
Infrastructure
```

**Правило:** Зависимости направлены внутрь. Внешние слои зависят от внутренних, но не наоборот.

## Ключевые интерфейсы (Protocols)

### STTEngine
```python
class STTEngine(Protocol):
    def recognize(self, audio_data: bytes) -> RecognitionResult: ...
    def start_streaming(self, callback: Callable[[RecognitionResult], None]) -> None: ...
    def stop_streaming(self) -> None: ...
    def finalize_utterance(self) -> None: ...
    def is_streaming(self) -> bool: ...
```

### CommandAnalyzer
```python
class CommandAnalyzer(Protocol):
    def analyze(self, words: List[str]) -> List[RecognizedCommand]: ...
```

### KeyboardSimulator
```python
class KeyboardSimulator(Protocol):
    def press_key(self, key: str) -> None: ...
    def hold_key(self, key: str, duration_ms: int) -> None: ...
    def press_key_combination(self, *keys: str) -> None: ...
```

### AudioCapture
```python
class AudioCapture(Protocol):
    def start(self, callback: Callable[[bytes], None]) -> None: ...
    def stop(self) -> None: ...
    def get_devices(self) -> List[AudioDevice]: ...
    def set_device(self, device_index: Optional[int]) -> None: ...
    def is_listening(self) -> bool: ...
```

### ConfigRepository
```python
class ConfigRepository(Protocol):
    def get_audio_device(self) -> Optional[int]: ...
    def save_audio_device(self, device_index: Optional[int]) -> None: ...
    def get_all_config(self) -> Dict[str, Any]: ...
    def save_config(self, config: Dict[str, Any]) -> None: ...
```

## Конфигурация

### Пресеты команд (JSON)

Файлы в `presets/*.default.json`: массив команд в формате схемы.

```json
{
  "title": "MechWarrior 5 Mercenaries (default)",
  "commands": [
    {
      "name": "attack",
      "phrase_variations": ["атакуй", "открыть огонь"],
      "negative_context": [],
      "priority": 0,
      "action": { "type": "key_press", "key": "f1" }
    }
  ]
}
```

Имя пресета задаётся в `config/app_config.yaml` в секции `command_analyzer.commands_default_preset`.

### app_config.yaml

Основные секции: `audio`, `stt`, `vad`, `command_analyzer`, `gui`. Подробно см. [CONFIG.md](CONFIG.md).

```yaml
audio:
  sample_rate: 16000
  channels: 1
  chunk_size: 1024

stt:
  model_path: ./models/vosk-model-small-ru-0.22
  language: ru
  processing_delay: 0.01
  partial_words: true
  max_queue_size: 10

vad:
  threshold: 0.5
  min_speech_duration_ms: 250
  min_silence_duration_ms: 300
  speech_pad_ms: 30
  pre_buffer_duration_ms: 300

command_analyzer:
  commands_default_preset: mw5mercs.default.json
  max_ngram_length: 4
  phonetic_phoneme_thresholds: [0.90, 0.80, 0.70]
  phonetic_char_thresholds: [0.85, 0.75, 0.70]

gui:
  theme: dark
  window_size: [900, 700]
  recognition_log_max_entries: 100
  command_popup:
    enabled: true
    display_ms: 2000
    fade_ms: 250
```

## Тестирование

- **Unit-тесты** (`tests/unit/`): например, `CommandSchemaRepository` — загрузка и валидация пресетов.
- **Интеграционные тесты** (`tests/integration/`): `PhoneticCommandAnalyzer` с пресетом MW5 — распознавание фраз, фонетические совпадения, отсутствие ложных срабатываний.

Подробнее: [docs/TESTING.md](docs/TESTING.md).

## Расширяемость

### Добавление новой команды
1. Добавить запись в массив `commands` в нужном пресете (или создать новый пресет).
2. Указать `phrase_variations`, `action` (key_press / key_hold), при необходимости `negative_context` и `priority`.

### Замена STT движка
1. Реализовать протокол `STTEngine` в `src/application/interfaces/`.
2. Реализацию разместить в `src/infrastructure/stt/` и подключать в `main.py` вместо `VoskSTTEngine`.

### Замена анализатора команд
1. Реализовать протокол `CommandAnalyzer` (`analyze(words) -> List[RecognizedCommand]`).
2. Подключить в `main.py` (сейчас используется `PhoneticCommandAnalyzer` с пресетами).

## Производительность

- Потоковая обработка аудио, VAD отдаёт в STT только сегменты с речью.
- Pre-buffer VAD сохраняет начало фразы.
- PhoneticCommandAnalyzer работает без эмбеддингов (фонетика + Левенштейн), быстрый старт и низкая задержка.
- Модель Vosk загружается один раз при старте прослушивания.

## Потоки

- **Main Thread**: GUI и обработка событий.
- **Audio Thread**: Захват аудио (MicrophoneCapture).
- **STT Thread**: Очередь и распознавание в Vosk (внутри VoskSTTEngine).

Подробный поток STT и VAD: [docs/STT_FLOW.md](docs/STT_FLOW.md).
