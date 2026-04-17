# T10 — Keyboard: combo, hold и scan codes

**Этап:** 2. Keyboard adapter
**Ветка:** `rust/t10-keyboard-combos-hold`
**Зависит от:** T09.

## Цель

Дополнить `WindowsSendInputKeyboard` поддержкой комбинаций (`combo`),
удержания клавиши (`hold`) и приоритетным использованием scan codes
для игровых профилей.

## Область изменений

- `combo(&[String])`: нажать все ключи по очереди (down), затем отпустить в обратном порядке (up),
  в одной `SendInput`-партии (один syscall) для минимизации дрейфа.
- `hold(&str, duration_ms)`:
  - down → `thread::sleep(duration_ms)` → up.
  - Длительная операция запускается в отдельном потоке, не блокируя вызывающего;
    метод возвращает `AppResult<()>` после планирования.
- Ввести `KeyInputMode::{Vk, ScanCode, ScanCodeWithExtended}` и использовать `E0` префикс для
  extended-клавиш (стрелки, Right Ctrl/Alt, numpad enter).
- Профиль из `KeyboardConfig.profile` (строка) → mapping таблицу (`default`, `csgo`, `wow`, ...).

## Definition of Done

- [ ] `combo` формирует один `SendInput`-вызов и корректное число INPUT-событий (2 * N).
- [ ] `hold` отрабатывает асинхронно, не вешая поток вызова; есть тест на мок-таймере.
- [ ] Добавлена таблица extended scan codes (стрелки, RCtrl, RAlt, Numpad Enter, Insert/Delete/Home/End/PgUp/PgDn).
- [ ] Есть property-test (`proptest`): последовательности down/up парные и сбалансированные.
- [ ] Документация в doc-комментариях описывает поведение при ошибке посередине combo (rollback up для уже нажатых).

## Подсказки

- Для hold использовать `std::thread::spawn` + канал для отчёта об ошибке.
- Для тестирования combo — вынести нижний слой `send_inputs(&[INPUT])` в trait, чтобы мок подставил fake-sink.
