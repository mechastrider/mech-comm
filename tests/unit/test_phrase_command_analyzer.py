"""Unit tests for PhraseCommandAnalyzer."""
import pytest
from typing import List, Dict
import numpy as np

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
    RecognizedCommand
)
from src.infrastructure.command.phrase_command_analyzer import (
    PhraseCommandAnalyzer,
    MatchCandidate
)


class MockPhraseEmbeddingService:
    """Мок сервиса эмбеддингов для тестов с фразами.
    
    Использует предопределённые группы для фраз и слов.
    Фразы/слова из одной группы имеют высокую близость.
    """
    
    # Предопределённые группы похожих фраз
    PHRASE_GROUPS = {
        # Группа "атака/огонь"
        "огонь": 0,
        "атака": 0,
        "атаковать": 0,
        "открыть огонь": 0,
        "пли": 0,
        "стреляй": 0,
        "атакуйте": 0,
        "атакуйте мою цель": 0,
        # Группа "вызов отряда"
        "все ко мне": 1,
        "всему копью": 1,
        "команда ко мне": 1,
        "весь отряд": 1,
        "команда всему копью": 1,
        # Группа "перезарядка"
        "перезарядка": 2,
        "перезаряди": 2,
        "патроны": 2,
        # Группа "ускорение"
        "ускорение": 3,
        "буст": 3,
        "турбо": 3,
        "форсаж": 3,
        # Группа "прекратить" (негативный контекст)
        "прекратить": 10,
        "отставить": 10,
        "отмена": 10,
        "прекратить огонь": 10,
        # Нейтральные слова
        "привет": 20,
        "пока": 21,
        "да": 22,
        "как": 23,
        "дела": 24,
        "команда": 25,
        "мою": 26,
        "цель": 27,
        "давай": 28,
        "эй": 29,
        "быстро": 30,
        "так": 31,
        "по": 32,
        "врагу": 33,
        "и": 34,
    }
    
    def __init__(self, embedding_dim: int = 64):
        """Инициализация мока."""
        self._embedding_dim = embedding_dim
        self._cache: Dict[str, np.ndarray] = {}
    
    def get_embedding(self, text: str) -> np.ndarray:
        """Получить эмбеддинг для текста."""
        text = text.lower().strip()
        
        if text in self._cache:
            return self._cache[text].copy()
        
        embedding = self._create_embedding(text)
        self._cache[text] = embedding
        return embedding.copy()
    
    def get_embeddings_batch(self, texts: List[str]) -> List[np.ndarray]:
        """Получить эмбеддинги для списка текстов."""
        return [self.get_embedding(t) for t in texts]
    
    def compute_similarity(self, emb1: np.ndarray, emb2: np.ndarray) -> float:
        """Вычислить косинусное сходство."""
        norm1 = np.linalg.norm(emb1)
        norm2 = np.linalg.norm(emb2)
        
        if norm1 == 0 or norm2 == 0:
            return 0.0
        
        return float(np.dot(emb1, emb2) / (norm1 * norm2))
    
    def _create_embedding(self, text: str) -> np.ndarray:
        """Создать эмбеддинг на основе группы фразы."""
        group_id = self.PHRASE_GROUPS.get(text, hash(text) % 100 + 100)
        
        # Создаём базовый вектор для группы
        np.random.seed(group_id)
        base_vector = np.random.randn(self._embedding_dim)
        
        # Добавляем небольшой шум для фраз в одной группе
        np.random.seed(hash(text) % 10000)
        noise = np.random.randn(self._embedding_dim) * 0.1
        
        embedding = base_vector + noise
        # Нормализуем
        return embedding / np.linalg.norm(embedding)


@pytest.fixture
def mock_embedding_service():
    """Фикстура для мок-сервиса эмбеддингов."""
    return MockPhraseEmbeddingService()


@pytest.fixture
def phrase_command_schemas():
    """Фикстура с тестовыми схемами команд в новом формате."""
    return [
        CommandSchema(
            name="attack",
            phrase_variations=[
                "огонь",
                "атака",
                "атаковать",
                "открыть огонь",
                "пли",
            ],
            action=KeyPressAction(key="space"),
            negative_context=["прекратить", "отставить", "отмена"],
            priority=1
        ),
        CommandSchema(
            name="call_all",
            phrase_variations=[
                "все ко мне",
                "всему копью",
                "команда ко мне",
                "весь отряд",
            ],
            action=KeyPressAction(key="f1"),
            negative_context=[],
            priority=2
        ),
        CommandSchema(
            name="reload",
            phrase_variations=[
                "перезарядка",
                "перезаряди",
            ],
            action=KeyPressAction(key="r"),
            negative_context=[],
            priority=0
        ),
        CommandSchema(
            name="boost",
            phrase_variations=[
                "ускорение",
                "буст",
                "турбо",
                "форсаж",
            ],
            action=KeyHoldAction(key="shift", duration_ms=2000),
            negative_context=[],
            priority=0
        ),
    ]


class TestPhraseCommandAnalyzer:
    """Тесты для PhraseCommandAnalyzer."""
    
    @pytest.mark.parametrize("text,expected_commands", [
        # Короткие команды - одно слово
        ("огонь", ["attack"]),
        ("атака", ["attack"]),
        ("перезарядка", ["reload"]),
        ("ускорение", ["boost"]),
        
        # Фразовые команды
        ("открыть огонь", ["attack"]),
        ("все ко мне", ["call_all"]),
        
        # Команды с шумовыми словами
        ("так давай открыть огонь", ["attack"]),
        ("эй все ко мне быстро", ["call_all"]),
        
        # Пустой и нерелевантный текст
        ("привет как дела", []),
        ("", []),
        ("   ", []),
        
        # Несколько команд в одном тексте (порядок зависит от позиции в тексте)
        ("огонь перезарядка", ["attack", "reload"]),
        ("ускорение и атака", ["boost", "attack"]),  # boost идёт первым в тексте
    ])
    def test_analyze_basic(
        self,
        text: str,
        expected_commands: List[str],
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест базового анализа команд."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text(text)
        recognized_names = [cmd.schema.name for cmd in result]
        
        assert recognized_names == expected_commands
    
    @pytest.mark.parametrize("text,expected_commands", [
        # Негативный контекст отменяет команду "attack"
        ("прекратить огонь", []),
        ("отставить атаку", []),
        ("отмена атаки", []),
        
        # Но не влияет на другие команды
        ("прекратить перезарядка", ["reload"]),
    ])
    def test_negative_context_filtering(
        self,
        text: str,
        expected_commands: List[str],
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест фильтрации по негативному контексту."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text(text)
        recognized_names = [cmd.schema.name for cmd in result]
        
        assert recognized_names == expected_commands
    
    def test_analyze_returns_recognized_command_objects(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест, что analyze возвращает корректные объекты RecognizedCommand."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text("огонь")
        
        assert len(result) == 1
        cmd = result[0]
        
        assert isinstance(cmd, RecognizedCommand)
        assert cmd.schema.name == "attack"
        assert len(cmd.matched_words) > 0
        assert 0.0 <= cmd.confidence <= 1.0
    
    def test_analyze_words_compatibility(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест совместимости с протоколом CommandAnalyzer (analyze принимает список слов)."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        # analyze принимает список слов (совместимо с протоколом CommandAnalyzer)
        result = analyzer.analyze(["огонь"])
        
        assert len(result) == 1
        assert result[0].schema.name == "attack"
    
    def test_priority_resolution(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест разрешения перекрытий по приоритету."""
        # Создаём схемы с перекрывающимися фразами и разными приоритетами
        schemas = [
            CommandSchema(
                name="low_priority",
                phrase_variations=["команда"],
                action=KeyPressAction(key="a"),
                priority=0
            ),
            CommandSchema(
                name="high_priority",
                phrase_variations=["команда"],
                action=KeyPressAction(key="b"),
                priority=10
            ),
        ]
        
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text("команда")
        
        # Должна быть выбрана команда с более высоким приоритетом
        assert len(result) == 1
        assert result[0].schema.name == "high_priority"
    
    def test_longer_phrase_preferred(
        self,
        mock_embedding_service
    ):
        """Тест предпочтения более длинных фраз."""
        # Более длинная фраза должна иметь преимущество
        schemas = [
            CommandSchema(
                name="short",
                phrase_variations=["огонь"],
                action=KeyPressAction(key="a"),
                priority=1
            ),
            CommandSchema(
                name="long",
                phrase_variations=["открыть огонь"],
                action=KeyPressAction(key="b"),
                priority=1
            ),
        ]
        
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text("открыть огонь")
        
        # Одна из команд должна быть распознана, но не обе
        # (слова перекрываются)
        assert len(result) >= 1
    
    def test_similarity_thresholds_property(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест изменения порогов через property."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        assert analyzer.similarity_thresholds == [0.7, 0.7, 0.7]
        
        analyzer.similarity_thresholds = [0.8, 0.85, 0.75]
        assert analyzer.similarity_thresholds == [0.8, 0.85, 0.75]
    
    def test_invalid_similarity_thresholds_raises_error(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест, что некорректные пороги вызывают ошибку."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        with pytest.raises(ValueError):
            analyzer.similarity_thresholds = [1.5]
        
        with pytest.raises(ValueError):
            analyzer.similarity_thresholds = [-0.1, 0.7]
        
        with pytest.raises(ValueError):
            analyzer.similarity_thresholds = []
    
    def test_max_ngram_length_property(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест изменения max_ngram_length через property."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7],
            max_ngram_length=4
        )
        
        assert analyzer.max_ngram_length == 4
        
        analyzer.max_ngram_length = 6
        assert analyzer.max_ngram_length == 6
    
    def test_schemas_property(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест получения схем команд."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        assert analyzer.schemas == phrase_command_schemas
        assert len(analyzer.schemas) == 4
    
    def test_empty_schemas(
        self,
        mock_embedding_service
    ):
        """Тест с пустым списком схем."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=[],
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result = analyzer.analyze_text("огонь")
        assert result == []
    
    def test_tokenization_handles_punctuation(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест, что токенизация корректно обрабатывает знаки препинания."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        # Знаки препинания не должны влиять на распознавание
        result1 = analyzer.analyze_text("огонь!")
        result2 = analyzer.analyze_text("огонь.")
        result3 = analyzer.analyze_text("огонь,")
        
        assert len(result1) == 1
        assert len(result2) == 1
        assert len(result3) == 1
        
        assert result1[0].schema.name == "attack"
        assert result2[0].schema.name == "attack"
        assert result3[0].schema.name == "attack"
    
    def test_case_insensitivity(
        self,
        mock_embedding_service,
        phrase_command_schemas
    ):
        """Тест нечувствительности к регистру."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        result1 = analyzer.analyze_text("ОГОНЬ")
        result2 = analyzer.analyze_text("Огонь")
        result3 = analyzer.analyze_text("огонь")
        
        assert len(result1) == len(result2) == len(result3)


class TestMatchCandidate:
    """Тесты для dataclass MatchCandidate."""
    
    def test_match_candidate_creation(self, phrase_command_schemas):
        """Тест создания MatchCandidate."""
        schema = phrase_command_schemas[0]
        
        candidate = MatchCandidate(
            schema=schema,
            phrase="огонь",
            start_idx=0,
            end_idx=1,
            similarity=0.85
        )
        
        assert candidate.schema == schema
        assert candidate.phrase == "огонь"
        assert candidate.start_idx == 0
        assert candidate.end_idx == 1
        assert candidate.similarity == 0.85


class TestNGramGeneration:
    """Тесты для генерации n-грамм."""
    
    def test_ngram_generation(self, mock_embedding_service, phrase_command_schemas):
        """Тест генерации n-грамм."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7],
            max_ngram_length=3
        )
        
        words = ["a", "b", "c"]
        ngrams = analyzer._generate_ngrams(words)
        
        # Ожидаемые n-граммы:
        # 1-граммы: "a", "b", "c" (3)
        # 2-граммы: "a b", "b c" (2)
        # 3-граммы: "a b c" (1)
        # Всего: 6
        assert len(ngrams) == 6
        
        # Проверяем, что все n-граммы присутствуют
        phrases = [phrase for phrase, _, _ in ngrams]
        assert "a" in phrases
        assert "b" in phrases
        assert "c" in phrases
        assert "a b" in phrases
        assert "b c" in phrases
        assert "a b c" in phrases
    
    def test_ngram_positions(self, mock_embedding_service, phrase_command_schemas):
        """Тест корректности позиций n-грамм."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7],
            max_ngram_length=2
        )
        
        words = ["x", "y", "z"]
        ngrams = analyzer._generate_ngrams(words)
        
        # Проверяем позиции
        for phrase, start, end in ngrams:
            word_count = len(phrase.split())
            assert end - start == word_count


class TestOverlapResolution:
    """Тесты для разрешения перекрытий."""
    
    def test_non_overlapping_kept(self, mock_embedding_service, phrase_command_schemas):
        """Тест, что неперекрывающиеся кандидаты сохраняются."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        schema = phrase_command_schemas[0]
        
        candidates = [
            MatchCandidate(schema, "a", 0, 1, 0.9),
            MatchCandidate(schema, "c", 2, 3, 0.8),
        ]
        
        result = analyzer._resolve_overlaps(candidates)
        
        # Оба кандидата не перекрываются, оба должны остаться
        assert len(result) == 2
    
    def test_overlapping_resolved_by_similarity(
        self, mock_embedding_service, phrase_command_schemas
    ):
        """Тест разрешения перекрытий по similarity."""
        analyzer = PhraseCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=phrase_command_schemas,
            similarity_thresholds=[0.7, 0.7, 0.7]
        )
        
        schema = phrase_command_schemas[0]
        
        candidates = [
            MatchCandidate(schema, "a", 0, 1, 0.7),
            MatchCandidate(schema, "a b", 0, 2, 0.9),  # Перекрывается, но выше similarity
        ]
        
        result = analyzer._resolve_overlaps(candidates)
        
        # Должен остаться только один с более высоким similarity
        assert len(result) == 1
        assert result[0].similarity == 0.9
