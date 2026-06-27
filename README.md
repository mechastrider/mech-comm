# Mech-Comm

![Mech-Comm — голосовое управление боевыми мехами](assets/mech-comm-poster.jpg)

Голосовое управление играми: распознавание речи в реальном времени, пресеты команд и эмуляция клавиатуры (Windows).

Реализация — **Rust** (workspace в корне репозитория), desktop GUI на **Tauri v2 + React/Vite** (`crates/presentation_tauri`); framework-agnostic UI-логика — в `crates/presentation_core`.

## Быстрый старт

UI собран на React и встраивается в бинарь, поэтому нужен **Node 22**. Проще всего — одной командой собрать фронтенд и запустить релиз (из корня репозитория):

```powershell
# полный пайплайн (нужны модели и Cargo features — см. ниже)
./scripts/run.ps1 --features vosk -- --config config.yaml      # Windows
./scripts/run.sh  --features vosk -- --config config.yaml      # Linux/macOS

# UI и настройки без микрофона, VAD, STT и клавиатуры
./scripts/run.ps1 -- --fake
```

Эквивалент вручную. Crate `bootstrap` исключён из workspace (ему нужны Node и встроенный фронтенд), поэтому запускается по пути к манифесту, а не через `-p`:

```powershell
npm --prefix crates/presentation_tauri/ui ci          # один раз
npm --prefix crates/presentation_tauri/ui run build   # после каждой правки UI
cargo app --features vosk -- --config config.yaml     # alias: run --release --manifest-path crates/bootstrap/Cargo.toml
```

> Раньше работало `cargo run -p mech-comm-bootstrap`. После перехода на Tauri `bootstrap` и `presentation_tauri` вынесены из workspace, и `-p` их больше не находит — используйте `cargo app` или скрипты выше.

Дев-режим с hot-reload UI (debug, два терминала — фронтенд берётся с Vite dev-сервера):

```powershell
npm --prefix crates/presentation_tauri/ui run dev
cargo run --manifest-path crates/bootstrap/Cargo.toml -- --config config.yaml
```

Релиз под Windows MSVC:

```powershell
npm --prefix crates/presentation_tauri/ui run build
cargo build --release --manifest-path crates/bootstrap/Cargo.toml --features vosk --target x86_64-pc-windows-msvc
# бинарь: crates/bootstrap/target/x86_64-pc-windows-msvc/release/mech-comm.exe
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

`presentation_tauri` и `bootstrap` исключены из workspace (им нужны Node и встроенный фронтенд), поэтому `cargo test --workspace` их не покрывает и не требует Node/webkit — вся тестируемая UI-логика живёт в `presentation_core`.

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

Базовый workspace (`domain`/`application`/`infrastructure`/`presentation_core` + тесты) требует:

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libssl-dev libasound2-dev
```

Без `libasound2-dev`/`pkg-config` сборка падает на `alsa-sys` (`Package alsa was not found`).

Для сборки/запуска десктопного приложения (Tauri) дополнительно нужны **Node 22** и webkit:

```bash
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev \
  libsoup-3.0-dev libjavascriptcoregtk-4.1-dev
```

На Windows webview — встроенный WebView2 (обычно уже установлен), отдельные пакеты не нужны. Детали для облачных окружений (включая обходной путь линковки `ort` через `LIBRARY_PATH`) — в `AGENTS.md`, раздел Cursor Cloud.

## Документация

Подробности по архитектуре, STT, тестам и анализатору команд — [docs/README.md](docs/README.md).

## Лицензия

MIT — [LICENSE](LICENSE).
