# T18 — Config: YAML-репозиторий

**Этап:** 5. Анализатор команд и выполнение
**Ветка:** `rust/t18-config-yaml`
**Зависит от:** T05.

## Цель

Реализовать `YamlConfigRepository` — адаптер порта `ConfigRepository`,
хранящий `AppConfig` в YAML.

## Область изменений

`crates/infrastructure/src/config/yaml_config_repository.rs`:

- Зависимость: `serde_yaml = "0.9"`.
- Методы:
  - `load()` — читает `config.yaml` или падает с `AppError::Config`.
  - `save(&AppConfig)` — пишет через tmp-файл + `rename`.
- Источники в порядке приоритета:
  1. Путь из CLI (`--config`).
  2. `./config.yaml` в текущем каталоге.
  3. `%APPDATA%/mech-comm/config.yaml` (Windows) / `$XDG_CONFIG_HOME/mech-comm/config.yaml`.
  4. Дефолтный конфиг (in-code).
- Слоистость: поверх дефолтов мержить значения из файла (deep merge через `serde_json::Value` или руками).

## Definition of Done

- [ ] Тест: отсутствует файл → возвращаются дефолты.
- [ ] Тест: частичный yaml перекрывает только указанные поля, остальные из defaults.
- [ ] Тест: невалидный yaml → `AppError::Config` с указанием строки/колонки.
- [ ] Atomic save: симуляция ошибки на `write` не оставляет повреждённый `config.yaml`.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Для deep merge удобно: `serde_yaml::Value` → merge → `serde_yaml::from_value::<AppConfig>`.
- Все пути нормализуем через `std::path::PathBuf` и проверяем существование директории при `save`.
