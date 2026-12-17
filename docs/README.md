# Документация Mech-Comm

## Языковая политика

- Документация проекта в `docs/**` ведётся на русском языке.
- Агентские инструкции и скиллы (`AGENTS.md`, `.agents/skills/**/SKILL.md` и связанные инструкции) ведутся на английском языке.

## Архитектура и стек

- [RUST_RECOMMENDATIONS.md](RUST_RECOMMENDATIONS.md) — выбор GUI, ввода клавиш, зависимостей
- [RUST_ARCHITECTURE_DRAFT.md](RUST_ARCHITECTURE_DRAFT.md) — слои (domain / application / infrastructure / presentation), порты и потоки данных

## Поведение и домен

- [COMM_RELAY.md](COMM_RELAY.md) — настройка голосовых обращений к персонажам и проверка до эфира
- [STT_FLOW.md](STT_FLOW.md) — поток распознавания речи
- [SHERPA_ONNX.md](SHERPA_ONNX.md) — настройка и тонкости Sherpa-ONNX backend
- [PHONETIC_ANALYZER_V3_CONCEPT.md](PHONETIC_ANALYZER_V3_CONCEPT.md) — актуальная концепция фонетического анализатора команд
- [COMPOUND_COMMANDS.md](COMPOUND_COMMANDS.md) — составные команды (sequence / oneOf)
- [TESTING.md](TESTING.md) — тестирование и регрессии
- [COMMAND_PIPELINE_TESTING_PRINCIPLE.md](COMMAND_PIPELINE_TESTING_PRINCIPLE.md) — принцип интеграционного тестирования слоя между STT и исполнителем

## Исследования и заметки

- [Оглушение конечных согласных в V3](research/analyzer_v3_final_devoicing.md) — предложение для отдельного эксперимента с игровыми командами
- [Ревью распознавания команд и обработки ошибок STT](research/command_recognition_review_2026-10-08.md) — ограничения V3, обобщение confusion patterns, оптимизации и план проверки качества
- [Повторный замер после объединения оптимизаций](research/command_analysis_benchmark_2026-10-08.md) — сравнение main/beta/merged, скорость, память и пик двух индексов; исходные данные и повторяемый benchmark
- [research/](research/) — исторические разборы и эксперименты (матчинг, ложные срабатывания Vosk и т.д.)

## Техдолг

- [techdept/](techdept/) — кейсы «на подумать» перед рефакторингом

## Прочее

- [GAME_PROFILES.md](GAME_PROFILES.md) — короткие обращения, составы кампаний Clans и авиация Coyote
- [PUBLIC_PREVIEW_RELEASE_CHECKLIST.md](PUBLIC_PREVIEW_RELEASE_CHECKLIST.md) — автоматические и ручные ворота public preview
- [dev/OBS.md](dev/OBS.md) — OBS Custom Browser Dock (operator panel)
- [dev/PERFORMANCE_DIAGNOSTICS.md](dev/PERFORMANCE_DIAGNOSTICS.md) — сбор и анализ задержек pipeline
- [rust-workspace-readme.md](rust-workspace-readme.md) — краткая справка по Rust workspace (дублирует часть корневого README)
- [ui-mockups/](ui-mockups/) — HTML-макеты интерфейса
- [dev/UI_DESIGN_SYSTEM.md](dev/UI_DESIGN_SYSTEM.md) — дизайн-система desktop UI

## Лицензия

Проект распространяется под **GNU GPL-3.0-or-later** — полный текст в [../LICENSE](../LICENSE),
краткий нотис в [корневом README](../README.md#лицензия).
