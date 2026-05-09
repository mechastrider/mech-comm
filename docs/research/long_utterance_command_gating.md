# Фильтрация команд в длинных фразах

## Проблема

При открытом микрофоне пользователь может говорить обычные длинные фразы, не адресованные
системе голосового управления. Фонетический анализатор при этом иногда находит внутри такой
фразы локально похожий command span и выполняет команду.

Пример:

```text
[Final] так я вот смотрю ведь мы все тяговый отряду амок атакуем цель
[Executed] to_all_lance -> KeyPress { key: "f1" }
[Executed] attack -> KeyPress { key: "f1" }
```

С точки зрения анализатора это объяснимо: в длинной фразе есть кусок, похожий на
`отряду ... атакуем цель`. С точки зрения UX это опасное ложноположительное
срабатывание: лучше пропустить сомнительную длинную речь, чем нажать клавиши в игре.

## Цель

Добавить execution gate после распознавания команд, который:

- разрешает короткие и компактные команды;
- терпит небольшие вводные слова вроде `ну`, `так`, `давай`;
- отклоняет длинную бытовую речь, где команда занимает только небольшой фрагмент;
- настраивается через `config.yaml`;
- не усложняет сам `PhoneticCommandAnalyzerV2` правилами про UX-безопасность.

## Основное решение: coverage ratio + max extra words

Основная идея: оценивать не только confidence найденной команды, но и то, какую часть
всей фразы занимает найденный command span.

Параметры:

```yaml
command_analyzer:
  execution_gate:
    enabled: true
    long_utterance_min_words: 8
    min_coverage_ratio: 0.65
    max_extra_words: 3
```

Термины:

- `utterance_words` - количество токенов во всем `final_text`;
- `matched_words` - количество токенов, покрытых найденной командой;
- `extra_words = utterance_words - matched_words`;
- `coverage_ratio = matched_words / utterance_words`.

Правило:

```text
если utterance_words >= long_utterance_min_words:
    выполнить команду только если:
        coverage_ratio >= min_coverage_ratio
        extra_words <= max_extra_words
```

Примеры:

```text
весь отряд атакуй цель
utterance=4, matched=4 -> OK

ну весь отряд атакуй цель
utterance=5, matched=4, extra=1 -> OK

так я вот смотрю ведь мы все тяговый отряду амок атакуем цель
utterance=11, matched примерно 3-4, extra примерно 7-8 -> REJECT
```

Значения по умолчанию лучше выбрать консервативно:

- `enabled: true`;
- `long_utterance_min_words: 8`;
- `min_coverage_ratio: 0.65`;
- `max_extra_words: 3`.

## Где добавлять

Лучшее место - `ExecuteCommandUseCase::execute()` в application layer:

```text
FinalText
  -> ExecuteCommandUseCase::execute(text)
  -> CommandAnalyzer::analyze_compound/analyze
  -> command execution gate
  -> execute_one_recognized()
```

Причины:

- `CommandAnalyzer` должен отвечать на вопрос "что похоже на команду?", а не "безопасно ли
  нажимать клавиши в текущем utterance?".
- В `ExecuteCommandUseCase` уже есть полный `text`, список `words`, `CompoundRecognizedCommand.word_span`
  и `RecognizedCommand.word_span`.
- Это единая точка перед реальным side effect: keyboard/system action.
- Здесь легко логировать reject как диагностическое событие, не меняя STT и analyzer.

Предлагаемая форма реализации:

1. Добавить в `AppConfig` / `CommandAnalyzerConfig` вложенную структуру:

```rust
pub struct CommandExecutionGateConfig {
    pub enabled: bool,
    pub long_utterance_min_words: usize,
    pub min_coverage_ratio: f32,
    pub max_extra_words: usize,
}
```

2. Передать config в `ExecuteCommandUseCase::new(...)`.

3. В `execute()` после получения `compounds` и `flat_filtered` посчитать coverage для каждого
   кандидата или группы кандидатов.

4. Для compound-команды использовать `CompoundRecognizedCommand.word_span`.

5. Для flat-команды использовать `RecognizedCommand.word_span`; если span отсутствует, считать
   такой кандидат небезопасным в длинной фразе.

6. Если кандидат отклонен gate-ом, не вызывать `execute_one_recognized()`.

## Важный нюанс для compound

`ExecuteCommandUseCase` сейчас разворачивает compound в листья (`matched_leaves`) и выполняет
их по очереди. Gate должен применяться до разворачивания листьев, к compound целиком.

Иначе можно получить ситуацию, где сам compound не прошел бы coverage-проверку, но отдельный
leaf все равно дошел бы до `execute_one_recognized()`.

## Диагностика

Для отладки стоит добавить отдельное событие или tracing-запись при reject:

```text
source = "execute_command"
reason = "long_utterance_low_coverage"
utterance_words = 11
matched_words = 4
extra_words = 7
coverage_ratio = 0.36
schema_ids = ["to_all_lance", "attack"]
text = "..."
```

Если не хочется расширять `PipelineEvent`, на первом шаге достаточно `tracing::debug!` или
`tracing::info!`, но для JSONL-диагностики отдельное событие полезнее.

## Альтернативы и дополнения

### Hard limit по длине

Полностью не выполнять команды, если `utterance_words > N`.

Плюсы:

- очень просто;
- резко режет бытовую речь.

Минусы:

- запрещает длинные естественные команды;
- плохо работает, если пользователь добавляет несколько вводных слов.

Этот вариант можно оставить как дополнительный параметр:

```yaml
max_utterance_words: null
```

### Position bias

Требовать, чтобы command span начинался близко к началу фразы:

```text
span_start <= max_leading_extra_words
```

Это хорошо режет случаи, где команда случайно обнаружена в хвосте длинной речи. Но как
единственный фильтр слишком жестко: фраза `так, теперь весь отряд атакуй цель` может быть
валидной.

### Activation phrase для длинных фраз

Для длинных utterance требовать явный маркер: `команда`, `приказ`, `отряд`, `чарли`.

Минус: такие слова сами могут случайно появиться в обычной речи, поэтому этот подход лучше
использовать только вместе с coverage/extra words.

### Динамические пороги для длинных фраз

Для `utterance_words >= long_utterance_min_words` повышать `min_confidence` или требовать
больший margin между лучшим и вторым кандидатом.

Это может быть полезным вторым этапом, но хуже объясняется в диагностике и сложнее подбирается,
чем coverage ratio.

## Рекомендация

Первым шагом реализовать `coverage ratio + max extra words` в `ExecuteCommandUseCase` и вынести
параметры в `command_analyzer.execution_gate`.

Минимальный набор регрессий:

- `весь отряд атакуй цель` -> executes;
- `ну весь отряд атакуй цель` -> executes;
- `так я вот смотрю ведь мы все тяговый отряду амок атакуем цель` -> rejected;
- `чарли такой` -> executes;
- `браво займись` -> rejected.
