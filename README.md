# Mech-Comm

![Mech-Comm — голосовое управление боевыми мехами](assets/mech-comm-poster.jpg)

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

ZIP-дистрибутив: [scripts/build_release.ps1](scripts/build_release.ps1) (в архиве — [dist-readme.txt](dist-readme.txt) как `README.txt`).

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

### Dev diagnostics

Включите в `config.yaml` блок `dev` (см. [config.example.yaml](config.example.yaml)):

```yaml
dev:
  enabled: true
  diagnostics:
    dir: ./var/diag
    max_sessions: 20
    log_jsonl: true
    write_audio_segments: true   # WAV сегментов в session-*/audio/
    include_prebuffer_in_audio: true
```

При `enabled: true` создаётся сессия в `var/diag/session-<timestamp>-<pid>/`: `session_meta.json`, `events.jsonl` (события пайплайна), опционально WAV utterance. Старые сессии ротируются по `max_sessions`.

## Тесты

Из корня репозитория:

```powershell
cargo fmt --all --check
cargo test --workspace
```

Критичный интеграционный набор команд: `tests/mw5_integration_v3.rs` (STT → анализ → execution gate → клавиатура).

Тяжёлые STT-тесты помечены `#[ignore]` и требуют модели + Cargo features:

```powershell
cargo test --test vosk_stt_integration --features vosk -- --ignored
cargo test --test sherpa_stt_integration --features sherpa -- --ignored
```

Подробнее — [docs/README.md](docs/README.md) (раздел «Поведение и домен»).

## Платформы

- **Windows** — полный пайплайн, эмуляция клавиатуры (`SendInput`).
- **Linux** — разработка, CI, UI (`--fake`); реальный ввод клавиш недоступен.

### Сборка под Linux (dev/CI)

Для сборки на Linux нужны системные пакеты (тот же набор используется в CI — см. `.github/workflows/ci.yml`):

```bash
sudo apt-get update
sudo apt-get install -y \
  pkg-config libssl-dev \
  libasound2-dev libvulkan-dev mesa-vulkan-drivers \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev
```

Без `libasound2-dev`/`pkg-config` сборка падает на `alsa-sys` (`Package alsa was not found`). Детали для облачных окружений (включая обходной путь линковки `ort` через `LIBRARY_PATH`) — в `AGENTS.md`, раздел Cursor Cloud.

## Документация

Подробности по архитектуре, STT, тестам и анализатору команд — [docs/README.md](docs/README.md).

## Лицензия

MIT — [LICENSE](LICENSE).
