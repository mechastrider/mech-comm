# T21 — Presentation: controller и view-model

**Этап:** 6. Desktop UI
**Ветка:** `rust/t21-presentation-controller`
**Зависит от:** T06, T07, T19, T20.

## Цель

Связать UI с use case через `UiController`, превратить `bootstrap` в composition root,
подгружающий инфраструктурные адаптеры и отдающий UI ссылки на use case.

## Область изменений

- `crates/presentation_desktop/src/controller.rs`:
  - `UiController { start_uc, stop_uc, execute_uc, event_rx, view_state }`.
  - Фоновый поток слушает `event_rx: Receiver<PipelineEvent>` и обновляет `ViewState`.
  - Методы: `on_start_clicked`, `on_stop_clicked`, `on_device_changed(id)`, `on_preset_changed(id)`.
- `crates/presentation_desktop/src/app_state.rs`:
  - `AppViewState { status: PipelineStatus, log: VecDeque<LogLine>, devices, presets, metrics }`.
- `crates/bootstrap/src/main.rs`:
  - DI-wiring: Config → Audio → VAD → STT → Analyzer → Keyboard → UseCases → UiController → `eframe::run_native`.

## Definition of Done

- [ ] Кнопка Start действительно запускает пайплайн (с реальным audio/vad/stt или с fake в тестовом режиме `--fake`).
- [ ] События в UI приходят в том же порядке, что и в pipeline (FIFO).
- [ ] UI не фризится при шквале событий (≥ 100 событий/сек) — ограничение буфера + батч-апдейт.
- [ ] Graceful shutdown по закрытию окна (останавливает пайплайн).
- [ ] `cargo clippy -p presentation_desktop -p bootstrap -- -D warnings` чисто.

## Подсказки

- Между `Sender<PipelineEvent>` (app) и `ViewState` (UI) — отдельный поток-пересылка, который батчит обновления и вызывает `ctx.request_repaint()`.
- Флаг `--fake` в `bootstrap` подменяет аудио/VAD/STT на моки (для демо и тестов без модели).
