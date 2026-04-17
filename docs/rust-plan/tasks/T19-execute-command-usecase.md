# T19 — ExecuteCommandUseCase: action → keyboard

**Этап:** 5. Анализатор команд и выполнение
**Ветка:** `rust/t19-execute-command-usecase`
**Зависит от:** T06, T08–T10, T16.

## Цель

Довести `ExecuteCommandUseCase` до рабочего состояния: принимает финальный текст,
прогоняет через анализатор, выполняет действия через `KeyboardController` и
публикует события.

## Область изменений

`crates/application/src/use_cases/execute_command.rs`:

- `execute(&self, text: &str) -> AppResult<Vec<CommandExecution>>`.
- Алгоритм:
  1. `words = tokenize(text)`;
  2. `candidates = analyzer.analyze(&words)`;
  3. для каждого `candidate` с `confidence >= min_confidence`:
     - получить `CommandSchema` из активного пресета;
     - по `CommandAction` вызвать соответствующий метод `KeyboardController`;
     - опубликовать `PipelineEvent::CommandExecuted`;
  4. вернуть `Vec<CommandExecution>` с результатом (ok / failed).
- Гарантии:
  - Ошибка одного `KeyboardController.*()` не прерывает обработку остальных.
  - Все ошибки логируются и публикуются как `PipelineEvent::Error`.

## Definition of Done

- [ ] Тесты на все варианты `CommandAction` (`KeyPress`, `KeyHold`, `Combo`, `SystemAction`).
- [ ] Тест: падение `tap` на одной команде не мешает обработать следующую.
- [ ] Тест: при пустом `candidates` возвращается пустой `Vec`.
- [ ] Интеграционный тест с `NoopKeyboardController` + реальным `PhoneticCommandAnalyzer`.
- [ ] `cargo clippy -p application -- -D warnings` чисто.

## Подсказки

- `SystemAction` (например, `toggle_listening`) пока можно делегировать через `SystemActionDispatcher`-trait — или выдавать событие без реального эффекта.
- Активный пресет передаётся в конструктор как `Arc<RwLock<Preset>>`, чтобы UI мог менять на лету.
