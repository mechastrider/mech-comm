# PHONETIC_ANALYZER_V3_CONCEPT

Дата актуализации: 2026-05-16

Документ фиксирует фактическое поведение `PhoneticCommandAnalyzerV3` по текущей реализации в коде.

## 1. Назначение V3

`PhoneticCommandAnalyzerV3` нужен для устойчивого распознавания команд при STT-ошибках:

1. дробление одного слова на несколько коротких токенов;
2. фонетические подмены адресата/директивы;
3. шумные длинные фразы, где командный кусок должен отфильтровываться.

Ключевой подход: генерировать несколько входных гипотез (склейки + STT-confusion-варианты), затем выбирать лучший кандидат по скорингу с `hard reject` по `min_confidence`.

## 2. Фактический пайплайн V3

Порядок в `crates/infrastructure/src/command/phonetic_analyzer_v3.rs`:

1. `ensure_index_current()`:
   - индекс команд кэшируется;
   - при изменении дерева команд пересобирается автоматически по fingerprint.
2. Нормализация входа (`normalize_source_text`):
   - `lowercase`;
   - `ё`/`Ё` сворачивается в `е` (STT выдаёт одну и ту же фразу то с `ё`, то с `е`);
   - все не `is_alphanumeric()` символы заменяются пробелом.
3. Токенизация по пробелам.
4. Early gate по значимым словам:
   - считается не все токены, а только `significant_word_count`;
   - короткие токены (`<= short_word_max_len`) и ряд stop-like слов не считаются;
   - если `significant > early_gate_max_words`, команда сразу отвергается.
5. Генерация вариаций входа:
   - n-граммы от `N=max_ngram_length` до `1`;
   - базовые варианты;
   - склейки коротких токенов;
   - дополнительные STT-confusion гипотезы.
6. Retrieval:
   - полный проход по `expanded_phrases` (full scan);
   - сортировка кандидатов: phoneme similarity -> priority -> word_count -> phrase length;
   - берутся top-N.
7. Scoring кандидатов и выбор лучшего.
8. `hard reject`: если `best.score.final_score < min_confidence`, возврат пустого результата.
9. Преобразование результата:
   - для compound: возвращается `CompoundRecognizedCommand`;
   - `analyze()` разворачивает compound в плоский список `matched_leaves`.

## 3. Реализованные ограничения и эвристики

### 3.1 Склейка коротких токенов

Склейка работает только в непрерывном run коротких токенов:

1. токен может стартовать merge только если `len <= short_word_max_len`;
2. merge длиной минимум 2 токена;
3. ограничение `DEFAULT_MAX_MERGED_CHARS = 10`;
4. вариации дедуплицируются.

Это снижает агрессивные «фантазийные» склейки.

### 3.2 STT-confusion гипотезы

Реализация использует набор `STT_CONFUSION_PATTERNS` (в коде сейчас 26 шаблонов), например:

1. `ответ -> отряд`
2. `он такой -> атакуй`
3. `брал -> браво`
4. `что это -> чарли`
5. `а то это -> отряд`

Так как вход уже свёрнут `ё -> е` на этапе нормализации, паттерны `STT_CONFUSION_PATTERNS` используют только `е`-написание (дубли `ё`/`е` удалены).

Применение:

1. строятся варианты с одной подменой;
2. затем варианты с двумя подменами поверх первой;
3. варианты дедуплицируются.

Каждая подмена увеличивает `confusion_count`, который позже штрафует score.

### 3.3 Early gate (значимые слова)

Помимо коротких токенов, как stop-like считаются слова:

`когда`, `который`, `которые`, `между`, `вроде`, `чтобы`, `чтоб`, `потом`, `такой`, `такая`, `такие`, `типа`, `просто`, `вообще`.

Цель: не блокировать фразы из «служебного шума», но блокировать длинные нерелевантные высказывания.

## 4. Scoring (текущее состояние)

### 4.1 Базовые компоненты

Для всех кандидатов считаются:

1. `phoneme_similarity`
2. `text_similarity` (по строке без пробелов)
3. `length_similarity` (по числу сегментов)

### 4.2 Весовая формула

1. Single-leaf:
   - `0.60 * phoneme + 0.30 * text + 0.10 * length`
2. Compound:
   - `0.50 * phoneme + 0.20 * text + 0.10 * length + 0.20 * structural_support`
   - `structural_support = 0.70 * leaf_similarity + 0.30 * leaf_completeness`

### 4.3 Leaf-aware поддержка compound

Для compound дополнительно считается оптимальное разбиение входных токенов по leaf-частям:

1. `leaf_similarity` (средняя похожесть по leaf);
2. `leaf_min_similarity` (минимум по leaf);
3. `leaf_completeness` (средняя полнота покрытия leaf).

Guard:

1. если `leaf_min_similarity <= 0.60`, итоговый score ограничивается `<= 0.69`;
2. при дефолтном `min_confidence = 0.70` такой кандидат не проходит.

### 4.4 Confusion penalty

После базового score применяется штраф:

`final_score -= confusion_count * 0.02`

## 5. Конфигурация и дефолты

Дефолты (`AppConfig::default()`):

1. `command_analyzer.min_confidence = 0.70`
2. `command_analyzer.max_ngram_length = 4`
3. `command_analyzer.v3.early_gate_max_words = 8`
4. `command_analyzer.v3.top_n = 5`
5. `command_analyzer.v3.short_word_max_len = 3`
6. `execution_gate.enabled = true`
7. `execution_gate.long_utterance_min_words = 8`
8. `execution_gate.min_coverage_ratio = 0.65`
9. `execution_gate.max_extra_words = 3`

Factory V3 использует эти значения из `CommandAnalyzerConfig` напрямую.

## 6. Диагностика

`MECH_COMM_ANALYZER_DIAG=1` включает подробный вывод top-кандидатов:

1. `variation`
2. `final_score`
3. `phoneme/text/length`
4. `leaf_similarity`, `leaf_min_similarity`, `leaf_completeness`
5. `confusion_penalty`
6. span токенов

Логи идут через `tracing::info!` и дублируются в `stderr`.

## 7. Интеграционные тесты V3 (актуально)

Основной файл: `tests/mw5_integration_v3.rs`.

Покрытие включает:

1. `analyze_exact_phrases_from_profile` (большой parity-набор);
2. `selected_stt_confusion_phrases_match_expected`;
3. `raw_analyzer_rejects_session_false_positives`;
4. `execution_gate_rejects_long_utterance_low_coverage_for_compound`;
5. `execution_gate_allows_compact_compound_match`;
6. `analyzer_is_fast` (порог времени на exact/fuzzy сценарии).

Примеры зафиксированных кейсов:

1. Позитивные:
   - `а то это такой цель` -> `order: to_all_lance + attack`
   - `браво займись` -> `order: to_second_lancemate + attack`
2. Негативные:
   - `альфа доложи обстановку` -> пусто
   - `брала что у нас на радах` -> пусто

## 8. Что важно помнить при доработках

1. `hard reject` по `min_confidence` и `execution_gate` - разные уровни защиты; их нельзя рассматривать как взаимозаменяемые.
2. STT-confusion паттерны - ограниченный компенсационный слой, а не возврат к legacy alias-словарю.
3. При изменении скоринга/паттернов нужно обновлять интеграционные регрессии в `mw5_integration_v3`.
