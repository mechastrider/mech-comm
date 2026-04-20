# T24 — Регрессия: паритет с Python-прототипом

**Этап:** 7. Интеграция, регрессия, релиз
**Слаг:** `rust/t24-regression-parity`
**Зависит от:** T23.

## Цель

Сравнить поведение Rust-версии с Python-прототипом на одинаковом наборе аудио- и
текстовых тест-кейсов. Зафиксировать допустимые расхождения.

## Область изменений

- `mech-comm-rs/tests/parity/`:
  - `analyzer_parity.rs` — одинаковый набор фраз + ожидаемых команд прогоняется на
    Rust-анализаторе и результат сверяется с зафиксированным из Python (snapshot).
  - `pipeline_parity.rs` — прогон набора WAV-фикстур; сверка финальных команд и
    относительной задержки (Rust не должен быть медленнее Python > X%).
- Скрипт `scripts/run_parity.ps1`:
  - Запускает Python-прототип на фикстурах, фиксирует результаты в `tests/parity/expected.json`.
  - Запускает Rust-тесты и сравнивает.

## Definition of Done

- [x] Расхождения по распознанным командам ≤ 5% на базовом наборе.
      Результат: **0% расхождений** — 20/20 тест-кейсов полностью совпадают.
- [ ] По задержке: среднее Rust ≤ Python + 20 мс (на одинаковом железе).
      Не проверялось: WAV-фикстуры отсутствуют в репозитории, pipeline_parity
      отложен до появления реальных аудиозаписей.
- [x] В отчёте парности указаны известные расхождения и их причина.
      См. раздел «Известные расхождения» ниже.
- [x] `cargo clippy --tests -- -D warnings` чисто.

## Известные расхождения

1. **Compound commands (SequenceCommand, OneOfCommand)** — Rust `PhoneticCommandAnalyzer`
   работает только с leaf-командами (`extract_leaf_commands`). Python-прототип
   поддерживает рекурсивное сопоставление compound-деревьев. Паритет тестируется
   только на flat leaf-командах. Это осознанное ограничение: compound-поддержка
   в Rust не входит в текущий план миграции.

2. **Overlap resolution ordering** — Python V2 анализатор добавляет критерий
   `word_count_exact_match` вторым приоритетом при сортировке кандидатов.
   Rust и Python V1 используют `(priority DESC, method_priority DESC, similarity DESC,
   span_length DESC)`. Для leaf-команд с одинаковыми priority это не создаёт расхождений.

3. **Фонемная таблица** — полностью идентична между Python и Rust
   (`PHONEME_MAP` == `RussianPhoneticEncoder::char_to_phoneme`).
   Подтверждено 10/10 тестов фонемного кодирования.

4. **Levenshtein similarity** — реализация одинакова (Wagner-Fischer DP,
   нормализация `1 - dist/max_len`). Подтверждено 5/5 тестов с точностью ±0.001.

5. **Токенизация** — оба варианта lower-case + strip non-alphanumeric + split whitespace.
   Подтверждено тестами uppercase и punctuation.

6. **Пороги** — идентичны: phoneme `[0.90, 0.85, 0.80]`, levenshtein `[0.85, 0.75, 0.70]`,
   max_ngram=4.

## Созданные файлы

- `scripts/generate_parity_expected.py` — Python-скрипт генерации snapshot
- `scripts/run_parity.ps1` — PowerShell-обёртка для генерации
- `mech-comm-rs/tests/parity/expected.json` — snapshot результатов Python-анализатора
- `mech-comm-rs/tests/analyzer_parity.rs` — 4 parity-теста:
  - `phoneme_encoding_parity` — 10 строк, все совпадают
  - `levenshtein_similarity_parity` — 5 пар, все в допуске ±0.001
  - `command_analyzer_parity` — 20 кейсов, 0 расхождений по schema_id и confidence
  - `command_count_match_rate` — 100% совпадение (≥ 95% порог)

## Подсказки

- Если Python-результаты меняются — фиксируем их «заморозкой» (копия в репозиторий, хеши).
- При сильном расхождении анализаторов — возможно, откатываемся на общий фонет-модуль; решение принимать в ходе задачи.
