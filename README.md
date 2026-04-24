# Mech-Comm

Голосовое управление играми: распознавание речи в реальном времени, пресеты команд и эмуляция клавиатуры (Windows).

Реализация — **Rust**, desktop GUI на **egui** (`eframe`), workspace в **корне этого репозитория**.

## Быстрый старт

Из корня репозитория:

```powershell
cargo run -p mech-comm-bootstrap
```

Сборка только UI (без headless bootstrap):

```powershell
cargo run -p mech-comm-presentation-desktop --bin mech-comm-ui
```

Релизный бинарник под Windows MSVC:

```powershell
cargo build --release -p mech-comm-bootstrap --target x86_64-pc-windows-msvc
```

Скрипт ZIP-дистрибутива: [scripts/build_release.ps1](scripts/build_release.ps1).

## Модели и конфиг

- Скопируйте [config.example.yaml](config.example.yaml) в `config.yaml` и укажите пути к моделям (как в примере: каталог Vosk и файл `.onnx` для VAD).
- Рабочие файлы удобно держать в каталоге `./models/` в корне репозитория (рядом с `config.yaml`); подробности — [dist-readme.txt](dist-readme.txt).

### Откуда скачать модели

- **Vosk (распознавание речи)** — официальный список моделей: [https://alphacephei.com/vosk/models](https://alphacephei.com/vosk/models). Скачайте архив (например `vosk-model-small-ru-0.22`), распакуйте в `models/` так, чтобы в `config.yaml` путь указывал на папку с `am`, `conf`, `graph` внутри (как в комментариях к `config.example.yaml`).
- **Silero VAD (детекция речи)** — репозиторий проекта: [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad). Нужен ONNX-файл модели (например `silero_vad.onnx` из релизов или документации репозитория); положите его в `models/` и пропишите путь в `config.yaml`.

Пресеты JSON — каталог [presets/](presets/) рядом с рабочей директорией процесса.

## Лицензия

MIT. Текст: [LICENSE](LICENSE).
