# Mech-Comm

Голосовое управление играми: распознавание речи в реальном времени, пресеты команд и эмуляция клавиатуры (Windows).

Реализация — **Rust** (workspace в корне репозитория), desktop GUI на **egui** (`eframe`).

## Быстрый старт

Из корня репозитория:

```powershell
# полный пайплайн (нужны модели и Cargo features — см. ниже)
cargo run -p mech-comm-bootstrap --features vosk

# UI и настройки без микрофона, VAD, STT и клавиатуры
cargo run -p mech-comm-bootstrap -- --fake
```

Только UI (без bootstrap):

```powershell
cargo run -p mech-comm-presentation-desktop --bin mech-comm-ui
```

Релиз под Windows MSVC:

```powershell
cargo build --release -p mech-comm-bootstrap --features vosk --target x86_64-pc-windows-msvc
```

ZIP-дистрибутив: [scripts/build_release.ps1](scripts/build_release.ps1).

### CLI

| Флаг | Описание |
|------|----------|
| `--config <path>` | путь к конфигу (по умолчанию `config.yaml`) |
| `--log-level <lvl>` | `trace` / `debug` / `info` / `warn` / `error` |
| `--fake` | заглушки вместо audio/VAD/STT/keyboard |

## Конфигурация и модели

- Дефолты в коде (`AppConfig::default()`); шаблон — [config.example.yaml](config.example.yaml).
- Пользовательский `config.yaml` в корне не коммитится; создаётся при первом сохранении из UI.
- Модели удобно держать в `./models/` (пути — в `config.example.yaml`).

**STT-движки** (поле `stt.engine` в конфиге):

| Движок | Cargo feature | Заметки |
|--------|---------------|---------|
| `vosk` (по умолчанию) | `vosk` | [модели Vosk](https://alphacephei.com/vosk/models) |
| `sherpa` | `sherpa` | streaming ONNX; см. [docs/SHERPA_ONNX.md](docs/SHERPA_ONNX.md) |

**VAD:** Silero ONNX — [silero-vad](https://github.com/snakers4/silero-vad).

**Пресеты** JSON — каталог [presets/](presets/) (MW5 и др.); читается из `./presets/` относительно рабочей директории процесса.

## Платформы

- **Windows** — полный пайплайн, эмуляция клавиатуры (`SendInput`).
- **Linux** — разработка, CI, UI (`--fake`); реальный ввод клавиш недоступен.

## Документация

Подробности по архитектуре, STT, тестам и анализатору команд — [docs/README.md](docs/README.md).

## Лицензия

MIT — [LICENSE](LICENSE).
