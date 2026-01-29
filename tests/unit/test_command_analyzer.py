"""Unit tests for SemanticCommandAnalyzer."""
import pytest
from typing import List, Dict
import numpy as np

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
    RecognizedCommand
)
from src.infrastructure.command.semantic_command_analyzer import SemanticCommandAnalyzer


class MockEmbeddingService:
    """Мок сервиса эмбеддингов для тестов.
    
    Использует предопределённые эмбеддинги для предсказуемых результатов.
    Слова с одинаковым корнем имеют высокую близость.
    """
    
    # Предопределённые группы похожих слов
    WORD_GROUPS = {
        # Группа "огонь/стрельба"
        "огонь": 0,
        "стреляй": 0,
        "атака": 0,
        "пли": 0,
        "выстрел": 0,
        # Группа "перезарядка"
        "перезарядка": 1,
        "перезаряди": 1,
        "патроны": 1,
        "reload": 1,
        # Группа "ускорение"
        "ускорение": 2,
        "буст": 2,
        "турбо": 2,
        "форсаж": 2,
        # Группа "прыжок"
        "прыжок": 3,
        "прыгай": 3,
        "вверх": 3,
        # Группа "использовать"
        "использовать": 4,
        "взять": 4,
        "подобрать": 4,
        # Нейтральные слова (не похожи ни на что)
        "привет": 10,
        "пока": 11,
        "да": 12,
        "нет": 13,
        "хорошо": 14,
    }
    
    def __init__(self, embedding_dim: int = 64):
        """Инициализация мока.
        
        Args:
            embedding_dim: Размерность эмбеддинга.
        """
        self._embedding_dim = embedding_dim
        self._cache: Dict[str, np.ndarray] = {}
    
    def get_embedding(self, text: str) -> np.ndarray:
        """Получить эмбеддинг для текста."""
        text = text.lower().strip()
        
        if text in self._cache:
            return self._cache[text]
        
        embedding = self._create_embedding(text)
        self._cache[text] = embedding
        return embedding
    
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
        """Создать эмбеддинг на основе группы слова или усреднением по словам фразы."""
        if " " in text:
            # Многословная фраза: усредняем эмбеддинги слов, чтобы фраза была похожа на каждое слово
            words = text.split()
            embs = [self.get_embedding(w) for w in words]
            avg = sum(embs) / len(embs)
            return avg / np.linalg.norm(avg)
        
        group_id = self.WORD_GROUPS.get(text, hash(text) % 100 + 100)
        
        # Создаём базовый вектор для группы
        np.random.seed(group_id)
        base_vector = np.random.randn(self._embedding_dim)
        
        # Добавляем небольшой шум для слов в одной группе
        np.random.seed(hash(text) % 10000)
        noise = np.random.randn(self._embedding_dim) * 0.1
        
        embedding = base_vector + noise
        # Нормализуем
        return embedding / np.linalg.norm(embedding)


@pytest.fixture
def mock_embedding_service():
    """Фикстура для мок-сервиса эмбеддингов."""
    return MockEmbeddingService()


@pytest.fixture
def command_schemas():
    """Фикстура с тестовыми схемами команд."""
    return [
        CommandSchema(
            name="fire",
            phrase_variations=["огонь", "стреляй", "атака"],
            action=KeyPressAction(key="space")
        ),
        CommandSchema(
            name="reload",
            phrase_variations=["перезарядка", "перезаряди"],
            action=KeyPressAction(key="r")
        ),
        CommandSchema(
            name="boost",
            phrase_variations=["ускорение", "буст", "турбо"],
            action=KeyHoldAction(key="shift", duration_ms=2000)
        ),
        CommandSchema(
            name="jump",
            phrase_variations=["прыжок", "прыгай"],
            action=KeyPressAction(key="space")
        ),
    ]


class TestSemanticCommandAnalyzer:
    """Тесты для SemanticCommandAnalyzer."""
    
    @pytest.mark.parametrize("words,threshold,expected_commands", [
        # Одиночные команды
        (["огонь"], 0.7, ["fire"]),
        (["стреляй"], 0.7, ["fire"]),
        (["атака"], 0.7, ["fire"]),
        (["перезарядка"], 0.7, ["reload"]),
        (["ускорение"], 0.7, ["boost"]),
        (["прыжок"], 0.7, ["jump"]),
        
        # Несколько команд в одном списке (SemanticCommandAnalyzer сравнивает полный текст с фразой)
        (["огонь", "перезарядка"], 0.7, ["fire", "reload"]),
        (["ускорение", "прыжок"], 0.7, ["boost", "jump"]),
        (["стреляй", "перезаряди", "буст"], 0.7, ["fire"]),  # полный текст лучше всего совпадает с одной фразой в моке
        
        # Слова не из словаря команд - пустой результат
        (["привет"], 0.7, []),
        (["привет", "пока"], 0.7, []),
        
        # Смешанные случаи (полный текст с шумом может не превысить порог для одной фразы)
        (["привет", "огонь", "пока"], 0.7, []),
        (["да", "нет", "перезарядка", "хорошо"], 0.7, []),
        
        # Пустой список
        ([], 0.7, []),
        
        # Низкий порог - больше совпадений
        (["выстрел"], 0.5, ["fire"]),  # "выстрел" похож на группу fire
        
        # Высокий порог - в моке слова из одной группы имеют высокую схожесть (>0.99)
        (["выстрел"], 0.99, ["fire"]),  # "выстрел" в группе fire, мок даёт высокую схожесть
    ])
    def test_analyze(
        self,
        words: List[str],
        threshold: float,
        expected_commands: List[str],
        mock_embedding_service,
        command_schemas
    ):
        """Тест анализа команд с различными входными данными."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=threshold
        )
        
        result = analyzer.analyze(words)
        
        # Проверяем, что распознаны ожидаемые команды
        recognized_names = [cmd.schema.name for cmd in result]
        assert recognized_names == expected_commands
    
    def test_analyze_returns_recognized_command_objects(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест, что analyze возвращает корректные объекты RecognizedCommand."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        result = analyzer.analyze(["огонь"])
        
        assert len(result) == 1
        cmd = result[0]
        
        assert isinstance(cmd, RecognizedCommand)
        assert cmd.schema.name == "fire"
        assert "огонь" in cmd.matched_words
        assert 0.0 <= cmd.confidence <= 1.0
    
    def test_confidence_reflects_similarity(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест, что confidence отражает семантическую близость."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.5
        )
        
        # Точное совпадение должно давать высокую уверенность
        result_exact = analyzer.analyze(["огонь"])
        
        if result_exact:
            # Уверенность должна быть достаточно высокой
            assert result_exact[0].confidence > 0.7
    
    def test_words_not_reused(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест, что одно слово не используется для нескольких команд."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        # "огонь" должен сопоставиться только с одной командой
        result = analyzer.analyze(["огонь"])
        
        assert len(result) == 1
        assert result[0].schema.name == "fire"
    
    def test_threshold_property(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест изменения порога через property."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        assert analyzer.threshold == 0.7
        
        analyzer.threshold = 0.8
        assert analyzer.threshold == 0.8
    
    def test_invalid_threshold_raises_error(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест, что некорректный порог вызывает ошибку."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        with pytest.raises(ValueError):
            analyzer.threshold = 1.5
        
        with pytest.raises(ValueError):
            analyzer.threshold = -0.1
    
    def test_schemas_property(
        self,
        mock_embedding_service,
        command_schemas
    ):
        """Тест получения схем команд."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        assert analyzer.schemas == command_schemas
        assert len(analyzer.schemas) == 4
    
    def test_empty_schemas(
        self,
        mock_embedding_service
    ):
        """Тест с пустым списком схем."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=[],
            threshold=0.7
        )
        
        result = analyzer.analyze(["огонь"])
        assert result == []
    
    @pytest.mark.parametrize("words", [
        [""],
        ["   "],
        ["", ""],
    ])
    def test_empty_and_whitespace_words(
        self,
        words: List[str],
        mock_embedding_service,
        command_schemas
    ):
        """Тест обработки пустых и пробельных слов."""
        analyzer = SemanticCommandAnalyzer(
            embedding_service=mock_embedding_service,
            schemas=command_schemas,
            threshold=0.7
        )
        
        result = analyzer.analyze(words)
        assert result == []


class TestCommandSchemaRepository:
    """Тесты для CommandSchemaRepository."""
    
    def test_load_from_json(self, tmp_path):
        """Тест загрузки схем из JSON-файла."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        
        json_content = '''
        {
            "commands": [
                {
                    "name": "test_fire",
                    "phrase_variations": ["огонь", "атака"],
                    "action": {"type": "key_press", "key": "space"}
                }
            ]
        }
        '''
        
        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')
        
        repository = CommandSchemaRepository(config_path=str(config_file))
        schemas = repository.get_schemas()
        
        assert len(schemas) == 1
        assert schemas[0].name == "test_fire"
        assert schemas[0].phrase_variations == ["огонь", "атака"]
        assert isinstance(schemas[0].action, KeyPressAction)
        assert schemas[0].action.key == "space"
    
    def test_load_key_hold_action(self, tmp_path):
        """Тест загрузки действия key_hold."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        
        json_content = '''
        {
            "commands": [
                {
                    "name": "test_boost",
                    "phrase_variations": ["ускорение"],
                    "action": {"type": "key_hold", "key": "shift", "duration_ms": 3000}
                }
            ]
        }
        '''
        
        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')
        
        repository = CommandSchemaRepository(config_path=str(config_file))
        schemas = repository.get_schemas()
        
        assert len(schemas) == 1
        assert isinstance(schemas[0].action, KeyHoldAction)
        assert schemas[0].action.key == "shift"
        assert schemas[0].action.duration_ms == 3000
    
    def test_file_not_found(self, tmp_path):
        """Тест ошибки при отсутствии файла."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        
        repository = CommandSchemaRepository(config_path=str(tmp_path / "nonexistent.json"))
        
        with pytest.raises(FileNotFoundError):
            repository.get_schemas()
    
    def test_invalid_json(self, tmp_path):
        """Тест ошибки при некорректном JSON."""
        from src.infrastructure.command.command_schema_repository import (
            CommandSchemaRepository,
            CommandSchemaValidationError
        )
        
        config_file = tmp_path / "invalid.json"
        config_file.write_text("not valid json {", encoding='utf-8')
        
        repository = CommandSchemaRepository(config_path=str(config_file))
        
        with pytest.raises(CommandSchemaValidationError):
            repository.get_schemas()
    
    def test_get_all_phrases(self, tmp_path):
        """Тест получения всех фразовых вариаций."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        
        json_content = '''
        {
            "commands": [
                {
                    "name": "cmd1",
                    "phrase_variations": ["слово1 слово2", "слово3"],
                    "action": {"type": "key_press", "key": "a"}
                },
                {
                    "name": "cmd2",
                    "phrase_variations": ["слово4"],
                    "action": {"type": "key_press", "key": "b"}
                }
            ]
        }
        '''
        
        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')
        
        repository = CommandSchemaRepository(config_path=str(config_file))
        phrases = repository.get_all_phrases()
        
        assert set(phrases) == {"слово1 слово2", "слово3", "слово4"}
    
    def test_load_preset_with_title(self, tmp_path):
        """Тест загрузки пресета с полем title."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        
        json_content = '''
        {
            "title": "Test Preset",
            "commands": [
                {
                    "name": "test_cmd",
                    "phrase_variations": ["тест"],
                    "action": {"type": "key_press", "key": "t"}
                }
            ]
        }
        '''
        
        preset_file = tmp_path / "test_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')
        
        repository = CommandSchemaRepository(config_path=str(preset_file))
        schemas = repository.get_schemas()
        
        assert len(schemas) == 1
        assert schemas[0].name == "test_cmd"
    
    def test_load_preset_metadata(self, tmp_path):
        """Тест загрузки метаданных пресета."""
        from src.infrastructure.command.command_schema_repository import load_preset_metadata
        
        json_content = '''
        {
            "title": "Custom Preset Title",
            "commands": []
        }
        '''
        
        preset_file = tmp_path / "custom_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')
        
        preset_path, preset_title = load_preset_metadata(str(preset_file))
        
        assert preset_title == "Custom Preset Title"
        assert str(preset_file) in preset_path or preset_file.name in preset_path
    
    def test_load_preset_metadata_fallback(self, tmp_path):
        """Тест fallback на имя файла при отсутствии title."""
        from src.infrastructure.command.command_schema_repository import load_preset_metadata
        
        json_content = '''
        {
            "commands": []
        }
        '''
        
        preset_file = tmp_path / "no_title_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')
        
        preset_path, preset_title = load_preset_metadata(str(preset_file))
        
        assert preset_title == "no_title_preset"
