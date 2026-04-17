# T25 — Release build под Windows

**Этап:** 7. Интеграция, регрессия, релиз
**Ветка:** `rust/t25-release-build`
**Зависит от:** T21, T23.

## Цель

Подготовить воспроизводимую релизную сборку под Windows и распространяемый артефакт.

## Область изменений

- `mech-comm-rs/Cargo.toml` (workspace):
  - Профили: `[profile.release]` с `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`.
- Скрипт `scripts/build_release.ps1`:
  - `cargo build --release -p bootstrap --target x86_64-pc-windows-msvc`;
  - собрать `dist/mech-comm/`:
    - `mech-comm.exe`;
    - `config.example.yaml`;
    - `presets/` (копия из `prototype/presets` или новых);
    - `README.txt` (короткая инструкция);
    - LICENSE.
  - архивация в `dist/mech-comm-<version>-win-x64.zip`.
- GitHub Actions (или GitLab CI) workflow `release.yml`:
  - trigger по тегу `v*`;
  - сборка и upload артефакта.

## Definition of Done

- [ ] `scripts/build_release.ps1` отрабатывает локально на Windows.
- [ ] Бинарь запускается на чистой Windows 10/11 без установки dev-тулинга.
- [ ] Размер exe ≤ 30 МБ (ориентир, с учётом strip/lto).
- [ ] CI-пайплайн собирает артефакт по тегу.
- [ ] Документация обновлена: ссылка на артефакт и инструкция запуска в `README.md`.

## Подсказки

- Для Vosk-модели бинарник зависит от DLL — документировать требования или добавлять DLL в дистрибутив.
- Внутренний версионный идентификатор вынести в `env!("CARGO_PKG_VERSION")` и логировать при старте.
