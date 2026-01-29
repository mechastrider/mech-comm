"""Integration tests for SemanticCommandAnalyzer with real embeddings."""
import pytest
from typing import List

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
)
from src.infrastructure.command.semantic_command_analyzer import SemanticCommandAnalyzer


# Пропускаем если sentence-transformers не установлен
try:
    from src.infrastructure.embeddings.embedding_service import EmbeddingService
    HAS_SENTENCE_TRANSFORMERS = True
except ImportError:
    HAS_SENTENCE_TRANSFORMERS = False


@pytest.fixture(scope="module")
def real_embedding_service():
    """Фикстура с реальным EmbeddingService.
    
    Используется scope="module" для переиспользования модели между тестами
    (загрузка модели занимает ~5-10 секунд).
    """
    if not HAS_SENTENCE_TRANSFORMERS:
        pytest.skip("sentence-transformers not installed")
    
    return EmbeddingService(
        model_name="paraphrase-multilingual-MiniLM-L12-v2",
        cache_embeddings=True
    )


@pytest.fixture
def command_schemas():
    """Фикстура с тестовыми схемами команд."""
    return [
        CommandSchema(
            name="fire",
            keyword_variations=[
                ["огонь"],
                ["стреляй"],
                ["атака"],
            ],
            action=KeyPressAction(key="space")
        ),
        CommandSchema(
            name="reload",
            keyword_variations=[
                ["перезарядка"],
                ["перезаряди"],
            ],
            action=KeyPressAction(key="r")
        ),
        CommandSchema(
            name="boost",
            keyword_variations=[
                ["ускорение"],
                ["буст"],
                ["турбо"],
            ],
            action=KeyHoldAction(key="shift", duration_ms=2000)
        ),
        CommandSchema(
            name="jump",
            keyword_variations=[
                ["прыжок"],
                ["прыгай"],
            ],
            action=KeyPressAction(key="space")
        ),
        CommandSchema(
            name="to all lance",
            keyword_variations=[
                ["команда", "всему", "копью"],
                ["команда", "копью"],
                ["команда", "отряду"],
                ["команда"],
                ["отряд"],
                ["копье"],
                ["отряд", "слушай", "мою", "команду"],
            ],
            action=KeyPressAction(key="space")
        ),
    ]


@pytest.mark.skipif(not HAS_SENTENCE_TRANSFORMERS, reason="sentence-transformers not installed")
@pytest.mark.slow  # Маркер для медленных тестов (можно пропустить: pytest -m "not slow")
class TestSemanticCommandAnalyzerIntegration:
    """Интеграционные тесты с реальными эмбеддингами."""
    
    @pytest.mark.parametrize("words,expected_commands", [
        # Точные совпадения
        (["огонь"], ["fire"]),
        (["стреляй"], ["fire"]),
        (["атака"], ["fire"]),
        (["перезарядка"], ["reload"]),
        (["ускорение"], ["boost"]),
        (["краше"], []),
        (["прыжок"], ["jump"]),
        
        # Несколько команд
        (["огонь", "перезарядка"], ["fire", "reload"]),
        (["ускорение", "прыжок"], ["boost", "jump"]),
        
        # Слова не из команд
        (["привет"], []),
        (["собака", "кошка"], []),
        
        # Смешанные
        (["привет", "огонь"], ["fire"]),

        # Управление командой
        (["команда", "копью"], ["to all lance"]),
        (["команда", "отряду"], ["to all lance"]),
        (["команда", "всему", "отряду"], ["to all lance"]),
        (["отряд"], ["to all lance"]),
    ])
    def test_analyze_with_real_embeddings(
        self,
        words: List[str],
        expected_commands: List[str],
        real_embedding_service,
        command_schemas
    ):
        """Тест анализа с реальными эмбеддингами."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=command_schemas,
            threshold=0.8
        )
        
        result = analyzer.analyze(words)
        recognized_names = [cmd.schema.name for cmd in result]
        
        assert recognized_names == expected_commands
    
    def test_semantic_similarity_synonyms(
        self,
        real_embedding_service,
        command_schemas
    ):
        """Тест семантического сходства синонимов."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=command_schemas,
            threshold=0.5  # Пониженный порог для синонимов
        )
        
        # "выстрел" семантически близок к "огонь"/"стреляй"
        result = analyzer.analyze(["выстрел"])
        
        # Может распознать как "fire" если порог достаточно низкий
        if result:
            assert result[0].schema.name == "fire"
            print(f"'выстрел' -> confidence: {result[0].confidence:.3f}")
    
    def test_confidence_values(
        self,
        real_embedding_service,
        command_schemas
    ):
        """Тест значений confidence."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        # Точное совпадение должно давать высокую уверенность
        result = analyzer.analyze(["огонь"])
        
        assert len(result) == 1
        assert result[0].confidence > 0.9  # Высокая уверенность для точного совпадения
        print(f"'огонь' -> confidence: {result[0].confidence:.3f}")
