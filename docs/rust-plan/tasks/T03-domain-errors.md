# T03 — Domain: ошибки и Result-алиасы

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t03-domain-errors`
**Зависит от:** T02.

## Цель

Ввести единый тип ошибок `AppError` и алиас `AppResult<T>`, которыми будут пользоваться
все слои (ports в `application`, реализации в `infrastructure`).

## Область изменений

- `crates/domain/src/errors.rs`:
  - `enum AppError` (через `thiserror`) с вариантами:
    - `Audio { source: String }`
    - `Vad { source: String }`
    - `Stt { source: String }`
    - `Keyboard { source: String }`
    - `Config { source: String }`
    - `Preset { source: String }`
    - `InvalidArgument { message: String }`
    - `NotFound { entity: String, id: String }`
    - `Io { source: String }`
    - `Other { message: String }`
  - `type AppResult<T> = Result<T, AppError>;`
  - Реализация `Display` через `#[error(...)]`.
- Реэкспорт из `domain::lib`.

## Не делаем

- Конкретных конструкторов ошибок под WinAPI/FFI — это задачи инфраструктурных крейтов.

## Definition of Done

- [ ] `AppError` + `AppResult` реэкспортированы.
- [ ] Каждый вариант покрыт unit-тестом на `Display`.
- [ ] Добавлен `thiserror = "1"` в `domain/Cargo.toml`.
- [ ] `cargo clippy -p domain -- -D warnings` чисто.

## Подсказки

- Держим ошибки "плоскими" (строковый `source`) — исходные типы FFI/WinAPI оборачиваются
  в инфраструктуре через `.map_err(|e| AppError::Stt { source: e.to_string() })`.
- При необходимости позже можно ввести `#[source] Box<dyn Error + Send + Sync>` — но не в этой задаче.
