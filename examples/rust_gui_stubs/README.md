# Rust GUI stubs (egui / Slint / Tauri)

## Решение по целевому фреймворку

Для **Rust desktop GUI** в проекте зафиксирован выбор **egui** (через **`eframe`**): быстрый старт, один язык (Rust), без webview и без отдельного фронтенд-стека.

Заглушки **Slint** и **Tauri** в этом каталоге оставлены как **сравнительные примеры** той же компоновки UI; развивать продуктовый интерфейс планируется на **egui**.

---

Три минималистичных демо с одинаковой структурой интерфейса, повторяющей базовые блоки текущего приложения:

- переключатели: `Микрофон`, `Голосовой ввод`;
- индикаторы: `Статус`, `VAD`, метрики задержек;
- блок уровня аудио;
- журнал распознанных команд;
- кнопка `Demo key press`.

## Поведение кнопки Demo key press

Во всех трёх демо:

1. при нажатии запускается задача с задержкой `3 секунды`;
2. затем эмулируется удержание клавиши движения `W` в течение `1 секунды`;
3. после отпускания `W` выполняется одиночное нажатие `Space`.

На Windows ввод выполняется через WinAPI `SendInput`.
На не-Windows платформах используется заглушка (сообщение в логе/журнале).

---

## 1) egui stub (целевой стек)

Путь: `examples/rust_gui_stubs/egui_stub`

Зависимости в `Cargo.toml` зафиксированы под Rust/Cargo `1.83`.

Запуск:

```bash
cd examples/rust_gui_stubs/egui_stub
cargo run
```

---

## 2) Slint stub (справочный пример)

Путь: `examples/rust_gui_stubs/slint_stub`

Зависимости в `Cargo.toml` зафиксированы под Rust/Cargo `1.83`.

Запуск:

```bash
cd examples/rust_gui_stubs/slint_stub
cargo run
```

---

## 3) Tauri stub (справочный пример)

Путь: `examples/rust_gui_stubs/tauri_stub`

Требования:

- Node.js (для frontend);
- системные зависимости для Tauri (WebKit/WebView runtime в зависимости от ОС).
- Rust toolchain актуальный для Tauri v2 (рекомендуется новее 1.83).

Запуск:

```bash
cd examples/rust_gui_stubs/tauri_stub
npm install
npm run tauri dev
```

Если CLI `@tauri-apps/cli` не установлен глобально, он подтянется из dev dependency.
