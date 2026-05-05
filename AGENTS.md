# AGENTS.md

Руководство для AI-агентов (Cursor, Claude Code и др.), работающих в этом репозитории.
Держи файл кратким и конкретным.

## Контекст проекта

**Mech-Comm** — голосовое управление играми: STT в реальном времени, анализ команд,
эмуляция клавиш (Windows). **Активный код — Rust**, desktop GUI на **egui (`eframe`)**.
Rust workspace находится в **корне репозитория** (`Cargo.toml`, `crates/`, `tests/`).

Архитектура и стек:

- [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md) — слои и зависимости.
- [`docs/RUST_RECOMMENDATIONS.md`](docs/RUST_RECOMMENDATIONS.md) — выбор технологий.
- [`docs/README.md`](docs/README.md) — оглавление документации (STT, тесты, research).

## Структура репозитория

```
mech-comm/
├── Cargo.toml, Cargo.lock   # workspace + интеграционные тесты
├── crates/                    # domain, application, infrastructure, presentation_desktop, bootstrap
├── tests/
├── presets/                   # JSON-пресеты (*.default.json в git)
├── docs/
├── scripts/
├── .agents/
├── LICENSE, README.md
└── AGENTS.md
```

## Общие правила

- Отвечай пользователю **по-русски**, если он пишет по-русски. Технические термины,
  имена crate-ов и API — на английском.
- Не меняй `git config`, не делай `--amend` уже запушенных коммитов, не делай force-push.
- Не добавляй зависимости без явной необходимости; при добавлении — stable с crates.io.
- Не оставляй комментариев-нарратива в коде. Комментарии только про нетривиальное «почему».
- Секреты, `.env`, ключи — никогда не коммить.
- PR и ветки — только по явной просьбе пользователя (если не оговорено иное).

## Работа с Rust

### Где писать код

- Весь прикладной Rust-код — в `crates/*` и корневом `tests/`.
- Слоёность: см. `docs/RUST_ARCHITECTURE_DRAFT.md` —
  `domain ← application ← infrastructure, presentation_desktop`.
- **Запрещено:** тянуть `cpal`, `vosk`, `windows`, `eframe` в `domain` или `application`;
  не импортировать `application::use_cases` из `presentation_desktop` напрямую — только через порты/DI.

### Конфигурация (`config.yaml`)

- В git только **`config.example.yaml`**; пользовательский **`config.yaml`** в корне не коммитится (см. `.gitignore`).
- Дефолты в коде (`AppConfig::default()`); YAML — override; файл создаётся при первом сохранении из UI.

### Стиль и качество

Перед завершением изменений в Rust:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

(из **корня** репозитория.)

### Опциональные Cargo-фичи

См. `infrastructure/Cargo.toml`. По умолчанию без тяжёлых FFI: **`cargo test`** и **`cargo clippy`**
должны проходить без фич. Для Vosk вручную: `cargo test -p mech-comm-infrastructure --features vosk`.

### Прочее

- `AppError` / `AppResult` из `domain::errors`; логирование — `tracing`.
- `unsafe` — минимально, вокруг WinAPI (клавиатура).
- Интеграционные тесты — в `tests/`; тяжёлые сценарии помечать `#[ignore]`.

### Принцип тестирования command pipeline

- Критичный контур качества: `STT text output -> command analysis/gating -> executed commands`.
- STT тестируется отдельно как сложный интеграционный компонент.
- `CommandExecutor` покрывается в основном unit-тестами.
- Для регрессий и проблемных кейсов в первую очередь добавлять интеграционные тесты формата:
  вход — распознанный текст, выход — фактически выполненные команды (или ожидаемая блокировка).
- `execution_gate` — обязательная часть этого интеграционного покрытия; логика допуска/блокировки команды не должна выпадать из тестового контура.

### Клавиатура (Windows)

- `SendInput`, scan codes по умолчанию; extended — флаг `E0`.
- Реализации должны подменяться `NoopKeyboardController` в тестах.

## Git

- Осмысленные коммиты; заголовок до ~72 символов; перед коммитом — `git status`.
- Не утаскивай в коммит локальные артефакты (`target/`, `config.yaml`, `models/`).

## Блокеры

- Падает clippy/fmt/test — не обходи `#[allow]` без согласования; покажи вывод.
- Нет WinAPI/моделей — `#[ignore]` и явное описание в ответе пользователю.
- Неясное поведение — спроси пользователя или сверься с `docs/` и тестами, не выдумывай.

## Быстрые ссылки

- Документация: [`docs/README.md`](docs/README.md)
- Архитектура: [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md)
