# T08 — Keyboard: noop/mock адаптер

**Этап:** 2. Keyboard adapter
**Ветка:** `rust/t08-keyboard-noop`
**Зависит от:** T04.

## Цель

Реализовать `NoopKeyboardController` — ничего не нажимает, но логирует намерения.
Нужен для тестов, для запуска в headless/linux-среде и для безопасного прогона UI.

## Область изменений

`crates/infrastructure/src/keyboard/noop_keyboard.rs`:

- `pub struct NoopKeyboardController;`
- `impl KeyboardController for NoopKeyboardController`:
  - каждый метод логирует через `tracing::info!(action = ..., key = ...)` и возвращает `Ok(())`.
- Реэкспорт из `infrastructure/lib.rs`.

Добавить `LoggingKeyboardController<T: KeyboardController>` — декоратор, который
логирует перед делегированием в inner. Пригодится в UI (показать намерение пользователю).

## Definition of Done

- [ ] `NoopKeyboardController` покрыт unit-тестами на все методы `KeyboardController`.
- [ ] `LoggingKeyboardController` покрыт тестом, что inner-метод вызывается ровно 1 раз.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Логи на уровне `info` для намерения, `debug` для деталей (длительность, combo-ключи).
- Не тянуть `windows` crate — эта задача платформенно-независимая.
