"""Экспериментальный тест: сравнение Navec word-level embeddings vs sentence-transformers.

Гипотеза: Word-level эмбеддинги (Navec) дают меньше ложноположительных срабатываний,
чем sentence-level эмбеддинги (sentence-transformers), за счёт фокуса на лексическом,
а не контекстном сходстве.

Запуск:
    pytest tests/experiments/test_navec_hypothesis.py -v -s
    
    # Только сравнительные тесты (требуют оба движка):
    pytest tests/experiments/test_navec_hypothesis.py -v -s -k "Comparison"
    
    # Запуск как скрипт для быстрой отладки:
    python tests/experiments/test_navec_hypothesis.py

Установка Navec:
    pip install navec
    
    # Или с GitHub (если pip не работает):
    pip install git+https://github.com/natasha/navec.git
    
    # Модель (~50 MB) скачивается автоматически при первом запуске.
    # Вручную: https://storage.yandexcloud.net/natasha-navec/packs/navec_hudlit_v1_12B_500K_300d_100q.tar
    
Альтернатива - Gensim с русским FastText:
    pip install gensim
    # Модель fasttext-wiki (~4 GB) скачивается автоматически через gensim.
"""
import json
import re
from dataclasses import dataclass
from pathlib import Path
from typing import List, Dict, Optional, Tuple, Any
import logging

import pytest
import numpy as np

logger = logging.getLogger(__name__)


# ============================================================================
# Navec Embedding Service
# ============================================================================

try:
    from navec import Navec
    HAS_NAVEC = True
except ImportError:
    HAS_NAVEC = False
    Navec = None


# URL для загрузки модели Navec
NAVEC_MODEL_URL = "https://storage.yandexcloud.net/natasha-navec/packs/navec_hudlit_v1_12B_500K_300d_100q.tar"
NAVEC_MODEL_PATH = Path(__file__).parent / "navec_hudlit_v1_12B_500K_300d_100q.tar"


def download_navec_model() -> Path:
    """Скачать модель Navec, если её нет локально."""
    if NAVEC_MODEL_PATH.exists():
        return NAVEC_MODEL_PATH
    
    import urllib.request
    logger.info(f"Downloading Navec model from {NAVEC_MODEL_URL}...")
    urllib.request.urlretrieve(NAVEC_MODEL_URL, NAVEC_MODEL_PATH)
    logger.info(f"Navec model saved to {NAVEC_MODEL_PATH}")
    return NAVEC_MODEL_PATH


class NavecEmbeddingService:
    """Word-level embedding сервис на основе Navec.
    
    Для фраз использует усреднение векторов слов (mean pooling).
    """
    
    def __init__(self, model_path: Optional[Path] = None):
        """Инициализация.
        
        Args:
            model_path: Путь к файлу модели Navec. Если None, скачивается автоматически.
        """
        if not HAS_NAVEC:
            raise ImportError("navec not installed. Run: pip install navec")
        
        if model_path is None:
            model_path = download_navec_model()
        
        self._navec = Navec.load(str(model_path))
        self._embedding_dim = 300  # Navec dimension
        self._cache: Dict[str, np.ndarray] = {}
        
        logger.info(f"NavecEmbeddingService initialized with model: {model_path}")
    
    def get_word_embedding(self, word: str) -> Optional[np.ndarray]:
        """Получить эмбеддинг одного слова.
        
        Args:
            word: Слово в нижнем регистре.
            
        Returns:
            Вектор эмбеддинга или None, если слово отсутствует в словаре.
        """
        word_lower = word.lower().strip()
        if word_lower in self._cache:
            return self._cache[word_lower]
        
        if word_lower in self._navec:
            embedding = np.array(self._navec[word_lower], dtype=np.float32)
            self._cache[word_lower] = embedding
            return embedding
        return None
    
    def get_phrase_embedding(self, phrase: str) -> Optional[np.ndarray]:
        """Получить эмбеддинг фразы как среднее эмбеддингов слов.
        
        Args:
            phrase: Фраза (несколько слов через пробел).
            
        Returns:
            Усреднённый вектор или None, если ни одно слово не найдено.
        """
        if phrase in self._cache:
            return self._cache[phrase]
        
        words = self._tokenize(phrase)
        vectors = []
        
        for word in words:
            emb = self.get_word_embedding(word)
            if emb is not None:
                vectors.append(emb)
        
        if not vectors:
            return None
        
        result = np.mean(vectors, axis=0)
        self._cache[phrase] = result
        return result
    
    def compute_similarity(self, vec1: np.ndarray, vec2: np.ndarray) -> float:
        """Косинусное сходство между двумя векторами.
        
        Args:
            vec1: Первый вектор.
            vec2: Второй вектор.
            
        Returns:
            Косинусное сходство [0.0, 1.0] (отрицательные значения обрезаются до 0).
        """
        norm1 = np.linalg.norm(vec1)
        norm2 = np.linalg.norm(vec2)
        
        if norm1 < 1e-10 or norm2 < 1e-10:
            return 0.0
        
        similarity = float(np.dot(vec1, vec2) / (norm1 * norm2))
        return max(0.0, similarity)  # Clamp negative values
    
    def phrase_similarity(self, phrase1: str, phrase2: str) -> float:
        """Сходство между двумя фразами.
        
        Args:
            phrase1: Первая фраза.
            phrase2: Вторая фраза.
            
        Returns:
            Косинусное сходство или 0.0, если одна из фраз не имеет эмбеддинга.
        """
        emb1 = self.get_phrase_embedding(phrase1)
        emb2 = self.get_phrase_embedding(phrase2)
        
        if emb1 is None or emb2 is None:
            return 0.0
        
        return self.compute_similarity(emb1, emb2)
    
    def _tokenize(self, text: str) -> List[str]:
        """Токенизировать текст в список слов."""
        text_lower = text.lower()
        cleaned = re.sub(r'[^\w\s]', ' ', text_lower)
        return [w for w in cleaned.split() if w]


# ============================================================================
# Navec-based Command Analyzer
# ============================================================================

@dataclass
class NavecMatchCandidate:
    """Кандидат на совпадение команды."""
    command_name: str
    matched_phrase: str
    reference_phrase: str
    similarity: float
    ngram_length: int


class NavecCommandAnalyzer:
    """Анализатор команд на основе Navec word-level эмбеддингов и n-грамм.
    
    Использует mean pooling для фраз и адаптивные пороги по длине n-граммы.
    """
    
    DEFAULT_SIMILARITY_THRESHOLDS = [0.85, 0.80, 0.75]  # 1-gram, 2-gram, 3+
    
    def __init__(
        self,
        navec_service: NavecEmbeddingService,
        commands: Dict[str, List[str]],  # {name: [phrase_variations]}
        similarity_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = 4,
    ):
        """Инициализация.
        
        Args:
            navec_service: Сервис Navec эмбеддингов.
            commands: Словарь команд {имя: [список фраз]}.
            similarity_thresholds: Пороги по длине n-граммы [1-слово, 2-слова, 3+].
            max_ngram_length: Максимальная длина n-граммы.
        """
        self._navec = navec_service
        self._commands = commands
        self._thresholds = list(similarity_thresholds or self.DEFAULT_SIMILARITY_THRESHOLDS)
        self._max_ngram = max_ngram_length
        
        # Предвычисляем эмбеддинги эталонных фраз
        self._phrase_embeddings: Dict[str, Tuple[np.ndarray, str]] = {}  # phrase -> (embedding, command_name)
        self._precompute_embeddings()
    
    def _precompute_embeddings(self) -> None:
        """Предвычислить эмбеддинги всех эталонных фраз."""
        for cmd_name, phrases in self._commands.items():
            for phrase in phrases:
                phrase_lower = phrase.lower()
                emb = self._navec.get_phrase_embedding(phrase_lower)
                if emb is not None:
                    self._phrase_embeddings[phrase_lower] = (emb, cmd_name)
                else:
                    logger.warning(f"No embedding for phrase: '{phrase}' (command: {cmd_name})")
        
        logger.info(f"Precomputed {len(self._phrase_embeddings)} phrase embeddings")
    
    def _get_threshold(self, ngram_length: int) -> float:
        """Порог для данной длины n-граммы."""
        idx = min(ngram_length - 1, len(self._thresholds) - 1)
        return self._thresholds[max(0, idx)]
    
    def _tokenize(self, text: str) -> List[str]:
        """Токенизация текста."""
        text_lower = text.lower()
        cleaned = re.sub(r'[^\w\s]', ' ', text_lower)
        return [w for w in cleaned.split() if w]
    
    def _generate_ngrams(self, words: List[str]) -> List[Tuple[str, int]]:
        """Генерация n-грамм.
        
        Returns:
            Список кортежей (ngram_phrase, ngram_length).
        """
        ngrams = []
        num_words = len(words)
        
        for n in range(1, min(num_words + 1, self._max_ngram + 1)):
            for i in range(num_words - n + 1):
                phrase = " ".join(words[i:i + n])
                ngrams.append((phrase, n))
        
        return ngrams
    
    def analyze(self, text: str) -> List[NavecMatchCandidate]:
        """Анализировать текст и найти команды.
        
        Args:
            text: Входной текст.
            
        Returns:
            Список найденных кандидатов.
        """
        if not text or not text.strip():
            return []
        
        words = self._tokenize(text)
        if not words:
            return []
        
        ngrams = self._generate_ngrams(words)
        candidates = []
        
        for ngram_phrase, ngram_len in ngrams:
            ngram_emb = self._navec.get_phrase_embedding(ngram_phrase)
            if ngram_emb is None:
                continue
            
            threshold = self._get_threshold(ngram_len)
            
            for ref_phrase, (ref_emb, cmd_name) in self._phrase_embeddings.items():
                similarity = self._navec.compute_similarity(ngram_emb, ref_emb)
                
                if similarity >= threshold:
                    candidates.append(NavecMatchCandidate(
                        command_name=cmd_name,
                        matched_phrase=ngram_phrase,
                        reference_phrase=ref_phrase,
                        similarity=similarity,
                        ngram_length=ngram_len,
                    ))
        
        # Сортируем по similarity DESC, выбираем лучший для каждой команды
        candidates.sort(key=lambda c: c.similarity, reverse=True)
        
        seen_commands = set()
        best_candidates = []
        for c in candidates:
            if c.command_name not in seen_commands:
                best_candidates.append(c)
                seen_commands.add(c.command_name)
        
        return best_candidates


# ============================================================================
# Gensim/FastText Embedding Service (alternative to Navec)
# ============================================================================

try:
    import gensim.downloader as gensim_api
    HAS_GENSIM = True
except ImportError:
    HAS_GENSIM = False
    gensim_api = None


class GensimEmbeddingService:
    """Word-level embedding сервис на основе Gensim.
    
    Использует предобученные FastText/Word2Vec модели.
    """
    
    # Доступные русские модели в gensim-data:
    # - 'word2vec-ruscorpora-300' (~500 MB) - Word2Vec на русском корпусе
    # - 'fasttext-wiki-news-subwords-300' (~1 GB) - FastText (англ.)
    # Для русского FastText нужно скачать отдельно с: 
    # https://fasttext.cc/docs/en/crawl-vectors.html
    
    DEFAULT_MODEL = "word2vec-ruscorpora-300"
    
    def __init__(self, model_name: Optional[str] = None):
        """Инициализация.
        
        Args:
            model_name: Имя модели из gensim-data или путь к файлу.
        """
        if not HAS_GENSIM:
            raise ImportError("gensim not installed. Run: pip install gensim")
        
        model_name = model_name or self.DEFAULT_MODEL
        logger.info(f"Loading Gensim model: {model_name} (may take a while)...")
        
        self._model = gensim_api.load(model_name)
        self._embedding_dim = self._model.vector_size
        self._cache: Dict[str, np.ndarray] = {}
        
        logger.info(f"GensimEmbeddingService initialized: dim={self._embedding_dim}")
    
    def get_word_embedding(self, word: str) -> Optional[np.ndarray]:
        """Получить эмбеддинг одного слова."""
        word_lower = word.lower().strip()
        if word_lower in self._cache:
            return self._cache[word_lower]
        
        try:
            embedding = self._model[word_lower].astype(np.float32)
            self._cache[word_lower] = embedding
            return embedding
        except KeyError:
            return None
    
    def get_phrase_embedding(self, phrase: str) -> Optional[np.ndarray]:
        """Получить эмбеддинг фразы как среднее эмбеддингов слов."""
        if phrase in self._cache:
            return self._cache[phrase]
        
        words = self._tokenize(phrase)
        vectors = []
        
        for word in words:
            emb = self.get_word_embedding(word)
            if emb is not None:
                vectors.append(emb)
        
        if not vectors:
            return None
        
        result = np.mean(vectors, axis=0)
        self._cache[phrase] = result
        return result
    
    def compute_similarity(self, vec1: np.ndarray, vec2: np.ndarray) -> float:
        """Косинусное сходство."""
        norm1 = np.linalg.norm(vec1)
        norm2 = np.linalg.norm(vec2)
        if norm1 < 1e-10 or norm2 < 1e-10:
            return 0.0
        return max(0.0, float(np.dot(vec1, vec2) / (norm1 * norm2)))
    
    def phrase_similarity(self, phrase1: str, phrase2: str) -> float:
        """Сходство между двумя фразами."""
        emb1 = self.get_phrase_embedding(phrase1)
        emb2 = self.get_phrase_embedding(phrase2)
        if emb1 is None or emb2 is None:
            return 0.0
        return self.compute_similarity(emb1, emb2)
    
    def _tokenize(self, text: str) -> List[str]:
        text_lower = text.lower()
        cleaned = re.sub(r'[^\w\s]', ' ', text_lower)
        return [w for w in cleaned.split() if w]


# ============================================================================
# Sentence-transformers service (for comparison)
# ============================================================================

try:
    from src.infrastructure.embeddings.embedding_service import EmbeddingService
    HAS_SENTENCE_TRANSFORMERS = True
except ImportError:
    HAS_SENTENCE_TRANSFORMERS = False
    EmbeddingService = None


class SentenceTransformerAnalyzer:
    """Анализатор на sentence-transformers (текущий подход) для сравнения."""
    
    DEFAULT_SIMILARITY_THRESHOLDS = [0.92, 0.85, 0.75]
    
    def __init__(
        self,
        embedding_service,
        commands: Dict[str, List[str]],
        similarity_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = 4,
    ):
        self._embedding = embedding_service
        self._commands = commands
        self._thresholds = list(similarity_thresholds or self.DEFAULT_SIMILARITY_THRESHOLDS)
        self._max_ngram = max_ngram_length
        
        self._phrase_embeddings: Dict[str, Tuple[Any, str]] = {}
        self._precompute_embeddings()
    
    def _precompute_embeddings(self) -> None:
        all_phrases = []
        for cmd_name, phrases in self._commands.items():
            for phrase in phrases:
                all_phrases.append((phrase.lower(), cmd_name))
        
        phrases_only = [p for p, _ in all_phrases]
        embeddings = self._embedding.get_embeddings_batch(phrases_only)
        
        for (phrase, cmd_name), emb in zip(all_phrases, embeddings):
            self._phrase_embeddings[phrase] = (emb, cmd_name)
    
    def _get_threshold(self, ngram_length: int) -> float:
        idx = min(ngram_length - 1, len(self._thresholds) - 1)
        return self._thresholds[max(0, idx)]
    
    def _tokenize(self, text: str) -> List[str]:
        text_lower = text.lower()
        cleaned = re.sub(r'[^\w\s]', ' ', text_lower)
        return [w for w in cleaned.split() if w]
    
    def _generate_ngrams(self, words: List[str]) -> List[Tuple[str, int]]:
        ngrams = []
        num_words = len(words)
        for n in range(1, min(num_words + 1, self._max_ngram + 1)):
            for i in range(num_words - n + 1):
                phrase = " ".join(words[i:i + n])
                ngrams.append((phrase, n))
        return ngrams
    
    def analyze(self, text: str) -> List[NavecMatchCandidate]:
        if not text or not text.strip():
            return []
        
        words = self._tokenize(text)
        if not words:
            return []
        
        ngrams = self._generate_ngrams(words)
        phrases_only = [p for p, _ in ngrams]
        ngram_embeddings = self._embedding.get_embeddings_batch(phrases_only)
        
        candidates = []
        for (ngram_phrase, ngram_len), ngram_emb in zip(ngrams, ngram_embeddings):
            threshold = self._get_threshold(ngram_len)
            
            for ref_phrase, (ref_emb, cmd_name) in self._phrase_embeddings.items():
                similarity = self._embedding.compute_similarity(ngram_emb, ref_emb)
                
                if similarity >= threshold:
                    candidates.append(NavecMatchCandidate(
                        command_name=cmd_name,
                        matched_phrase=ngram_phrase,
                        reference_phrase=ref_phrase,
                        similarity=similarity,
                        ngram_length=ngram_len,
                    ))
        
        candidates.sort(key=lambda c: c.similarity, reverse=True)
        
        seen_commands = set()
        best_candidates = []
        for c in candidates:
            if c.command_name not in seen_commands:
                best_candidates.append(c)
                seen_commands.add(c.command_name)
        
        return best_candidates


# ============================================================================
# Test Data
# ============================================================================

def load_mw5_commands() -> Dict[str, List[str]]:
    """Загрузить команды из пресета MW5."""
    preset_path = Path(__file__).parent.parent.parent / "presets" / "mw5mercs.default.json"
    
    with open(preset_path, "r", encoding="utf-8") as f:
        data = json.load(f)
    
    commands = {}
    for cmd in data["commands"]:
        commands[cmd["name"]] = cmd["phrase_variations"]
    
    return commands


# Тестовые данные: (входной текст, ожидаемые команды)
TEST_CASES = [
    # Позитивные: точные фразы из пресета
    ("переключить тепловую перегрузку", ["overheat"]),
    ("переключить ночное видение", ["night_vision"]),
    ("переключить тепловизор", ["thermovision"]),
    ("переключить фонари", ["light"]),
    ("весь отряд", ["to_all_lance"]),
    ("весь ленс", ["to_all_lance"]),
    ("приказ копью", ["to_all_lance"]),
    ("первый", ["to_first_lancemate"]),
    ("второй", ["to_second_lancemate"]),
    ("третий", ["to_third_lancemate"]),
    ("атакуй", ["attack"]),
    ("атакуй мою цель", ["attack"]),
    ("открыть огонь", ["attack"]),
    ("следуй за мной", ["follow_me"]),
    ("ко мне", ["follow_me"]),
    ("прекратить огонь", ["cease_fire"]),
    ("отмена", ["cancel_order"]),
    ("отмена команды", ["cancel_order"]),
    
    # Негативные: НЕ должны распознаваться
    ("тебя скопировать то", []),
    ("так как у", []),
    ("как дела погода отличная", []),
    ("краше", []),
    ("буст", []),
    ("привет мир", []),
]


# ============================================================================
# Fixtures
# ============================================================================

@pytest.fixture(scope="module")
def mw5_commands() -> Dict[str, List[str]]:
    """Команды MW5 из пресета."""
    return load_mw5_commands()


@pytest.fixture(scope="module")
def navec_service():
    """Navec embedding service."""
    if not HAS_NAVEC:
        pytest.skip("navec not installed. Run: pip install navec")
    return NavecEmbeddingService()


@pytest.fixture(scope="module")
def navec_analyzer(navec_service, mw5_commands):
    """Navec-based command analyzer."""
    return NavecCommandAnalyzer(
        navec_service=navec_service,
        commands=mw5_commands,
        similarity_thresholds=[0.85, 0.80, 0.75],
        max_ngram_length=4,
    )


@pytest.fixture(scope="module")
def gensim_service():
    """Gensim word-level embedding service."""
    if not HAS_GENSIM:
        pytest.skip("gensim not installed. Run: pip install gensim")
    return GensimEmbeddingService()


@pytest.fixture(scope="module")
def gensim_analyzer(gensim_service, mw5_commands):
    """Gensim-based command analyzer."""
    # Используем NavecCommandAnalyzer, т.к. интерфейсы совместимы
    return NavecCommandAnalyzer(
        navec_service=gensim_service,  # type: ignore (duck typing)
        commands=mw5_commands,
        similarity_thresholds=[0.85, 0.80, 0.75],
        max_ngram_length=4,
    )


@pytest.fixture(scope="module")
def st_service():
    """Sentence-transformers embedding service."""
    if not HAS_SENTENCE_TRANSFORMERS:
        pytest.skip("sentence-transformers not installed")
    return EmbeddingService(
        model_name="paraphrase-multilingual-MiniLM-L12-v2",
        cache_embeddings=True,
    )


@pytest.fixture(scope="module")
def st_analyzer(st_service, mw5_commands):
    """Sentence-transformers command analyzer."""
    return SentenceTransformerAnalyzer(
        embedding_service=st_service,
        commands=mw5_commands,
        similarity_thresholds=[0.92, 0.85, 0.75],
        max_ngram_length=4,
    )


# ============================================================================
# Tests
# ============================================================================

@pytest.mark.skipif(not HAS_NAVEC, reason="navec not installed")
@pytest.mark.slow
class TestNavecHypothesis:
    """Тесты для проверки гипотезы о Navec word-level эмбеддингах."""
    
    def test_navec_model_loaded(self, navec_service):
        """Модель Navec загружается успешно."""
        # Проверяем наличие типичных русских слов
        assert navec_service.get_word_embedding("атака") is not None
        assert navec_service.get_word_embedding("огонь") is not None
        assert navec_service.get_word_embedding("команда") is not None
    
    def test_navec_phrase_embedding(self, navec_service):
        """Mean pooling для фраз работает корректно."""
        emb1 = navec_service.get_phrase_embedding("открыть огонь")
        emb2 = navec_service.get_phrase_embedding("прекратить огонь")
        
        assert emb1 is not None
        assert emb2 is not None
        assert emb1.shape == (300,)
        assert emb2.shape == (300,)
        
        # Фразы с общим словом "огонь" должны быть похожи, но не идентичны
        similarity = navec_service.phrase_similarity("открыть огонь", "прекратить огонь")
        assert 0.5 < similarity < 1.0
    
    @pytest.mark.parametrize("text,expected_commands", TEST_CASES)
    def test_navec_analyzer(
        self,
        text: str,
        expected_commands: List[str],
        navec_analyzer: NavecCommandAnalyzer,
    ):
        """Тест Navec-анализатора на тестовых данных."""
        result = navec_analyzer.analyze(text)
        recognized = [c.command_name for c in result]
        
        if not expected_commands:
            # Ожидаем пустой результат
            assert recognized == [], (
                f"NAVEC False positive for '{text}': got {recognized}"
            )
        else:
            # Ожидаем совпадение
            assert len(result) >= 1, f"NAVEC: Expected command for '{text}', got nothing"
            assert recognized[0] == expected_commands[0], (
                f"NAVEC: Expected {expected_commands}, got {recognized} for '{text}'"
            )


@pytest.mark.skipif(not HAS_GENSIM, reason="gensim not installed")
@pytest.mark.slow
class TestGensimHypothesis:
    """Тесты для проверки гипотезы с Gensim word-level эмбеддингами."""
    
    def test_gensim_model_loaded(self, gensim_service):
        """Модель Gensim загружается успешно."""
        # Проверяем наличие типичных русских слов
        assert gensim_service.get_word_embedding("атака") is not None
        assert gensim_service.get_word_embedding("огонь") is not None
    
    @pytest.mark.parametrize("text,expected_commands", TEST_CASES)
    def test_gensim_analyzer(
        self,
        text: str,
        expected_commands: List[str],
        gensim_analyzer,
    ):
        """Тест Gensim-анализатора на тестовых данных."""
        result = gensim_analyzer.analyze(text)
        recognized = [c.command_name for c in result]
        
        if not expected_commands:
            assert recognized == [], (
                f"GENSIM False positive for '{text}': got {recognized}"
            )
        else:
            assert len(result) >= 1, f"GENSIM: Expected command for '{text}', got nothing"
            assert recognized[0] == expected_commands[0], (
                f"GENSIM: Expected {expected_commands}, got {recognized} for '{text}'"
            )


@pytest.mark.skipif(
    not HAS_SENTENCE_TRANSFORMERS, 
    reason="sentence-transformers not installed"
)
@pytest.mark.slow
class TestSentenceTransformersBaseline:
    """Базовый тест sentence-transformers для сравнения."""
    
    @pytest.mark.parametrize("text,expected_commands", TEST_CASES)
    def test_st_analyzer(
        self,
        text: str,
        expected_commands: List[str],
        st_analyzer: SentenceTransformerAnalyzer,
    ):
        """Тест sentence-transformers анализатора на тех же данных."""
        result = st_analyzer.analyze(text)
        recognized = [c.command_name for c in result]
        
        if not expected_commands:
            assert recognized == [], (
                f"ST False positive for '{text}': got {recognized}"
            )
        else:
            assert len(result) >= 1, f"ST: Expected command for '{text}', got nothing"
            assert recognized[0] == expected_commands[0], (
                f"ST: Expected {expected_commands}, got {recognized} for '{text}'"
            )


@pytest.mark.skipif(
    not HAS_SENTENCE_TRANSFORMERS,
    reason="sentence-transformers required for comparison"
)
@pytest.mark.slow
class TestComparison:
    """Сравнительный анализ Word-level vs Sentence-level эмбеддингов."""
    
    def _get_word_level_service(self, navec_service, gensim_service):
        """Получить доступный word-level сервис (Navec или Gensim)."""
        if navec_service is not None:
            return navec_service, "Navec"
        if gensim_service is not None:
            return gensim_service, "Gensim"
        return None, None
    
    def test_compare_similarity_scores(
        self, 
        st_service,
        navec_service=None,
        gensim_service=None,
    ):
        """Сравнение значений similarity для проблемных случаев."""
        word_svc, word_name = self._get_word_level_service(navec_service, gensim_service)
        if word_svc is None:
            pytest.skip("Neither navec nor gensim available")
        
        problem_pairs = [
            ("краше", "буст"),  # Известный ложноположительный в ST
            ("огонь", "пламя"),  # Синонимы
            ("первый", "второй"),  # Числительные
            ("атака", "оборона"),  # Антонимы
            ("команда", "приказ"),  # Синонимы
        ]
        
        print("\n" + "=" * 70)
        print(f"СРАВНЕНИЕ SIMILARITY SCORES: {word_name} vs Sentence-transformers")
        print("=" * 70)
        
        for w1, w2 in problem_pairs:
            word_sim = word_svc.phrase_similarity(w1, w2)
            
            emb1 = st_service.get_embedding(w1)
            emb2 = st_service.get_embedding(w2)
            st_sim = st_service.compute_similarity(emb1, emb2)
            
            print(f"\n'{w1}' <-> '{w2}':")
            print(f"  {word_name:8s}: {word_sim:.4f}")
            print(f"  ST:       {st_sim:.4f}")
            print(f"  Diff:     {st_sim - word_sim:+.4f}")
    
    def test_false_positive_comparison(
        self,
        st_analyzer: SentenceTransformerAnalyzer,
        mw5_commands: Dict[str, List[str]],
        navec_analyzer=None,
        gensim_analyzer=None,
    ):
        """Сравнение количества ложноположительных срабатываний."""
        word_analyzer = navec_analyzer or gensim_analyzer
        word_name = "Navec" if navec_analyzer else ("Gensim" if gensim_analyzer else None)
        
        if word_analyzer is None:
            pytest.skip("Neither navec nor gensim analyzer available")
        
        # Слова, которые НЕ должны распознаваться как команды
        negative_samples = [
            "тебя скопировать то",
            "так как у",
            "как дела погода отличная",
            "краше",
            "буст",
            "привет мир",
            "хорошо понятно",
            "давай попробуем",
            "сегодня погода хорошая",
            "нужно подумать",
            "я думаю что",
            "надо посмотреть",
            "интересно получается",
        ]
        
        word_fp = 0
        st_fp = 0
        
        print("\n" + "=" * 70)
        print(f"СРАВНЕНИЕ FALSE POSITIVES: {word_name} vs ST")
        print("=" * 70)
        
        for sample in negative_samples:
            word_result = word_analyzer.analyze(sample)
            st_result = st_analyzer.analyze(sample)
            
            word_cmds = [c.command_name for c in word_result]
            st_cmds = [c.command_name for c in st_result]
            
            if word_cmds:
                word_fp += 1
            if st_cmds:
                st_fp += 1
            
            if word_cmds or st_cmds:
                print(f"\n'{sample}':")
                if word_cmds:
                    print(f"  {word_name} FP: {word_cmds} (sim={word_result[0].similarity:.3f})")
                if st_cmds:
                    print(f"  ST FP:     {st_cmds} (sim={st_result[0].similarity:.3f})")
        
        print("\n" + "-" * 70)
        print(f"ИТОГО False Positives:")
        print(f"  {word_name:20s}: {word_fp} / {len(negative_samples)}")
        print(f"  Sentence-transformers: {st_fp} / {len(negative_samples)}")
        print("-" * 70)
        
        # Гипотеза: Word-level даёт меньше FP
        # Не делаем assert, чтобы тест был информативным
    
    def test_true_positive_comparison(
        self,
        st_analyzer: SentenceTransformerAnalyzer,
        navec_analyzer=None,
        gensim_analyzer=None,
    ):
        """Сравнение количества истинно-положительных срабатываний."""
        word_analyzer = navec_analyzer or gensim_analyzer
        word_name = "Navec" if navec_analyzer else ("Gensim" if gensim_analyzer else None)
        
        if word_analyzer is None:
            pytest.skip("Neither navec nor gensim analyzer available")
        
        positive_cases = [
            ("переключить тепловую перегрузку", "overheat"),
            ("весь отряд", "to_all_lance"),
            ("атакуй", "attack"),
            ("открыть огонь", "attack"),
            ("следуй за мной", "follow_me"),
            ("прекратить огонь", "cease_fire"),
            ("отмена", "cancel_order"),
            ("первый", "to_first_lancemate"),
            ("второй", "to_second_lancemate"),
            ("ко мне", "follow_me"),
        ]
        
        word_tp = 0
        st_tp = 0
        
        print("\n" + "=" * 70)
        print(f"СРАВНЕНИЕ TRUE POSITIVES: {word_name} vs ST")
        print("=" * 70)
        
        for text, expected in positive_cases:
            word_result = word_analyzer.analyze(text)
            st_result = st_analyzer.analyze(text)
            
            word_cmds = [c.command_name for c in word_result]
            st_cmds = [c.command_name for c in st_result]
            
            word_ok = expected in word_cmds
            st_ok = expected in st_cmds
            
            if word_ok:
                word_tp += 1
            if st_ok:
                st_tp += 1
            
            status_word = "✓" if word_ok else "✗"
            status_st = "✓" if st_ok else "✗"
            
            print(f"\n'{text}' -> {expected}:")
            print(f"  {word_name}: {status_word} {word_cmds}")
            print(f"  ST:    {status_st} {st_cmds}")
        
        print("\n" + "-" * 70)
        print(f"ИТОГО True Positives:")
        print(f"  {word_name:20s}: {word_tp} / {len(positive_cases)}")
        print(f"  Sentence-transformers: {st_tp} / {len(positive_cases)}")
        print("-" * 70)
    
    def test_summary_report(
        self,
        st_analyzer: SentenceTransformerAnalyzer,
        mw5_commands: Dict[str, List[str]],
        navec_analyzer=None,
        gensim_analyzer=None,
    ):
        """Сводный отчёт по всем тестовым случаям."""
        word_analyzer = navec_analyzer or gensim_analyzer
        word_name = "Navec" if navec_analyzer else ("Gensim" if gensim_analyzer else None)
        
        if word_analyzer is None:
            pytest.skip("Neither navec nor gensim analyzer available")
        
        word_tp, word_fp, word_fn = 0, 0, 0
        st_tp, st_fp, st_fn = 0, 0, 0
        
        for text, expected_commands in TEST_CASES:
            word_result = word_analyzer.analyze(text)
            st_result = st_analyzer.analyze(text)
            
            word_cmds = [c.command_name for c in word_result]
            st_cmds = [c.command_name for c in st_result]
            
            if expected_commands:
                # Положительный случай
                if expected_commands[0] in word_cmds:
                    word_tp += 1
                else:
                    word_fn += 1
                if expected_commands[0] in st_cmds:
                    st_tp += 1
                else:
                    st_fn += 1
            else:
                # Отрицательный случай
                if word_cmds:
                    word_fp += 1
                if st_cmds:
                    st_fp += 1
        
        print("\n" + "=" * 70)
        print("СВОДНЫЙ ОТЧЁТ")
        print("=" * 70)
        
        def precision(tp, fp):
            return tp / (tp + fp) if (tp + fp) > 0 else 0.0
        
        def recall(tp, fn):
            return tp / (tp + fn) if (tp + fn) > 0 else 0.0
        
        def f1(tp, fp, fn):
            p = precision(tp, fp)
            r = recall(tp, fn)
            return 2 * p * r / (p + r) if (p + r) > 0 else 0.0
        
        print(f"\n{word_name}:")
        print(f"  True Positives:  {word_tp}")
        print(f"  False Positives: {word_fp}")
        print(f"  False Negatives: {word_fn}")
        print(f"  Precision:       {precision(word_tp, word_fp):.2%}")
        print(f"  Recall:          {recall(word_tp, word_fn):.2%}")
        print(f"  F1 Score:        {f1(word_tp, word_fp, word_fn):.2%}")
        
        print(f"\nSentence-transformers:")
        print(f"  True Positives:  {st_tp}")
        print(f"  False Positives: {st_fp}")
        print(f"  False Negatives: {st_fn}")
        print(f"  Precision:       {precision(st_tp, st_fp):.2%}")
        print(f"  Recall:          {recall(st_tp, st_fn):.2%}")
        print(f"  F1 Score:        {f1(st_tp, st_fp, st_fn):.2%}")
        
        print("\n" + "=" * 70)


# ============================================================================
# Main: run as script for quick debugging
# ============================================================================

def run_quick_comparison():
    """Быстрое сравнение всех доступных движков."""
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    
    print("=" * 70)
    print("ЭКСПЕРИМЕНТ: Word-level vs Sentence-level эмбеддинги")
    print("=" * 70)
    
    print("\nLoading MW5 commands...")
    commands = load_mw5_commands()
    print(f"Loaded {len(commands)} commands")
    
    analyzers = {}
    
    # Инициализация доступных движков
    if HAS_NAVEC:
        try:
            print("\nInitializing Navec service...")
            navec_svc = NavecEmbeddingService()
            analyzers["Navec"] = NavecCommandAnalyzer(navec_svc, commands)
        except Exception as e:
            print(f"  Failed: {e}")
    
    if HAS_GENSIM:
        try:
            print("\nInitializing Gensim service...")
            gensim_svc = GensimEmbeddingService()
            analyzers["Gensim"] = NavecCommandAnalyzer(gensim_svc, commands)  # type: ignore
        except Exception as e:
            print(f"  Failed: {e}")
    
    if HAS_SENTENCE_TRANSFORMERS:
        try:
            print("\nInitializing Sentence-transformers service...")
            st_svc = EmbeddingService()
            analyzers["ST"] = SentenceTransformerAnalyzer(st_svc, commands)
        except Exception as e:
            print(f"  Failed: {e}")
    
    if not analyzers:
        print("\nNo embedding services available!")
        return
    
    # Тестирование
    print("\n" + "=" * 70)
    print("РЕЗУЛЬТАТЫ ТЕСТИРОВАНИЯ")
    print("=" * 70)
    
    results = {name: {"tp": 0, "fp": 0, "fn": 0} for name in analyzers}
    
    for text, expected_commands in TEST_CASES:
        print(f"\n'{text}' (expected: {expected_commands})")
        
        for name, analyzer in analyzers.items():
            result = analyzer.analyze(text)
            cmds = [c.command_name for c in result]
            
            if expected_commands:
                if expected_commands[0] in cmds:
                    results[name]["tp"] += 1
                    status = "✓ TP"
                else:
                    results[name]["fn"] += 1
                    status = "✗ FN"
            else:
                if cmds:
                    results[name]["fp"] += 1
                    status = "✗ FP"
                else:
                    status = "✓ TN"
            
            sim_str = f"(sim={result[0].similarity:.3f})" if result else ""
            print(f"  {name:8s}: {status} {cmds} {sim_str}")
    
    # Сводка
    print("\n" + "=" * 70)
    print("СВОДКА")
    print("=" * 70)
    
    for name, r in results.items():
        tp, fp, fn = r["tp"], r["fp"], r["fn"]
        precision = tp / (tp + fp) if (tp + fp) > 0 else 0.0
        recall = tp / (tp + fn) if (tp + fn) > 0 else 0.0
        f1 = 2 * precision * recall / (precision + recall) if (precision + recall) > 0 else 0.0
        
        print(f"\n{name}:")
        print(f"  TP={tp}, FP={fp}, FN={fn}")
        print(f"  Precision={precision:.2%}, Recall={recall:.2%}, F1={f1:.2%}")


if __name__ == "__main__":
    run_quick_comparison()
