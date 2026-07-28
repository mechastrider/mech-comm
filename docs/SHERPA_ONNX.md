# Sherpa-ONNX в Mech-Comm

Практическая памятка по локальному STT backend `sherpa`.

## Быстрый старт

Запуск с Sherpa:

```powershell
# сборка фронтенда + запуск release одной командой (bootstrap исключён из workspace)
./scripts/run.ps1 -- --config config.yaml
# или, собрав фронтенд заранее: cargo app -- --config config.yaml
```

Feature `sherpa` входит в default features `bootstrap`; backend выбирается через
`stt.engine: sherpa` в `config.yaml`.

Минимальный блок `config.yaml`:

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: streaming_transducer
    model_dir: ./models/sherpa-onnx-streaming-zipformer-en-2023-06-26
    language: en
    num_threads: 2
    decoding_method: greedy_search
    hotwords_score: 1.5
```

Sherpa backend ожидает аудио `16 kHz`, `mono`, `i16`; это совпадает с текущим `audio` default.

## Режимы

`streaming_transducer`

- Для online/streaming моделей с файлами `encoder*.onnx`, `decoder*.onnx`, `joiner*.onnx`, `tokens.txt`.
- Дает `[Partial]` во время речи и `[Final]` после `SpeechEnd`.
- Лучший режим для низкой задержки, если есть подходящая streaming-модель.
- Пример: `sherpa-onnx-streaming-zipformer-en-2023-06-26`.

`offline_transducer`

- Для offline transducer моделей с теми же файлами `encoder*.onnx`, `decoder*.onnx`, `joiner*.onnx`, `tokens.txt`, но без online metadata.
- Не дает `[Partial]`; распознает весь VAD-сегмент после `SpeechEnd`.
- Нужен для русской модели `sherpa-onnx-small-zipformer-ru-2024-09-18` (легковесная альтернатива).
- Модель загружается один раз при `start_streaming`; на каждую фразу создается только stream.

`offline_sense_voice`

- Для SenseVoice моделей с файлами `model*.onnx`, `tokens.txt`.
- Не дает `[Partial]`; распознает весь VAD-сегмент после `SpeechEnd`.
- Полезен для поддерживаемых SenseVoice языков, но текущие официальные модели в первую очередь `zh/en/ja/ko/yue`, не русский.

`offline_nemo_ctc`

- Для NeMo EncDec CTC экспортов (GigaAM-v3 CTC и аналоги) с файлами `model*.onnx`, `tokens.txt`.
- Не дает `[Partial]`; распознает VAD-сегмент после `SpeechEnd`.
- Внутри выставляются `feature_dim=64` (mel GigaAM) и `nemo_ctc` config.
- Пример: `sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16`.
- Для голосовых команд предпочтительнее вариант без пунктуации (`v3_ctc`, не `punct`/`e2e`).
- **Hotwords не поддерживаются** (Sherpa: contextual biasing только для transducer). Адаптер не передаёт хотворды в CTC — иначе процесс падает.
- **Декодирование:** только `greedy_search`. `modified_beam_search` и другие методы приводят к аварийному завершению процесса Sherpa.

`offline_nemo_transducer`

- Для NeMo RNN-T / transducer экспортов (GigaAM-v3 RNNT) с `encoder*.onnx`, `decoder*.onnx`, `joiner*.onnx`, `tokens.txt`.
- Не дает `[Partial]`; как у offline transducer по потоку VAD.
- Обязательны `model_type=nemo_transducer` и `feature_dim=64` (адаптер выставляет сам).
- Пример: `sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16`.
- Обычно чуть точнее CTC, но тяжелее на CPU.

## Примеры конфигурации

Английская streaming-модель:

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: streaming_transducer
    model_dir: ./models/sherpa-onnx-streaming-zipformer-en-2023-06-26
    language: en
    num_threads: 2
    decoding_method: greedy_search
    hotwords_score: 1.5
```

Русская GigaAM-v3 RNNT (рекомендуется по умолчанию):

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: offline_nemo_transducer
    model_dir: ./models/sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16
    language: ru
    num_threads: 4
    decoding_method: greedy_search
    hotwords_score: 1.5
```

Русская Zipformer (легковесная, offline transducer):

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: offline_transducer
    model_dir: ./models/sherpa-onnx-small-zipformer-ru-2024-09-18
    language: ru
    num_threads: 4
    decoding_method: greedy_search
    hotwords_score: 1.5
```

GigaAM-v3 CTC (русский, без hotwords):

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: offline_nemo_ctc
    model_dir: ./models/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16
    language: ru
    num_threads: 4
    decoding_method: greedy_search
    hotwords_score: 1.5
```

SenseVoice:

```yaml
stt:
  engine: sherpa
  sherpa:
    mode: offline_sense_voice
    model_dir: ./models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17-int8
    language: auto
    num_threads: 4
    decoding_method: greedy_search
    hotwords_score: 1.5
```

Модели GigaAM доступны в мастере первого запуска (выбор + скачивание) и на
[asr-models](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models).

## Модели и файлы

Скачать модели можно из официального release `asr-models`:

https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models

Документация со списками моделей:

https://k2-fsa.github.io/sherpa/onnx/pretrained_models/

Текущий auto-detect:

- Для `encoder/decoder/joiner` моделей выбирает `.int8.onnx`, если рядом есть обычный `.onnx` и ровно одна int8-версия.
- Если несколько подходящих файлов одного типа и нет единственной `.int8.onnx`, backend вернет ошибку `ambiguous`.
- `model_dir` должен указывать на распакованную папку модели, не на `.tar.bz2`.

## Задержка

Для `streaming_transducer` задержка обычно ниже: partial results приходят во время речи, final появляется после `SpeechEnd`.

Для `offline_transducer`, `offline_sense_voice`, `offline_nemo_ctc` и
`offline_nemo_transducer` задержка складывается из:

- ожидания конца речи в VAD (`vad.min_silence_ms`);
- длины накопленного сегмента;
- времени offline decode.

Рекомендации для голосовых команд:

```yaml
vad:
  pre_buffer_ms: 300
  min_speech_ms: 100
  min_silence_ms: 220

stt:
  sherpa:
    num_threads: 4
```

Если команда обрезается в начале, увеличить `vad.pre_buffer_ms` до `400-500`.

Если final появляется слишком поздно после того, как речь уже закончилась, уменьшить `vad.min_silence_ms` до `180-250`. Слишком маленькое значение может резать длинные фразы на части.

Если CPU слабый или игра начинает проседать, вернуть `num_threads: 2`.

## Hotwords

В текущем Mech-Comm hotwords для Sherpa собираются из активного profile:

- источник — фразы команд (whole-command phrases);
- при смене profile hotwords обновляются автоматически;
- при активном STT backend Sherpa перезапускается, чтобы применить новый набор.

Параметр веса:

```yaml
stt:
  sherpa:
    hotwords_score: 1.5
```

Практические рекомендации:

- Базово использовать hotwords из фраз, а не из отдельных слов: меньше ложных срабатываний.
- Отдельные слова использовать точечно (редкие доменные термины), если нужно поднять recall.
- `hotwords_score` повышать постепенно; слишком высокий вес приводит к «натягиванию» распознавания на hotword.

## Диагностика

В UI включить фильтры:

- `Speech` — увидеть `SpeechStart` / `SpeechEnd`;
- `STT` — увидеть `[Partial]` / `[Final]`;
- `Err` — увидеть ошибки и fallback.

Если есть `SpeechStart/SpeechEnd`, но нет STT:

- проверить, что приложение запущено с `--features sherpa`;
- проверить `stt.engine: sherpa`;
- проверить `stt.sherpa.mode` под тип модели;
- проверить, что `model_dir` существует и содержит ожидаемые `.onnx` + `tokens.txt`.

Типичные ошибки:

- `encoder_dims does not exist in the metadata`: offline transducer модель открыта как `streaming_transducer`; поставить `mode: offline_transducer`.
- `ambiguous`: в папке несколько файлов под один slot; оставить одну версию или использовать `.int8.onnx`.
- Нет `[Partial]` в русском режиме: это нормально для `offline_transducer`; будет только `[Final]`.

Для сохранения аудио-сегментов:

```yaml
dev:
  enabled: true
  diagnostics:
    write_audio_segments: true
```

Сегменты лежат в `var/diag/session-*/audio/utt-*.wav`.
