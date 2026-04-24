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

Скрипт ZIP-дистрибутива: [`scripts/build_release.ps1`](scripts/build_release.ps1).

## Модели и конфиг

- Скопируйте [`config.example.yaml`](config.example.yaml) в `config.yaml` и укажите пути к моделям.
- Vosk и Silero VAD кладите под `./models/` (см. [`dist-readme.txt`](dist-readme.txt)).
- Пресеты JSON — каталог [`presets/`](presets/) рядом с рабочей директорией процесса.

## Документация

Индекс: [`docs/README.md`](docs/README.md).

## Лицензия

MIT. Текст: [`LICENSE`](LICENSE).
