"""Integration tests for PhraseCommandAnalyzer with real embeddings."""
import pytest
from typing import List

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
)
from src.infrastructure.command.phrase_command_analyzer import PhraseCommandAnalyzer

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
def phrase_command_schemas():
    """Фикстура с тестовыми схемами команд для PhraseCommandAnalyzer.

    Включает phrase_variations, negative_context и priority для проверки
    фразового сопоставления, цепочек команд и фильтрации по контексту.
    """
    return [
        CommandSchema(
            name="fire",
            phrase_variations=["огонь", "открыть огонь", "стреляй", "атака", "атаковать"],
            negative_context=["прекратить", "отставить", "отмена", "стоп"],
            priority=1,
            action=KeyPressAction(key="space")
        ),
        CommandSchema(
            name="call_all",
            phrase_variations=[
                "все ко мне",
                "всему копью",
                "весь отряд",
                "отряд ко мне",
                "все сюда",
            ],
            negative_context=[],
            priority=2,
            action=KeyPressAction(key="f1")
        ),
        CommandSchema(
            name="attack_target",
            phrase_variations=[
                "атаковать цель",
                "атакуйте цель",
                "атакуйте мою цель",
                "бейте цель",
            ],
            negative_context=["прекратить", "отставить"],
            priority=3,
            action=KeyPressAction(key="f2")
        ),
        CommandSchema(
            name="reload",
            phrase_variations=["перезарядка", "перезаряди", "перезарядить"],
            negative_context=[],
            priority=0,
            action=KeyPressAction(key="r")
        ),
        CommandSchema(
            name="boost",
            phrase_variations=["ускорение", "буст", "турбо", "форсаж", "газу"],
            negative_context=["стоп", "отмена"],
            priority=0,
            action=KeyHoldAction(key="shift", duration_ms=2000)
        ),
        CommandSchema(
            name="jump",
            phrase_variations=["прыжок", "прыгай", "вверх"],
            negative_context=[],
            priority=0,
            action=KeyPressAction(key="space")
        ),
    ]


@pytest.mark.skipif(not HAS_SENTENCE_TRANSFORMERS, reason="sentence-transformers not installed")
@pytest.mark.slow
class TestPhraseCommandAnalyzerIntegration:
    """Интеграционные тесты PhraseCommandAnalyzer с реальными эмбеддингами."""

    @pytest.mark.parametrize("text,expected_commands", [
        # Одиночные слова — точные совпадения
        ("огонь", ["fire"]),
        ("стреляй", ["fire"]),
        ("атака", ["fire"]),
        ("перезарядка", ["reload"]),
        ("ускорение", ["boost"]),
        ("прыжок", ["jump"]),
        # Многословные фразы
        ("открыть огонь", ["fire"]),
        ("все ко мне", ["call_all"]),
        ("весь отряд", ["call_all"]),
        ("атакуйте мою цель", ["attack_target"]),
        ("атаковать цель", ["attack_target"]),
        # Слова не из команд — без ложных срабатываний (динамический порог)
        ("привет", []),
        ("секвойя", []),
        ("как дела", []),
        # Негативный контекст отменяет команду
        ("прекратить огонь", []),
        ("отставить атаку", []),
        # Пустой / пробелы
        ("", []),
        ("   ", []),
        # Две команды подряд в одной фразе
        ("огонь перезарядка", ["fire", "reload"]),
        ("ускорение и прыжок", ["boost", "jump"]),
    ])
    def test_analyze_text_with_real_embeddings(
        self,
        text: str,
        expected_commands: List[str],
        real_embedding_service,
        phrase_command_schemas
    ):
        """Тест анализа текста с реальными эмбеддингами."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.92, 0.85, 0.75],
            max_ngram_length=4
        )

        result = analyzer.analyze_text(text)
        recognized_names = [cmd.schema.name for cmd in result]

        assert recognized_names == expected_commands

    def test_chain_of_commands(
        self,
        real_embedding_service,
        phrase_command_schemas
    ):
        """Тест извлечения цепочки команд из одной фразы."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.92, 0.85, 0.75],
            max_ngram_length=4
        )

        # Фраза содержит «весь отряд» и «атакуйте цель»
        text = "весь отряд атакуйте мою цель"
        result = analyzer.analyze_text(text)
        recognized_names = [cmd.schema.name for cmd in result]

        assert "call_all" in recognized_names
        assert "attack_target" in recognized_names
        assert len(result) == 2

    def test_analyze_words_compatibility(
        self,
        real_embedding_service,
        phrase_command_schemas
    ):
        """Тест совместимости с протоколом CommandAnalyzer (analyze принимает список слов)."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.92, 0.85, 0.75]
        )

        result = analyzer.analyze(["огонь"])
        assert len(result) == 1
        assert result[0].schema.name == "fire"

    def test_confidence_for_exact_phrase(
        self,
        real_embedding_service,
        phrase_command_schemas
    ):
        """Тест: точная фраза даёт высокий confidence."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.92, 0.85, 0.75]
        )

        result = analyzer.analyze_text("огонь")
        assert len(result) == 1
        assert result[0].confidence > 0.9

    def test_dynamic_threshold_single_word(
        self,
        real_embedding_service,
        phrase_command_schemas
    ):
        """Тест: для одиночного слова применяется более строгий порог (меньше ложных срабатываний)."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=real_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.92, 0.85, 0.75]
        )

        # Слово, не являющееся командой, не должно распознаваться
        result = analyzer.analyze_text("секвойя")
        assert result == []
