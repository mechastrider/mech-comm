# Rust Plan — трекер задач миграции

Этот каталог содержит пошаговый план реализации Rust-версии Mech-Comm.

## Структура

- [`TASKS.md`](TASKS.md) — единый трекер задач (статус, ветка, ссылки на карточки).
- [`tasks/`](tasks/) — детальные карточки задач по одной на файл.
- Опирается на:
  - [`../RUST_ARCHITECTURE_DRAFT.md`](../RUST_ARCHITECTURE_DRAFT.md)
  - [`../RUST_MIGRATION_CHECKLIST.md`](../RUST_MIGRATION_CHECKLIST.md)
  - [`../RUST_RECOMMENDATIONS.md`](../RUST_RECOMMENDATIONS.md)

## Рабочий цикл

1. Взять следующую незакрытую задачу из [`TASKS.md`](TASKS.md) (или запустить команду `/continue`).
2. Выполнить задачу по её карточке в [`tasks/`](tasks/).
3. Завершить задачу командой `/complete` — агент создаст ветку, `git add`, `git commit` (без push), и проставит `[x]` в трекере.

Команды агента описаны в [`.cursor/commands/continue.md`](../../.cursor/commands/continue.md) и
[`.cursor/commands/complete.md`](../../.cursor/commands/complete.md).

## Соглашения

- Все Rust-изменения идут в каталог `mech-comm-rs/` (workspace), Python-прототип не трогаем.
- Ветки: `rust/<task-id>-<slug>`, напр. `rust/t01-workspace-setup`.
- Commit message: `<task-id>: <заголовок задачи>` + короткое тело из DoD.
- Нет push автоматически — только по явному запросу пользователя.
