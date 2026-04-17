# T09 — Keyboard: Windows `SendInput` (tap/press/release)

**Этап:** 2. Keyboard adapter
**Ветка:** `rust/t09-keyboard-windows-sendinput`
**Зависит от:** T08.

## Цель

Реализовать основной Windows-адаптер `WindowsSendInputKeyboard`, поддерживающий
`tap`, `press`, `release` через WinAPI `SendInput`.

## Область изменений

`crates/infrastructure/src/keyboard/windows_send_input.rs`:

- Зависимости: `windows = { version = "0.58", features = ["Win32_UI_Input_KeyboardAndMouse", "Win32_Foundation"] }`.
- `pub struct WindowsSendInputKeyboard { mode: KeyInputMode, default_delay_ms: u64 }`
- Построение `INPUT` структуры:
  - VK-режим: `ki.wVk = vk; ki.dwFlags = 0 / KEYEVENTF_KEYUP`.
  - Scan-code режим: `ki.wScan = scan; ki.dwFlags = KEYEVENTF_SCANCODE [| KEYEVENTF_KEYUP]`.
- Маппинг строковых ключей → `VIRTUAL_KEY` через таблицу (`"a".."z"`, `"f1".."f24"`, `"space"`, `"enter"`, `"ctrl"`, `"shift"`, `"alt"`, ...).
- Весь модуль под `#[cfg(target_os = "windows")]`.
- На не-Windows платформах reэкспортируется `NoopKeyboardController` как placeholder (через `cfg`).

## Definition of Done

- [ ] `cargo build -p infrastructure --target x86_64-pc-windows-msvc` проходит.
- [ ] Unit-тесты на маппинг строка → VK/scan code (без реального ввода).
- [ ] Интеграционный тест (ignored-by-default) `#[ignore] tap_space_sends_one_input_event` — только под Windows, ручной прогон.
- [ ] Ошибки `SendInput` оборачиваются в `AppError::Keyboard { source }`.
- [ ] `cargo clippy -p infrastructure -- -D warnings` чисто (на Windows).

## Подсказки

- `SendInput` возвращает число вставленных событий: если не равно ожидаемому — ошибка.
- Unsafe ограничить небольшой функцией `fn send_inputs(inputs: &[INPUT]) -> AppResult<()>`.
- Задержка между down/up при `tap`: `default_delay_ms` (миллисекунды, `thread::sleep`).
