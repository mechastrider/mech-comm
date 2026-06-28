# Диагностика производительности pipeline

Расширенная диагностика включается существующим параметром `dev.enabled: true`.
Она предназначена для поиска задержек на пути от захвата аудио до отправки
клавиши и не выполняет файловые операции в потоках audio/STT/event processor.

## Артефакты сессии

Сессия создаётся лениво при первом событии в
`var/diag/session-<timestamp>-<pid>/`:

- `session_meta.json` — версия схемы, приложения, ОС и снимок конфигурации;
- `events.jsonl` — события pipeline с `utterance_id`, `channel_seq`, глубиной и
  временем ожидания event queue;
- `performance.jsonl` — STT jobs, analyzer/keyboard spans, секундные окна и
  автоматические аномалии;
- `summary.json` — итоговые счётчики и p50/p95/p99/max при штатном завершении;
- `audio/*.wav` — только при `write_audio_segments: true`;
- `problem_reports/` — сохранённые из UI отчёты о проблемах STT.

Текст распознанной речи пишется только в `events.jsonl`, если включён
`log_jsonl`. В `performance.jsonl` находятся идентификаторы, размеры и тайминги,
но нет текста. WAV остаётся под отдельным флагом.

## Что смотреть при лагах

Начинайте с `summary.json`, затем найдите в `performance.jsonl` записи
`record_type: "anomaly"` и соседние секундные `window`:

- `audio.queue_age_ms`, `queue_max_depth`, `dropped_delta` показывают отставание
  audio consumer;
- `stt.queued/running/peak` и `job_us` показывают накопление offline STT jobs;
- `event_channel.wait_us/max_depth` показывают очередь перед analyzer;
- `commands.final_to_analysis_ms`, `analyzer_us` и
  `final_to_keyboard_ms` разделяют задержку анализа и исполнения;
- `host` содержит system/process CPU и память;
- `diagnostics` показывает, успевал ли собственный writer.

Все длительности измеряются монотонными часами. `ts_unix_ms` служит для
сопоставления с OBS/обычными логами, `mono_us` — для точного порядка внутри
сессии.

## Автоматические аномалии

Раз в секунду создаётся не более одной записи с причинами: drops, заполнение или
возраст audio queue, медленные callback/STT/analyzer, ожидание event queue,
задержка до keyboard dispatch, высокая загрузка CPU или нехватка памяти.
Пороговые значения нужны только для быстрых меток; сырые значения сохраняются
независимо от них.

Для анализа агенту достаточно передать каталог одной проблемной сессии. Если
аудио или речь нельзя передавать, удалите `audio/` и `events.jsonl` —
`performance.jsonl` и `summary.json` остаются пригодными для анализа задержек.
