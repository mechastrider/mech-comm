# PHONETIC_ANALYZER_V2: точный пошаговый пайплайн

Документ описывает, как **сейчас** работает `PhoneticCommandAnalyzerV2` в Rust:
`crates/infrastructure/src/command/phonetic_analyzer_v2.rs`.

## 1. Инициализация анализатора

При `PhoneticCommandAnalyzerV2::new(...)`:

1. Берётся snapshot `command_nodes` из `Arc<RwLock<Vec<CommandNode>>>`.
2. Считается fingerprint дерева команд (`fingerprint_nodes`), чтобы отслеживать изменения пресета.
3. Строится индекс (`build_index`) с развёрнутыми фразами.
4. Если пороги не переданы:
   - `phoneme_thresholds = [0.90, 0.85, 0.80]`
   - `levenshtein_thresholds = [0.85, 0.75, 0.70]`
5. `max_ngram_length` минимум 1 (`max_ngram_length.max(1)`).

## 2. Разворачивание дерева команд в плоские комбинации

Функция: `expand_node`.

Поведение по типам:

1. `Leaf`:
   - Для каждой `phrase_variation` создаётся отдельная expansion.
   - В expansion записываются:
     - `phrase_parts` (слова фразы),
     - `leaf_ids` (один id текущего leaf),
     - `leaf_phrases` (один сегмент-phrase этого leaf).

2. `OneOf`:
   - Результат = объединение expansions всех детей.

3. `Sequence`:
   - Результат = декартово произведение expansions детей.
   - Слова, `leaf_ids` и `leaf_phrases` конкатенируются в порядке детей.

Пример:

- `Sequence(order) = [Leaf(subject: "отряд"), Leaf(cmd: "атакуй")]`
- Итоговая expansion:
  - `phrase_parts = ["отряд", "атакуй"]`
  - `leaf_ids = ["subject", "cmd"]`
  - `leaf_phrases = [["отряд"], ["атакуй"]]`

## 3. Построение индексов

Функция: `build_index`.

Для каждой `ExpandedPhrase` сохраняется:

1. `phrase` (например, `"отряд атакуй"`),
2. `phonemes = encoder.encode(phrase)`,
3. `first_word_phonemes = encoder.encode(first_word)`,
4. `word_count`,
5. `root_id`, `root_priority`,
6. `leaf_ids`, `leaf_phrases`.

Дополнительно строятся структуры:

1. `bk_tree` по `first_word_phonemes`.
2. `first_word_index: first_word_phonemes -> [expanded_idx]`.
3. `exact_phonemes_index: phonemes -> [expanded_idx]`.
4. `exact_phrase_index: phrase -> [expanded_idx]`.

## 4. Авто-обновление индекса при смене пресета

Функция: `ensure_index_current`.

1. Перед анализом берётся новый snapshot.
2. Считается новый fingerprint.
3. Если fingerprint изменился — индекс полностью перестраивается.

Это позволяет держать один и тот же analyzer при изменении дерева команд в runtime.

## 5. Входной пайплайн анализа (`analyze_inner`)

### Шаг 5.1. Предварительные выходы

Если `words` пустой или после обработки нет токенов/нграмм — возвращается пустой `AnalyzeOutput`.

### Шаг 5.2. Токенизация

Функция: `tokenize`.

1. Склейка `words.join(" ")`.
2. `to_lowercase`.
3. Каждый не `is_alphanumeric()` символ заменяется на пробел.
4. `split_whitespace`.

Пример:

- вход: `["А", "ты", "это,", "атакуй!"]`
- токены: `["а", "ты", "это", "атакуй"]`

### Шаг 5.3. Нормализация alias-цепочек STT

Функция: `normalize_tokens`.

Проход слева направо:

1. На текущем индексе проверяются `PHONETIC_TOKEN_ALIASES`.
2. Если найдено совпадение `from`, в выход добавляется `to`.
3. Для каждого добавленного токена сохраняется `original_span = (start_idx, end_idx)` исходной фразы.
4. Если alias не найден — токен копируется как есть, span `(i, i+1)`.

Пример:

- вход: `["а","ты","это","атакуй"]`
- alias: `["а","ты","это"] -> ["отряд"]`
- результат:
  - `normalized.tokens = ["отряд","атакуй"]`
  - `original_spans = [(0,3),(3,4)]`

### Шаг 5.4. Генерация n-грамм

Функция: `generate_ngrams`.

1. N идёт от `max_n` к `1`.
2. Для каждого окна сохраняется:
   - `phrase`,
   - `start/end` в нормализованных токенах,
   - `original_start/original_end` через `original_spans`.

Пример для `["отряд","атакуй"]`, `max_n=4`:

1. `"отряд атакуй"`: `start=0,end=2, original=(0,4)`
2. `"отряд"`: `start=0,end=1, original=(0,3)`
3. `"атакуй"`: `start=1,end=2, original=(3,4)`

## 6. Поиск кандидатов (`find_candidates`)

Для каждой n-граммы:

1. Если её позиции уже полностью покрыты ранее найденным **точным** кандидатом, n-грамма пропускается (`covered_positions`).
2. Считается `ngram_phonemes = encode(ngram.phrase)`.
3. Проверка в порядке:

### 6.1 Exact phrase

Ищем `exact_phrase_index[ngram.phrase]`.

Условия:

1. `abs(ngram_len - expanded.word_count) <= 2`.
2. Для compound-целей проходит `fuzzy_compound_has_anchor`.

Если ок:

- добавляется кандидат:
  - `method = Exact`
  - `similarity = 1.0`
  - `leaf_consistency = 1.0`

### 6.2 Exact phoneme

Ищем `exact_phonemes_index[ngram_phonemes]`.

Условия:

1. `abs(ngram_len - expanded.word_count) <= 2`.
2. Для compound — anchor-проверка.

Если ок:

- кандидат:
  - `method = Phoneme`
  - `similarity = 1.0`
  - `leaf_consistency = compound_leaf_consistency(...)`

### 6.3 Fuzzy: BK-tree + similarity

1. Берётся первое слово n-граммы.
2. Считается его фонетика `first_word_phonemes`.
3. Выбирается радиус BK-tree:
   - длина <= 3: `1`
   - длина <= 5: `2`
   - иначе: `3`
4. BK-tree возвращает похожие фонетические ключи первого слова.
5. Через `first_word_index` получаем ограниченный список `potential_indices`.
6. Если список пуст — fallback: сканируются все `expanded_phrases`.

Для каждого кандидата `expanded`:

1. Фильтр длины: `abs(ngram_len - expanded.word_count) <= 2`.
2. Exact-дубликаты пропускаются:
   - если `ngram.phrase == expanded.phrase` или
   - `ngram_phonemes == expanded.phonemes`.
3. Считается `phoneme_sim = levenshtein_similarity(ngram_phonemes, expanded.phonemes)`.
   - если `phoneme_sim >= phoneme_threshold(ngram_len)`:
     - проверяется anchor для compound;
     - добавляется `MatchMethod::Phoneme`.
4. Иначе считается `char_sim = levenshtein_similarity(ngram.phrase, expanded.phrase)`.
   - если `char_sim >= levenshtein_threshold(ngram_len)`:
     - проверяется anchor для compound;
     - добавляется `MatchMethod::Levenshtein`.

## 7. Anchor-фильтр для compound (`fuzzy_compound_has_anchor`)

Для `expanded.leaf_ids.len() <= 1` всегда `true`.

Для compound:

1. Берётся множество слов из n-граммы.
2. Для каждого leaf считаются exact-совпадения токенов и их позиции внутри leaf-фразы.
3. Возвращается `true`, если выполнено хотя бы одно:
   - есть anchor не в subject-части (`non_subject_has_anchor`),
   - в subject совпало минимум 2 слова,
   - в subject есть >=1 совпадение и есть однословный directive leaf.

Идея: отсеять случайные fuzzy-совпадения compound-команд.

## 8. Оценка согласованности leaf-сегментов (`compound_leaf_consistency`)

Нужно только для compound.

1. N-грамма разбивается на сегменты под каждый leaf через DP (`leaf_partition_score`).
2. Для каждого сегмента считается:
   - `char_sim` между сегментом и leaf_phrase,
   - `phoneme_sim` между их фонетикой,
   - берётся `max(char_sim, phoneme_sim)`.
3. Ищется лучший суммарный score разбиения.
4. Итог = средний score по числу leaf, ограниченный `[0,1]`.

## 9. Разруливание пересечений (`resolve_overlaps`)

Кандидаты сортируются по приоритету:

1. `method`: `Exact > Phoneme > Levenshtein`.
2. Совпадение длины окна с `expanded.word_count`.
3. Rank-score:
   - flat: `similarity`,
   - compound: `similarity * (0.75 + 0.25 * leaf_consistency)`.
4. Длина n-граммы (длиннее выше).
5. `root_priority` (выше лучше).

После сортировки greedy-выбор:

1. Кандидат берётся, если его позиции ещё не заняты.
2. Его позиции помечаются занятыми.
3. Финальный список сортируется по `start_idx`.

## 10. Формирование выхода

### 10.1 Flat-команды (`to_recognized_commands`)

1. Для single-leaf expansion создаётся один `RecognizedCommand`.
2. Для multi-leaf expansion создаётся `RecognizedCommand` на каждый leaf.
3. `confidence = similarity.clamp(0,1)`.
4. Передаётся `word_span = (original_start_idx, original_end_idx)`.

### 10.2 Compound-команды (`to_compound_commands`)

1. Берутся только expansions с `leaf_ids.len() > 1`.
2. Собираются `matched_leaves` (`RecognizedCommand` по каждому leaf).
3. Создаётся `CompoundRecognizedCommand`:
   - `root_id`,
   - `matched_leaves`,
   - `confidence`,
   - `matched_words` (из `expanded.phrase`),
   - `word_span` в оригинальных токенах.

### 10.3 Разница `analyze` и `analyze_compound`

`analyze(words)`:

1. Если найден хотя бы один compound — возвращает `matched_leaves` compound-команд.
2. Иначе возвращает flat-команды, отфильтрованные по `min_confidence`.

`analyze_compound(words)`:

1. Если есть compound — возвращает их.
2. Иначе возвращает пустой список.

## 11. Сквозной пример пайплайна

Условие в индексе:

1. `Sequence(order)`:
   - leaf `to_all`: `"отряд"`
   - leaf `attack`: `"атакуй"`
2. Развёрнутая фраза: `"отряд атакуй"`, `leaf_ids=["to_all","attack"]`.

Вход:

1. `words = ["а","ты","это","атакуй"]`

Пайплайн:

1. `tokenize` -> `["а","ты","это","атакуй"]`
2. `normalize_tokens`:
   - `["а","ты","это"] -> ["отряд"]`
   - итого `["отряд","атакуй"]`
   - spans `[(0,3),(3,4)]`
3. `generate_ngrams`:
   - `"отряд атакуй"` `(start=0,end=2, original=(0,4))`
   - `"отряд"` `(0,1, original=(0,3))`
   - `"атакуй"` `(1,2, original=(3,4))`
4. `find_candidates`:
   - `"отряд атакуй"` находится в `exact_phrase_index`
   - создаётся `MatchMethod::Exact`, `similarity=1.0`
5. `resolve_overlaps` оставляет этот кандидат.
6. `to_compound_commands` создаёт `CompoundRecognizedCommand(root_id="order", leaves=[to_all, attack], confidence=1.0, span=(0,4))`.
7. `analyze_compound` вернёт этот compound.
8. `analyze` вернёт его `matched_leaves` как плоский список.

