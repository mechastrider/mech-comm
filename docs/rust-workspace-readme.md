# Rust workspace (корень репозитория)

Реализация Mech-Comm на Rust — голосовой ввод для игр; desktop GUI на Tauri v2 + React/Vite.

См. [README.md](README.md) в этом каталоге и корневой [README.md](../README.md).

## Конфигурация

- Дефолты в коде (`AppConfig::default()`).
- Шаблон в репозитории: `[config.example.yaml](../config.example.yaml)`.
- Пользовательский `**config.yaml**` в корне репозитория не коммитится (см. корневой `.gitignore`); создаётся при первом сохранении настроек из UI.
- Загрузка: `ConfigRepository`, флаг `--config`, правила поиска в `YamlConfigRepository`.