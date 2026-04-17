# T17 — Preset repository (JSON-пресеты)

**Этап:** 5. Анализатор команд и выполнение
**Ветка:** `rust/t17-preset-repository`
**Зависит от:** T02, T04.

## Цель

Реализовать `JsonPresetRepository` — хранение пресетов команд в JSON-файлах,
совместимых с Python-прототипом.

## Область изменений

`crates/infrastructure/src/command/preset_repository.rs`:

- Методы:
  - `list_presets() -> AppResult<Vec<PresetSummary>>`
  - `load_preset(id: &str) -> AppResult<Preset>`
  - `save_preset(preset: &Preset) -> AppResult<()>`
  - `delete_preset(id: &str) -> AppResult<()>`
- `Preset { id, name, commands: Vec<CommandSchema> }` — сериализуется через `serde_json`.
- Путь к каталогу пресетов — из `AppConfig` (`presets_dir`), по умолчанию `./presets/`.
- Совместимость: если встречается Python-поле неизвестного вида — логируем `warn`,
  не падаем (forward-compat).

## Definition of Done

- [ ] Roundtrip-тест: load → save → load → равны по содержимому.
- [ ] Тест на совместимость с реальными JSON-пресетами из `prototype/presets/` (не менее 2 пресетов).
- [ ] Ошибки IO/парсинга → `AppError::Preset` с указанием файла.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто.

## Подсказки

- Используем `#[serde(rename_all = "snake_case")]` — чтобы совпасть с Python-версией.
- `save_preset` сначала пишет в tmp-файл, потом `rename` (atomic write).
