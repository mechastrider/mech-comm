# Тестирование

## Структура тестов

```
tests/
├── __init__.py
├── unit/                           # Unit-тесты (быстрые, с моками)
│   ├── __init__.py
│   └── test_command_analyzer.py    # Тесты CommandSchemaRepository
└── integration/                    # Интеграционные тесты (медленные, с реальными зависимостями)
    ├── __init__.py
    ├── test_phrase_command_analyzer_integration.py  # PhraseCommandAnalyzer с реальными эмбеддингами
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
pytest tests/unit/test_command_analyzer.py
```

### Запуск конкретного класса тестов

```bash
pytest tests/unit/test_command_analyzer.py::TestCommandSchemaRepository
```

### Запуск конкретного теста

```bash
pytest tests/unit/test_command_analyzer.py::TestCommandSchemaRepository::test_load_from_json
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

Unit-тесты используют моки для изоляции от внешних зависимостей. Пример для PhraseCommandAnalyzer — см. `tests/unit/test_phrase_command_analyzer.py` (мок эмбеддингов и фикстуры схем). Пример для CommandSchemaRepository:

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

Интеграционные тесты используют реальные зависимости (модель эмбеддингов). Пример — `tests/integration/test_phrase_command_analyzer_integration.py`:

```python
@pytest.mark.slow
def test_with_real_embeddings(real_embedding_service, phrase_command_schemas):
    analyzer = PhraseCommandAnalyzer(
        embedding_service=real_embedding_service,
        schemas=phrase_command_schemas,
        similarity_thresholds=[0.92, 0.85, 0.75]
    )
    result = analyzer.analyze_text("огонь")
    assert result[0].schema.name == "fire"
```

### Параметризованные тесты

Используйте `@pytest.mark.parametrize` для табличных тестов:

```python
@pytest.mark.parametrize("text,expected", [
    ("огонь", ["fire"]),
    ("перезарядка", ["reload"]),
    ("привет", []),
])
def test_analyze(text, expected, mock_embedding_service, phrase_command_schemas):
    analyzer = PhraseCommandAnalyzer(
        embedding_service=mock_embedding_service,
        schemas=phrase_command_schemas,
        similarity_thresholds=[0.7, 0.7, 0.7]
    )
    result = analyzer.analyze_text(text)
    assert [cmd.schema.name for cmd in result] == expected
```

## CI/CD

Для CI рекомендуется запускать только быстрые тесты:

```bash
pytest -m "not slow" --tb=short
```

Полный набор тестов (включая интеграционные) запускать перед релизом:

```bash
pytest --tb=short
```
