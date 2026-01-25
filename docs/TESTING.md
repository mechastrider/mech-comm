# Тестирование

## Структура тестов

```
tests/
├── __init__.py
├── unit/                           # Unit-тесты (быстрые, с моками)
│   ├── __init__.py
│   └── test_command_analyzer.py    # Тесты SemanticCommandAnalyzer и CommandSchemaRepository
└── integration/                    # Интеграционные тесты (медленные, с реальными зависимостями)
    ├── __init__.py
    └── test_command_analyzer_integration.py  # Тесты с реальными эмбеддингами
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
pytest tests/unit/test_command_analyzer.py::TestSemanticCommandAnalyzer
```

### Запуск конкретного теста

```bash
pytest tests/unit/test_command_analyzer.py::TestSemanticCommandAnalyzer::test_analyze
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

Unit-тесты используют моки для изоляции от внешних зависимостей:

```python
from tests.unit.test_command_analyzer import MockEmbeddingService

def test_example(mock_embedding_service, command_schemas):
    analyzer = SemanticCommandAnalyzer(
        embedding_service=mock_embedding_service,
        schemas=command_schemas,
        threshold=0.7
    )
    result = analyzer.analyze(["огонь"])
    assert len(result) == 1
```

### Интеграционные тесты

Интеграционные тесты используют реальные зависимости:

```python
@pytest.mark.slow
def test_with_real_embeddings(real_embedding_service, command_schemas):
    analyzer = SemanticCommandAnalyzer(
        embedding_service=real_embedding_service,
        schemas=command_schemas,
        threshold=0.7
    )
    result = analyzer.analyze(["огонь"])
    assert result[0].schema.name == "fire"
```

### Параметризованные тесты

Используйте `@pytest.mark.parametrize` для табличных тестов:

```python
@pytest.mark.parametrize("words,expected", [
    (["огонь"], ["fire"]),
    (["перезарядка"], ["reload"]),
    (["привет"], []),
])
def test_analyze(words, expected, mock_embedding_service, command_schemas):
    analyzer = SemanticCommandAnalyzer(...)
    result = analyzer.analyze(words)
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
