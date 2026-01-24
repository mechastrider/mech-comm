# Архитектура приложения mech-comm

## Обзор

Приложение для голосового управления играми, построенное на принципах чистой архитектуры и ООП.

## Основные компоненты

### 1. Domain Layer (Доменный слой)
**Назначение:** Содержит бизнес-логику и сущности, не зависящие от внешних библиотек.

**Компоненты:**
- **Entities**: `VoiceCommand`, `KeyMapping`, `Command`
- **Repositories (Protocols)**: `ICommandRepository`, `IConfigRepository`
- **Domain Services**: `CommandMapper`, `CommandValidator`

**Принципы:**
- Не зависит от внешних библиотек
- Содержит только бизнес-логику
- Использует Protocol для абстракций

### 2. Application Layer (Слой приложения)
**Назначение:** Координирует выполнение бизнес-операций (Use Cases).

**Use Cases:**
- `RecognizeVoiceCommandUseCase` - распознавание голосовой команды
- `ExecuteCommandUseCase` - выполнение команды (нажатие клавиш)
- `StartListeningUseCase` - начало прослушивания микрофона
- `StopListeningUseCase` - остановка прослушивания
- `LoadConfigurationUseCase` - загрузка конфигурации

**DTO:**
- `RecognitionResult` - результат распознавания
- `CommandExecutionResult` - результат выполнения команды

### 3. Infrastructure Layer (Инфраструктурный слой)
**Назначение:** Реализация интерфейсов из Domain и Application слоев.

**Модули:**
- **audio/**: Захват аудио с микрофона
  - `MicrophoneCapture` - реализация захвата через sounddevice/pyaudio
  - `AudioDeviceManager` - управление аудио устройствами

- **stt/**: Интеграция с Vosk
  - `VoskSTTEngine` - адаптер для Vosk
  - `STTModelLoader` - загрузка и управление моделями

- **keyboard/**: Симуляция клавиш
  - `PynputKeyboardController` - реализация через pynput
  - `KeyboardSimulator` - абстракция симуляции

- **config/**: Управление конфигурацией
  - `ConfigLoader` - загрузка из JSON/YAML
  - `ConfigValidator` - валидация конфигурации

- **persistence/**: Сохранение данных
  - `FileConfigRepository` - сохранение настроек в файл
  - `CommandMappingRepository` - управление маппингом команд

### 4. Presentation Layer (Слой представления)
**Назначение:** Пользовательский интерфейс и взаимодействие с пользователем.

**Компоненты:**
- **gui/**: GUI компоненты
  - `MainWindow` - главное окно приложения
  - `StatusIndicator` - индикатор статуса (слушает/не слушает)
  - `CommandListWidget` - список команд и их привязок
  - `SettingsDialog` - диалог настроек

- **controllers/**: Контроллеры для GUI
  - `MainWindowController` - контроллер главного окна
  - `SettingsController` - контроллер настроек

## Поток данных

### Распознавание и выполнение команды

```
[Microphone] 
    ↓ (audio bytes)
[AudioCapture] 
    ↓ (audio data)
[VoskSTTEngine] 
    ↓ (RecognitionResult)
[RecognizeVoiceCommandUseCase] 
    ↓ (command text)
[CommandMapper] 
    ↓ (KeyMapping)
[ExecuteCommandUseCase] 
    ↓ (key press)
[KeyboardController] 
    ↓ (simulation)
[Game]
```

### Загрузка приложения

```
[main.py]
    ↓
[ConfigLoader] → [ConfigValidator] → [LoadConfigurationUseCase]
    ↓
[DI Container] → создание всех зависимостей
    ↓
[MainWindow] → [MainWindowController] → [StartListeningUseCase]
```

## Зависимости между слоями

```
Presentation
    ↓ зависит от
Application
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
    def start_streaming(self, callback: Callable) -> None: ...
    def stop_streaming(self) -> None: ...
```

### KeyboardController
```python
class KeyboardController(Protocol):
    def press_key(self, key: str) -> None: ...
    def hold_key(self, key: str, duration: float) -> None: ...
    def press_combination(self, *keys: str) -> None: ...
```

### AudioCapture
```python
class AudioCapture(Protocol):
    def start(self, callback: Callable[[bytes], None]) -> None: ...
    def stop(self) -> None: ...
    def get_devices(self) -> List[AudioDevice]: ...
```

### CommandRepository
```python
class CommandRepository(Protocol):
    def get_mapping(self, command: str) -> Optional[KeyMapping]: ...
    def save_mapping(self, command: str, mapping: KeyMapping) -> None: ...
    def get_all_mappings(self) -> Dict[str, KeyMapping]: ...
```

## Конфигурация

### Структура commands.json
```json
{
  "commands": {
    "вперед": {
      "key": "w",
      "type": "hold",
      "duration": 0.5
    },
    "влево": {
      "key": "a",
      "type": "press"
    },
    "стрелять": {
      "key": "space",
      "type": "press"
    }
  }
}
```

### Структура app_config.yaml
```yaml
audio:
  sample_rate: 16000
  channels: 1
  device_index: null  # null = default

stt:
  model_path: "./models/vosk-model-ru-0.22"
  language: "ru"

gui:
  theme: "dark"
  window_size: [800, 600]
```

## Тестирование

### Unit тесты
- Domain entities и services
- Use cases с моками зависимостей
- Утилиты и валидаторы

### Integration тесты
- Полный цикл: аудио → распознавание → выполнение
- Загрузка и сохранение конфигурации
- Интеграция GUI с бизнес-логикой

### Моки для тестирования
- `MockSTTEngine` - для тестирования без реального Vosk
- `MockKeyboardController` - для тестирования без реальных нажатий
- `MockAudioCapture` - для тестирования без реального микрофона

## Расширяемость

### Добавление новой команды
1. Добавить команду в `commands.json`
2. Приложение автоматически подхватит новую команду
3. GUI покажет новую команду в списке

### Замена STT движка
1. Реализовать `STTEngine` Protocol
2. Зарегистрировать в DI контейнере
3. Остальной код не требует изменений

### Добавление нового GUI фреймворка
1. Создать новый модуль в `presentation/gui/`
2. Реализовать интерфейсы из `presentation/controllers/`
3. Обновить точку входа для выбора GUI

## Производительность

### Оптимизации
- Потоковая обработка аудио (не ждем полного буфера)
- Кэширование модели Vosk (загружается один раз)
- Асинхронная обработка команд (не блокируем GUI)
- Буферизация аудио для плавной работы

### Потоки
- **Main Thread**: GUI и обработка событий
- **Audio Thread**: Захват аудио с микрофона
- **STT Thread**: Распознавание речи
- **Command Thread**: Выполнение команд (опционально)

## Безопасность

### Валидация
- Валидация всех пользовательских входных данных
- Проверка путей к файлам (защита от path traversal)
- Валидация конфигурации при загрузке

### Ошибки
- Все ошибки логируются с контекстом
- Пользователю показываются понятные сообщения
- Критические ошибки не приводят к падению приложения
