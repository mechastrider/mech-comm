# T16 — Command analyzer (фонетика, n-gram, приоритеты)

**Этап:** 5. Анализатор команд и выполнение
**Ветка:** `rust/t16-command-analyzer`
**Зависит от:** T02, T04.

## Цель

Реализовать `PhoneticCommandAnalyzer` — адаптер порта `CommandAnalyzer`.

## Область изменений

`crates/infrastructure/src/command/phonetic_analyzer.rs`:

- Вход: `&[String]` (слова из `RecognitionResult.text.split_whitespace()`).
- Выход: `Vec<RecognizedCommand>` (сортированный по приоритету и confidence).
- Логика:
  - Для каждой `CommandSchema.phrases` считать фонетическое расстояние (Daitch–Mokotoff, Soundex, Metaphone — на выбор, зафиксировать один) с эвристикой для русского.
  - Учитывать n-gram (биграммы/триграммы) для многословных команд.
  - `confidence = 1.0 - normalized_distance`.
  - Фильтровать ниже порога `analyzer.min_confidence` (из конфига).
  - При конфликте фраз — выбирать с более высоким `priority`.

## Definition of Done

- [ ] Набор snapshot-тестов на эталонных фразах, соответствующих Python-прототипу (базовый набор).
- [ ] Anti-тесты: пустые/нерелевантные фразы → пустой результат.
- [ ] `proptest`: для любых строк результат детерминирован.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Фонетический алгоритм держим pluggable (`trait PhoneticEncoder`) — чтобы менять реализацию.
- Таблицы транслитерации / мягких пар ("шт" ~ "щ") выносим в константные модули.
- Набор эталонных фраз и их ожидаемых распознаваний повторно использовать в T24 (регрессия).
