# Тестирование

## Структура тестов

```
tests/
├── __init__.py
├── unit/                           # Unit-тесты (быстрые, с моками)
│   ├── __init__.py
│   └── test_command_schema_repository.py
└── integration/                    # Интеграционные тесты
    ├── __init__.py
    └── test_levenshtein_command_analyzer_mw5_integration.py
```

## Установка зависимостей

```bash
pip install -r requirements.txt
```

Для запуска тестов требуется `pytest`:
```bash
pip install pytest
```

## Запуск тестов

### Все тесты

```bash
pytest
```

### Только unit-тесты (быстрые)

```bash
pytest tests/unit/
```

### Только интеграционные тесты

```bash
pytest tests/integration/
```

### Исключить медленные тесты

Тесты, требующие загрузки ML-моделей, помечены маркером `@pytest.mark.slow`:

```bash
pytest -m "not slow"
```

### Запустить только медленные тесты

```bash
pytest -m slow
```

### Запуск конкретного файла

```bash
pytest tests/unit/test_command_schema_repository.py
```

### Запуск конкретного класса тестов

```bash
pytest tests/unit/test_command_schema_repository.py::TestCommandSchemaRepository
```

### Запуск конкретного теста

```bash
pytest tests/unit/test_command_schema_repository.py::TestCommandSchemaRepository::test_load_from_json
```

## Опции pytest

### Подробный вывод

```bash
pytest -v
```

### Показать print() выводы

```bash
pytest -s
```

### Остановиться на первой ошибке

```bash
pytest -x
```

### Запустить последние упавшие тесты

```bash
pytest --lf
```

### Показать покрытие кода

```bash
pip install pytest-cov
pytest --cov=src --cov-report=html
```

## Маркеры

| Маркер | Описание |
|--------|----------|
| `@pytest.mark.slow` | Медленные тесты (загрузка ML-моделей) |

## Написание тестов

### Unit-тесты

Unit-тесты используют моки для изоляции от внешних зависимостей. Пример для CommandSchemaRepository:

```python
def test_load_from_json(tmp_path):
    from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
    config_file = tmp_path / "test_commands.json"
    config_file.write_text('{"commands": [...]}', encoding='utf-8')
    repository = CommandSchemaRepository(config_path=str(config_file))
    schemas = repository.get_schemas()
    assert len(schemas) == 1
```

### Интеграционные тесты

Интеграционные тесты проверяют LevenshteinCommandAnalyzer с пресетом MW5 — см. `tests/integration/test_levenshtein_command_analyzer_mw5_integration.py`.

## CI/CD

Для CI рекомендуется запускать только быстрые тесты:

```bash
pytest -m "not slow" --tb=short
```

Полный набор тестов (включая интеграционные) запускать перед релизом:

```bash
pytest --tb=short
```
