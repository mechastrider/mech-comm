# T20 — Presentation: скелет `eframe`-приложения

**Этап:** 6. Desktop UI
**Ветка:** `rust/t20-presentation-egui-skeleton`
**Зависит от:** T01.

## Цель

Поднять минимальный `eframe`-скелет `crates/presentation_desktop` с тремя панелями:
Top (управление), Central (лог распознавания), Side (настройки).

## Область изменений

`crates/presentation_desktop/`:

- Зависимость: `eframe = "0.28"` (сверить актуальную), `egui = { version = "0.28" }`.
- `MechCommApp { state: Arc<RwLock<AppViewState>>, ... }`.
- `impl eframe::App for MechCommApp`:
  - Top panel: кнопки `Start`, `Stop`, селект устройства, индикатор статуса.
  - Central: список последних `N` `PipelineEvent` (прокручиваемый).
  - Side (справа, collapsible): настройки VAD/STT/Keyboard (read-only в этой задаче).
- Запуск через `eframe::run_native("Mech-Comm", options, Box::new(|_| Box::new(MechCommApp::default())))`.

## Definition of Done

- [ ] `cargo run -p presentation_desktop --bin mech-comm-ui` запускает окно без интеграции со STT/audio.
- [ ] Разметка масштабируется (DPI-aware), дёрганий шрифтов нет.
- [ ] Нет прямых импортов `cpal`/`vosk`/`windows` — только application-порты и DTO.
- [ ] `cargo clippy -p presentation_desktop -- -D warnings` чисто.

## Подсказки

- Для простоты presentation_desktop собирает собственный бинарь `mech-comm-ui` — `bootstrap` в T21 поменяем как композитный root.
- ViewState держим отдельно от `eframe::App`, чтобы controller мог писать в него из background-потоков.
