# Чек-лист первого public preview

Целевая сборка: `v0.1.0-alpha.2`, Windows 11 x64, Sherpa, portable ZIP.
Сборка unsigned и публикуется как GitHub prerelease из публичного immutable tag.

## Ручной запуск сборки

1. Открыть **Actions → Release → Run workflow**.
2. Выбрать ветку или commit, из которого нужно собрать приложение.
3. Указать версию в формате `v0.1.0-alpha.2` и запустить workflow.
4. После успешной сборки скачать artifact
   `mech-comm-v0.1.0-alpha.2-win-x64` или ZIP из созданного draft prerelease.

Версия должна совпадать с версиями в Cargo, Tauri и UI manifests. Ручной запуск
создаёт draft prerelease и tag на выбранном commit; публиковать prerelease следует
только после ручного smoke test.

## Автоматические ворота

- Root workspace: `cargo fmt --all --check`, `cargo test --workspace` и
  `cargo test --test mw5_integration_v3`.
- Windows desktop job: frontend build, отдельные fmt/test/clippy для
  `presentation_tauri` и `bootstrap`, production build с default Sherpa feature.
- Release workflow проверяет совпадение версий, native DLL dependencies,
  `--version`, `--help` и десятисекундный запуск `--fake` после распаковки в путь
  с пробелами и кириллицей.
- В draft release приложены portable ZIP и `SHA256SUMS`; внутри ZIP есть
  `README.txt`, GPL license и `SOURCE.txt`.

## Ручной smoke test на чистой Windows 11 x64

1. Распаковать ZIP в путь с пробелами и кириллицей, убедиться, что рядом нет
   старых `config.yaml` и `models/`.
2. Запустить `mech-comm.exe`, пройти wizard: язык, загрузка Sherpa и Silero VAD,
   профиль, микрофон, voice check.
   На шагах микрофона и voice check произнести игровую команду и команду
   включения связи. Убедиться, что нажатия отсутствуют и voice check показывает совпадение.
3. Проверить реальный `SendInput` в безопасном тестовом окне и mute-команду.
4. Перезапустить приложение: конфигурация и профиль сохранены, wizard не открыт.
5. Отключить сеть и повторить запуск с уже установленными моделями.
6. Проверить отказ микрофона, отмену загрузки и ошибку повреждённой модели.
   Для установленной Sherpa отменить повторную загрузку во время распаковки,
   отключить сеть и проверить работу прежней модели после перезапуска.
7. Убедиться, что `var/log` содержит текущий лог, а opt-in diagnostics создают
   пригодный для отчёта bundle.
8. Проверить текст предупреждения SmartScreen и инструкции из `README.txt`.

Результат теста вместе с версией Windows, CPU, микрофоном и SHA-256 ZIP нужно
добавить в draft release. Только после этого release переводится из draft в
published prerelease.

## Отказ и исправление

Критическая ошибка блокирует публикацию. Уже опубликованный проблемный prerelease
помечается как broken; существующий tag не переиспользуется. Исправление выходит
новым tag (`alpha.2`, `alpha.3` и далее).
