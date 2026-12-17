# Mech-Comm

![Mech-Comm — голосовое управление отрядом в MechWarrior 5. «Браво, Чарли, за мной!»](assets/mech-comm-poster.jpg)

Скажи **«Браво, Чарли, за мной!»** — и оба ведомых получат приказ. Mech-Comm распознаёт речь на твоём ПК и нажимает игровые клавиши, пока твои руки заняты управлением мехом. В комплекте — русские и английские профили для **MechWarrior 5: Mercenaries** и **MechWarrior 5: Clans**.

**[Скачать для Windows 11 x64](https://github.com/mechastrider/mech-comm/releases)** · Портативный ZIP · [История изменений](CHANGELOG.md) · [Открытый исходный код (GPL)](LICENSE)

## Попробуй в кабине

| Скажи | Что произойдёт |
|---|---|
| «Альфа, Браво, за мной» | Альфа и Браво получат приказ следовать за тобой. |
| «Вызываю подкрепление» | В Mercenaries с Coyote’s Mission Pack сработает клавиша вызова подкрепления. |
| «Заглушить связь» | Выполнение игровых команд приостановится. Чтобы вернуться к командованию, скажи «Включить связь». |

[![Журнал Mech-Comm: фраза «Альфа, Браво, за мной» и выполненный приказ follow_me для каждого из двух ведомых](assets/mech-comm-command-log-ru.png)](assets/mech-comm-console-ru.png)

*Одна фраза — два ведомых. В журнале видно, как Mech-Comm выбирает Альфу (F2), затем Браво (F3) и передаёт каждому приказ «За мной» (F2). Нажми на изображение, чтобы открыть консоль целиком.*

## Что умеет Mech-Comm

- **Работает офлайн.** После загрузки моделей весь путь от микрофона до нажатия клавиш работает локально. Голос остаётся на твоём ПК. Приложение не отправляет телеметрию.
- **Понимает позывные и имена пилотов.** Отдай приказ всему отряду, назови нескольких ведомых или обратись к одному. В Clans имена привязаны к слотам выбранной кампании. Например, в профиле Smoke Jaguar можно сказать «Мия, атакуй». [Профили кампаний и позывные](docs/GAME_PROFILES.md)
- **Поддерживает русский и английский.** Переключатель RU / EN меняет язык консоли, варианты голосовых команд и рекомендуемую модель распознавания.
- **Подсказывает, что сказать.** Справочник показывает варианты фразы, подходящих адресатов и клавиши, которые получит игра. В профиле Mercenaries с модами найди `Coyote` или `Engage at Will`, чтобы увидеть приказы конкретного мода и открыть его страницу.

## Первый запуск

1. Распакуй ZIP целиком в папку с правом записи и запусти `mech-comm.exe`.
2. В мастере выбери язык и загрузи две предложенные модели. Sherpa распознаёт слова, а Silero VAD определяет начало и конец речи. Мастер скачает файлы и проверит их контрольные суммы.
3. Выбери игровой профиль и микрофон, затем произнеси пробный приказ. Мастер покажет результат без отправки клавиш. Заверши настройку, нажми **«Запуск связи»** и переключись в игру.

Публичная предварительная сборка предназначена для **Windows 11 x64**. У неё пока нет цифровой подписи, поэтому Windows SmartScreen может показать предупреждение. Контрольная сумма ZIP указана на странице релиза.

## Для стримеров

Скажи «Связь, Джейк, как настроение?», чтобы обратиться к персонажу CommRelay. [Совместная настройка приложений](docs/COMM_RELAY.md)

Панель OBS показывает уровень микрофона, состояние голосового канала и журнал команд. Из неё можно приостановить выполнение приказов на время разговора с чатом. Панель видна только стримеру. Чтобы показать голосовые команды зрителям, добавь отдельный оверлей на сцену. [Настройка панели и оверлея OBS](docs/dev/OBS.md)

## Разработчикам

Приложение написано на Rust. Десктопный интерфейс использует Tauri v2 и React/Vite (`crates/presentation_tauri`), а независимая от GUI логика находится в `crates/presentation_core`. В портативной сборке используется Sherpa. Vosk и Whisper доступны как экспериментальные Cargo features.

### Быстрый старт

UI собран на React и встраивается в бинарь, поэтому нужен **Node 22**. Проще всего — одной командой собрать фронтенд и запустить релиз (из корня репозитория):

```powershell
# Sherpa входит в default features
./scripts/run.ps1 -- --config config.yaml      # Windows
./scripts/run.sh  -- --config config.yaml      # Linux/macOS

# Vosk требует установленный native SDK (libvosk.lib + libvosk.dll)
./scripts/run.ps1 --features vosk -- --config config.yaml

# UI и настройки без микрофона, VAD, STT и клавиатуры
./scripts/run.ps1 -- --fake
```

Для повседневного запуска в Windows после первой сборки:

```powershell
./scripts/run.ps1 -SkipBuild -- --config config.yaml
```

Этот режим запускает готовый `crates/bootstrap/target/release/mech-comm.exe` из корня проекта. Он использует локальные конфиг, профили и модели и пропускает сборку и упаковку. После изменений кода или Cargo features запустите скрипт без `-SkipBuild`.

Эквивалент вручную. Crate `bootstrap` исключён из workspace (ему нужны Node и встроенный фронтенд), поэтому запускается по пути к манифесту, а не через `-p`:

```powershell
npm --prefix crates/presentation_tauri/ui ci          # один раз
npm --prefix crates/presentation_tauri/ui run build   # после каждой правки UI
cargo app -- --config config.yaml                     # alias: run --release --manifest-path crates/bootstrap/Cargo.toml
```

> Раньше работало `cargo run -p mech-comm-bootstrap`. После перехода на Tauri `bootstrap` и `presentation_tauri` вынесены из workspace, и `-p` их больше не находит — используйте `cargo app` или скрипты выше.

Дев-режим с hot-reload UI (debug, два терминала — фронтенд берётся с Vite dev-сервера):

```powershell
npm --prefix crates/presentation_tauri/ui run dev
cargo run --no-default-features --features sherpa --manifest-path crates/bootstrap/Cargo.toml -- --config config.yaml
```

`custom-protocol` включён по умолчанию: обычный и release-запуск используют
встроенный `ui/dist`. Флаг `--no-default-features` нужен только для dev-режима,
чтобы Tauri подключился к Vite на `http://localhost:5173`; нужный STT feature
в этом режиме указывается явно. Обычная сборка включает `sherpa`; Vosk остаётся
opt-in, поскольку на Windows требует внешний `libvosk.lib` при линковке и
`libvosk.dll` рядом с приложением. Активный backend выбирается через
`stt.engine` в конфиге.

Релиз под Windows MSVC:

```powershell
npm --prefix crates/presentation_tauri/ui run build
cargo build --release --manifest-path crates/bootstrap/Cargo.toml --target x86_64-pc-windows-msvc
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
| `vosk` | `vosk` | Требует native Vosk SDK; [модели Vosk](https://alphacephei.com/vosk/models) |
| `sherpa` | `sherpa` (в default) | streaming ONNX; см. [docs/SHERPA_ONNX.md](docs/SHERPA_ONNX.md) |

**VAD:** Silero ONNX — [silero-vad](https://github.com/snakers4/silero-vad).

**Профили** JSON — каталог [profiles/](profiles/) (MW5 и др.). В portable Windows
сборке рабочей директорией становится каталог рядом с `mech-comm.exe`, если там
есть `profiles/`; при разработке сохраняется директория запуска. Относительный
`--config` всегда разрешается относительно исходной директории запуска.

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

При `enabled: true` сессия лениво создаётся в `var/diag/session-<timestamp>-<pid>/` при первом событии. Помимо `session_meta.json`, `events.jsonl` и опциональных WAV записываются неблокирующие performance-метрики в `performance.jsonl` и итоговый `summary.json`. Старые сессии ротируются по `max_sessions`. Формат и порядок анализа описаны в [docs/dev/PERFORMANCE_DIAGNOSTICS.md](docs/dev/PERFORMANCE_DIAGNOSTICS.md).

Приложение не отправляет telemetry. Diagnostics хранятся локально и включаются
пользователем. Перед публикацией отчёта проверьте WAV и распознанный текст: они
могут содержать голос и другую личную информацию.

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
sudo apt-get install -y pkg-config libssl-dev libasound2-dev libdbus-1-dev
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

Copyright (C) 2026 Igor Lazarev.

Mech-Comm — свободное ПО: вы можете распространять и/или изменять его на условиях
**GNU General Public License версии 3 или (по вашему выбору) любой более поздней версии**,
опубликованной Free Software Foundation. Полный текст — [LICENSE](LICENSE)
(`SPDX-License-Identifier: GPL-3.0-or-later`).

Программа распространяется в надежде, что она будет полезной, но БЕЗ КАКИХ-ЛИБО ГАРАНТИЙ.
