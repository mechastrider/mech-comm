# Трекер задач Rust-миграции

Единый источник правды по статусу задач. Каждая строка — отдельная задача-карточка в `[tasks/](tasks/)`.

## Легенда статусов

- `[ ]` — todo (не начата)
- `[~]` — in progress (в работе)
- `[x]` — done (готова, есть коммит)
- `[!]` — blocked (нужен внешний ответ/ресурс)

## Правила работы

- Одновременно в статусе `[~]` должна быть **не более одной задачи**.
- Переход в `[x]` выполняется командой `/complete` (коммит и push на `main`, без отдельной ветки).
- Новая задача берётся командой `/continue` (она же переводит её в `[~]`).

---

## Этап 1. Workspace и архитектурный каркас


| ID  | Задача                                                                      | Слаг                                     | Статус |
| --- | --------------------------------------------------------------------------- | ---------------------------------------- | ------ |
| T01 | [Cargo workspace и пустые крейты](tasks/T01-workspace-setup.md)             | `rust/t01-workspace-setup`               | `[x]`  |
| T02 | [Domain: сущности и value-объекты](tasks/T02-domain-entities.md)            | `rust/t02-domain-entities`               | `[x]`  |
| T03 | [Domain: ошибки (`AppError`) и `Result`-алиасы](tasks/T03-domain-errors.md) | `rust/t03-domain-errors`                 | `[x]`  |
| T04 | [Application: ports (traits)](tasks/T04-application-ports.md)               | `rust/t04-application-ports`             | `[x]`  |
| T05 | [Application: DTO (`AppConfig`, события)](tasks/T05-application-dto.md)     | `rust/t05-application-dto`               | `[x]`  |
| T06 | [Application: скелеты use case](tasks/T06-application-usecases-skeleton.md) | `rust/t06-application-usecases-skeleton` | `[x]`  |
| T07 | [Bootstrap: логирование и panic hook](tasks/T07-bootstrap-logging.md)       | `rust/t07-bootstrap-logging`             | `[x]`  |


## Этап 2. Keyboard adapter


| ID  | Задача                                                                                       | Слаг                                 | Статус |
| --- | -------------------------------------------------------------------------------------------- | ------------------------------------- | ------ |
| T08 | [Keyboard: noop/mock адаптер](tasks/T08-keyboard-noop.md)                                    | `rust/t08-keyboard-noop`              | `[x]`  |
| T09 | [Keyboard: Windows `SendInput` (tap/press/release)](tasks/T09-keyboard-windows-sendinput.md) | `rust/t09-keyboard-windows-sendinput` | `[x]`  |
| T10 | [Keyboard: combo, hold и scan codes](tasks/T10-keyboard-combos-hold.md)                      | `rust/t10-keyboard-combos-hold`       | `[x]`  |


## Этап 3. Audio capture и VAD


| ID  | Задача                                                                          | Слаг                             | Статус |
| --- | ------------------------------------------------------------------------------- | --------------------------------- | ------ |
| T11 | [Audio: `cpal`-адаптер захвата](tasks/T11-audio-cpal.md)                        | `rust/t11-audio-cpal`             | `[x]`  |
| T12 | [Audio: устройства, переключение, метрики](tasks/T12-audio-device-switching.md) | `rust/t12-audio-device-switching` | `[x]`  |
| T13 | [VAD: Silero-адаптер с pre-buffer](tasks/T13-vad-silero.md)                     | `rust/t13-vad-silero`             | `[x]`  |


## Этап 4. STT adapter


| ID  | Задача                                                                         | Слаг                           | Статус |
| --- | ------------------------------------------------------------------------------ | ------------------------------- | ------ |
| T14 | [STT: Vosk adapter (streaming)](tasks/T14-stt-vosk-adapter.md)                 | `rust/t14-stt-vosk-adapter`     | `[x]`  |
| T15 | [STT: partial/final + `finalize_utterance](tasks/T15-stt-streaming-events.md)` | `rust/t15-stt-streaming-events` | `[x]`  |


## Этап 5. Анализатор команд и выполнение


| ID  | Задача                                                                             | Слаг                              | Статус |
| --- | ---------------------------------------------------------------------------------- | ---------------------------------- | ------ |
| T16 | [Command analyzer (фонетика, n-gram, приоритеты)](tasks/T16-command-analyzer.md)   | `rust/t16-command-analyzer`        | `[x]`  |
| T17 | [Preset repository (JSON-пресеты)](tasks/T17-preset-repository.md)                 | `rust/t17-preset-repository`       | `[x]`  |
| T18 | [Config: YAML-репозиторий конфигурации](tasks/T18-config-yaml.md)                  | `rust/t18-config-yaml`             | `[ ]`  |
| T19 | `[ExecuteCommandUseCase`: action → keyboard](tasks/T19-execute-command-usecase.md) | `rust/t19-execute-command-usecase` | `[ ]`  |


## Этап 6. Desktop UI (egui / eframe)


| ID  | Задача                                                                              | Слаг                                 | Статус |
| --- | ----------------------------------------------------------------------------------- | ------------------------------------- | ------ |
| T20 | [Presentation: скелет `eframe`-приложения](tasks/T20-presentation-egui-skeleton.md) | `rust/t20-presentation-egui-skeleton` | `[ ]`  |
| T21 | [Presentation: controller и view-model](tasks/T21-presentation-controller.md)       | `rust/t21-presentation-controller`    | `[ ]`  |
| T22 | [Presentation: метрики и лог событий в UI](tasks/T22-presentation-metrics.md)       | `rust/t22-presentation-metrics`       | `[ ]`  |


## Этап 7. Интеграция, регрессия, релиз


| ID  | Задача                                                                    | Слаг                                 | Статус |
| --- | ------------------------------------------------------------------------- | ------------------------------------- | ------ |
| T23 | [Интеграционные тесты пайплайна](tasks/T23-integration-pipeline-tests.md) | `rust/t23-integration-pipeline-tests` | `[ ]`  |
| T24 | [Регрессия: паритет с Python-прототипом](tasks/T24-regression-parity.md)  | `rust/t24-regression-parity`          | `[ ]`  |
| T25 | [Release build под Windows](tasks/T25-release-build.md)                   | `rust/t25-release-build`              | `[ ]`  |


---

## Сквозные критерии качества (для каждой задачи)

- Нет нарушения направленности зависимостей Clean Architecture.
- Добавлены/обновлены тесты и документация.
- Ошибки логируются с контекстом (`tracing`), не подавляются.
- Файлы, не имеющие отношения к задаче, не трогаются.

