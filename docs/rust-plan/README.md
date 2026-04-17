# Rust Plan — трекер задач миграции

Этот каталог содержит пошаговый план реализации Rust-версии Mech-Comm.

## Структура

- [`TASKS.md`](TASKS.md) — единый трекер задач (статус, слаг, ссылки на карточки).
- [`tasks/`](tasks/) — детальные карточки задач по одной на файл.
- Опирается на:
  - [`../RUST_ARCHITECTURE_DRAFT.md`](../RUST_ARCHITECTURE_DRAFT.md)
  - [`../RUST_MIGRATION_CHECKLIST.md`](../RUST_MIGRATION_CHECKLIST.md)
  - [`../RUST_RECOMMENDATIONS.md`](../RUST_RECOMMENDATIONS.md)

## Рабочий цикл

1. Взять следующую незакрытую задачу из [`TASKS.md`](TASKS.md) (или запустить команду `/continue`).
2. Выполнить задачу по её карточке в [`tasks/`](tasks/).
3. Завершить задачу командой `/complete` — агент прогоняет проверки, ставит `[x]` в трекере,
   делает `git add`, `git commit` и `git push` на базовую ветку (`main`), без отдельных
   веток под задачи.

Команды агента (одинаковые по смыслу в Cursor и OpenCode):

- [`.cursor/commands/continue.md`](../../.cursor/commands/continue.md)
- [`.cursor/commands/complete.md`](../../.cursor/commands/complete.md)
- [`.opencode/commands/continue.md`](../../.opencode/commands/continue.md)
- [`.opencode/commands/complete.md`](../../.opencode/commands/complete.md)

## Соглашения

- Все Rust-изменения идут в каталог `mech-comm-rs/` (workspace), Python-прототип не трогаем.
- Разработка по плану — **линейно в одной ветке** (обычно `main`); колонка «Слаг» в трекере —
  краткое имя задачи для ориентира, не имя git-ветки.
- Commit message: `<task-id>: <заголовок задачи>` + короткое тело из DoD.
