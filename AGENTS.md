# AGENTS.md

Руководство для AI-агентов (Cursor, Claude Code, любые другие), работающих в этом
репозитории. Файл читается агентом автоматически — держи его кратким, конкретным
и без воды.

## Контекст проекта

**Mech-Comm** — голосовое управление играми: STT в реальном времени, анализ команд,
эмуляция клавиш (Windows).

Репозиторий находится в **переходном состоянии**:

- **Целевая реализация — Rust**, desktop GUI на **egui (`eframe`)**.
  Разрабатывается по пошаговому плану в [`docs/rust-plan/`](docs/rust-plan/).
  Весь новый код пишется сюда.
- **Python-прототип** в [`prototype/`](prototype/) **заморожен как ориентир**.
  Он используется только для сравнения поведения (парности) и как источник
  доменной логики. Бизнес-фичи туда **не добавляем**.

Архитектурные документы для Rust-версии:

- [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md) — целевая архитектура.
- [`docs/RUST_RECOMMENDATIONS.md`](docs/RUST_RECOMMENDATIONS.md) — выбор стека.
- [`docs/RUST_MIGRATION_CHECKLIST.md`](docs/RUST_MIGRATION_CHECKLIST.md) — чеклист по этапам.
- [`docs/rust-plan/TASKS.md`](docs/rust-plan/TASKS.md) — трекер задач (25 шт., T01–T25).

## Как брать задачу в работу

Используй слэш-команды (одинаковые тексты в `.cursor/commands/` и `.opencode/commands/`):

1. `/continue` — выбирает следующую незакрытую задачу из `TASKS.md`,
   переводит её в `[~]` (in progress), открывает карточку, предупреждает о зависимостях.
   Коммит и push **не делает**.
2. Работаешь по карточке `docs/rust-plan/tasks/TXX-*.md` — строго по её Definition of Done.
3. `/complete` — прогоняет `cargo fmt/clippy/test`, ставит `[x]`, на базовой ветке (`main`)
   делает `git add -A`, `git commit` и `git push` на `origin`.

Правила статусов в трекере:

- В `[~]` одновременно **не более одной** задачи.
- Нельзя начинать задачу, если её зависимости ещё `[ ]` — сначала предупреди пользователя.

## Структура репозитория

```
mech-comm/
├── docs/                   — общая и rust-документация
│   └── rust-plan/          — план и карточки задач
├── prototype/              — Python-прототип (ориентир, не разрабатываем)
├── examples/               — учебные заготовки
├── mech-comm-rs/           — Rust workspace (появляется начиная с T01)
│   └── crates/
│       ├── domain/
│       ├── application/
│       ├── infrastructure/
│       ├── presentation_desktop/
│       └── bootstrap/
├── .cursor/commands/       — slash-команды /continue, /complete (Cursor)
├── .opencode/commands/     — те же /continue, /complete (OpenCode)
└── AGENTS.md               — этот файл
```

Файлы вне `mech-comm-rs/`, `docs/rust-plan/`, `.cursor/commands/`, `.opencode/commands/` трогать **только если
задача это явно требует**.

## Общие правила

- Отвечай пользователю **по-русски**, если он пишет по-русски. Технические термины,
  названия crate-ов, функций, опций — на английском.
- Завершение задачи по плану: `git commit` и push на `main` — через `/complete`.
  Отдельные ветки под задачи Rust-плана не создаём. PR не открывай без явного запроса.
- Не меняй `git config`, не делай `--amend` уже запушенных коммитов, не делай force-push.
- Не вводи новых зависимостей без явной необходимости, зафиксированной в задаче.
  При добавлении — бери последние stable-версии с crates.io.
- Не оставляй комментариев-нарратива в коде (`// Define the function`, `# Import module`
  и т.п.). Комментарии только про нетривиальное «почему».
- Секреты/`.env`/ключи — никогда не коммить.

## Работа с Rust (целевой код)

### Где писать код

- Весь новый Rust-код живёт в `mech-comm-rs/`.
- Слоёность (Clean Architecture) — см. `docs/RUST_ARCHITECTURE_DRAFT.md`:
  `domain ← application ← infrastructure, presentation_desktop`.
- **Запрещено:**
  - Импортировать `cpal`, `vosk`, `windows`, `eframe` в `domain` или `application`.
  - Импортировать `application::use_cases` напрямую из `presentation_desktop` —
    только через конструкторы/порты.

### Конфигурация (`config.yaml`)

- В репозитории держим только **`config.example.yaml`** как шаблон; пользовательский **`mech-comm-rs/config.yaml`** не коммитим (см. `mech-comm-rs/.gitignore`).
- Рантайм-дефолты — в коде (`AppConfig::default()`); YAML — это override; файл создаётся при первом сохранении настроек из UI.

### Стиль и качество

Если задача меняет Rust-код, перед финальным ответом обязательно отформатируй workspace
командой `cargo fmt --all` из `mech-comm-rs/`. Форматирование — часть завершения
задачи, а не отдельный необязательный шаг.

Перед завершением задачи локально прогоняй:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Опциональные Cargo-фичи

Некоторые адаптеры зависят от нативных библиотек, отсутствующих на CI / чистой машине.
Они вынесены в **опциональные фичи** (`infrastructure/Cargo.toml`) и **выключены по умолчанию**:

| Фича   | Зависимости        | Что подключает                         |
|--------|--------------------|----------------------------------------|
| `vosk` | `vosk`, `serde_json` | `stt::VoskSttEngine` (STT через Vosk) |

Правила работы:

- **`cargo test --workspace`** и **`cargo clippy --workspace`** запускаются **без этих фич** —
  они должны проходить чисто на любой машине.
- Если задача добавляет новую FFI-зависимость — оформи её как optional dep + feature gate
  (пример: см. `vosk` в `infrastructure/Cargo.toml`). В `lib.rs` — `#[cfg(feature = "vosk")] pub mod stt`.
- Интеграционные тесты, требующие нативной библиотеки, помечай `#[ignore]`.
- Для ручной проверки с Vosk: `cargo test -p mech-comm-infrastructure --features vosk`.

Дополнительно:

- Все публичные типы — `Debug`, `Clone` (если разумно).
- `AppError` + `AppResult<T>` из `domain::errors` — единая валюта ошибок между слоями.
  FFI/WinAPI-ошибки оборачиваются строкой, не протекают наружу.
- Логирование — `tracing` (не `log`, не `println!` в проде). Поля структурные,
  не конкатенация строк.
- `unsafe` — только там, где это нужно WinAPI (keyboard adapter). Минимальная область,
  safe-обёртка сверху.
- Тесты: unit — рядом с модулем, integration — в `mech-comm-rs/tests/`.
  Тяжёлые (требуют аудио/модели) помечать `#[ignore]`.

### Клавиатурный ввод (Windows)

- Основной путь — `SendInput` через crate `windows`, режим **scan codes** по умолчанию
  для игровых профилей.
- Для extended-клавиш (стрелки, numpad enter, правые Ctrl/Alt) — флаг `E0`.
- Любой keyboard-код должен быть заменяем `NoopKeyboardController` в тестах.

## Работа с Python-прототипом (`prototype/`)

Прототип рассматривай **как спецификацию поведения**, не как место для фич.

Разрешено:

- Читать код и тесты для понимания ожидаемого поведения.
- Использовать фразы/пресеты/фикстуры в регрессионных тестах Rust-версии (T24).
- Сравнивать результаты анализатора/STT между Python и Rust (parity-тесты).

Запрещено без явной просьбы пользователя:

- Добавлять новые фичи в `prototype/src/`.
- Менять зависимости в `prototype/requirements.txt`.
- Переписывать архитектуру прототипа.

Допустимо: точечные баг-фиксы, влияющие на корректность parity-сравнения — с явным
указанием в сообщении коммита, что это fix ради паритета с Rust.

### Запуск прототипа (для проверки поведения)

```powershell
cd prototype
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt
python main.py
```

Логи — `prototype/app.log` (git-ignored).

## Git

- Работа по Rust-плану — **в одной базовой ветке** (`main`), линейная история: задача
  закрывается коммитом и push, отдельные ветки под задачи не создаём.
- Слаг в `TASKS.md` и карточках (`rust/txx-slug`) — ориентир для текста коммита, не имя ветки.
- Один коммит = одна осмысленная единица. Сообщение: заголовок до 72 символов,
  тело при необходимости, формат:
  ```
  <TXX или scope>: <что сделано>

  <зачем и какие DoD закрыты>
  ```
- Перед коммитом проверь `git status` — не утяни лишнее.

## Что делать при блокерах

- **Зависимая задача не закрыта** — остановись в `/continue`, опиши блокер, спроси
  пользователя, заменять ли её заглушкой.
- **Падает clippy/fmt/test** — не пытайся «обойти» (`#[allow]`, `// nolint`) без
  согласования. Сначала покажи вывод пользователю.
- **Нужен WinAPI/аудио/модель, которых нет** — помечай тест `#[ignore]`, описывай
  в карточке задачи, что требуется для ручного прогона.
- **Не хватает информации о поведении** — сверься с `prototype/`; если прототип тоже
  не даёт ответа, спроси пользователя, не фантазируй.

## Быстрые ссылки

- План задач: [`docs/rust-plan/TASKS.md`](docs/rust-plan/TASKS.md)
- Slash-команды: [`.cursor/commands/continue.md`](.cursor/commands/continue.md),
  [`.cursor/commands/complete.md`](.cursor/commands/complete.md);
  то же в [`.opencode/commands/continue.md`](.opencode/commands/continue.md),
  [`.opencode/commands/complete.md`](.opencode/commands/complete.md)
- Целевая архитектура: [`docs/RUST_ARCHITECTURE_DRAFT.md`](docs/RUST_ARCHITECTURE_DRAFT.md)
- Документация прототипа: [`prototype/README.md`](prototype/README.md), [`prototype/docs/`](prototype/docs/)
