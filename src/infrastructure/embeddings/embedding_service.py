"""Embedding service for semantic similarity computation."""
from typing import List, Dict, Optional
import logging
import numpy as np

logger = logging.getLogger(__name__)


class EmbeddingService:
    """Сервис для вычисления эмбеддингов и семантической близости.
    
    Использует sentence-transformers для генерации эмбеддингов текста.
    Поддерживает кэширование эмбеддингов для повышения производительности.
    """
    
    DEFAULT_MODEL = "paraphrase-multilingual-MiniLM-L12-v2"
    
    def __init__(
        self,
        model_name: str = DEFAULT_MODEL,
        cache_embeddings: bool = True
    ):
        """Инициализация сервиса эмбеддингов.
        
        Args:
            model_name: Название модели sentence-transformers.
            cache_embeddings: Кэшировать ли вычисленные эмбеддинги.
        """
        self._model_name = model_name
        self._cache_embeddings = cache_embeddings
        self._model = None
        self._cache: Dict[str, np.ndarray] = {}
        
        logger.info(f"EmbeddingService initialized with model: {model_name}")
    
    def _load_model(self):
        """Ленивая загрузка модели."""
        if self._model is None:
            try:
                from sentence_transformers import SentenceTransformer
                logger.info(f"Loading sentence-transformers model: {self._model_name}")
                self._model = SentenceTransformer(self._model_name)
                logger.info(f"Model loaded successfully: {self._model_name}")
            except ImportError as e:
                logger.error(
                    "sentence-transformers not installed. "
                    "Install with: pip install sentence-transformers"
                )
                raise RuntimeError(
                    "sentence-transformers not installed. "
                    "Install with: pip install sentence-transformers"
                ) from e
            except Exception as e:
                logger.error(f"Failed to load model {self._model_name}: {e}")
                raise
    
    def get_embedding(self, text: str) -> np.ndarray:
        """Получить эмбеддинг для текста.
        
        Args:
            text: Входной текст.
        
        Returns:
            Вектор эмбеддинга (numpy array).
        """
        # Нормализуем текст
        text = text.lower().strip()
        
        # Проверяем кэш
        if self._cache_embeddings and text in self._cache:
            return self._cache[text]
        
        # Загружаем модель при необходимости
        self._load_model()
        
        # Вычисляем эмбеддинг
        embedding = self._model.encode(text, convert_to_numpy=True)
        
        # Кэшируем результат
        if self._cache_embeddings:
            self._cache[text] = embedding
        
        return embedding
    
    def get_embeddings_batch(self, texts: List[str]) -> List[np.ndarray]:
        """Получить эмбеддинги для списка текстов.
        
        Более эффективно для обработки нескольких текстов.
        
        Args:
            texts: Список текстов.
        
        Returns:
            Список векторов эмбеддингов.
        """
        if not texts:
            return []
        
        # Нормализуем тексты
        normalized = [t.lower().strip() for t in texts]
        
        # Разделяем на кэшированные и новые
        cached_results: Dict[int, np.ndarray] = {}
        texts_to_encode: List[str] = []
        indices_to_encode: List[int] = []
        
        for i, text in enumerate(normalized):
            if self._cache_embeddings and text in self._cache:
                cached_results[i] = self._cache[text]
            else:
                texts_to_encode.append(text)
                indices_to_encode.append(i)
        
        # Кодируем новые тексты
        if texts_to_encode:
            self._load_model()
            new_embeddings = self._model.encode(texts_to_encode, convert_to_numpy=True)
            
            # Обновляем кэш и результаты
            for idx, text, emb in zip(indices_to_encode, texts_to_encode, new_embeddings):
                if self._cache_embeddings:
                    self._cache[text] = emb
                cached_results[idx] = emb
        
        # Собираем результат в правильном порядке
        return [cached_results[i] for i in range(len(texts))]
    
    def compute_similarity(
        self,
        embedding1: np.ndarray,
        embedding2: np.ndarray
    ) -> float:
        """Вычислить косинусное сходство между двумя эмбеддингами.
        
        Args:
            embedding1: Первый вектор эмбеддинга.
            embedding2: Второй вектор эмбеддинга.
        
        Returns:
            Значение косинусного сходства от -1.0 до 1.0.
        """
        # Нормализуем векторы
        norm1 = np.linalg.norm(embedding1)
        norm2 = np.linalg.norm(embedding2)
        
        if norm1 == 0 or norm2 == 0:
            return 0.0
        
        # Косинусное сходство
        similarity = np.dot(embedding1, embedding2) / (norm1 * norm2)
        return float(similarity)
    
    def compute_text_similarity(self, text1: str, text2: str) -> float:
        """Вычислить семантическое сходство между двумя текстами.
        
        Args:
            text1: Первый текст.
            text2: Второй текст.
        
        Returns:
            Значение сходства от -1.0 до 1.0.
        """
        emb1 = self.get_embedding(text1)
        emb2 = self.get_embedding(text2)
        return self.compute_similarity(emb1, emb2)
    
    def precompute_embeddings(self, texts: List[str]) -> None:
        """Предварительно вычислить и закэшировать эмбеддинги.
        
        Полезно для инициализации эталонных слов команд.
        
        Args:
            texts: Список текстов для предвычисления.
        """
        if not self._cache_embeddings:
            logger.warning("Cache is disabled, precompute will have no effect")
            return
        
        logger.info(f"Precomputing embeddings for {len(texts)} texts")
        self.get_embeddings_batch(texts)
        logger.info(f"Precomputed {len(texts)} embeddings, cache size: {len(self._cache)}")
    
    def clear_cache(self) -> None:
        """Очистить кэш эмбеддингов."""
        self._cache.clear()
        logger.debug("Embedding cache cleared")
    
    @property
    def cache_size(self) -> int:
        """Получить размер кэша."""
        return len(self._cache)
    
    @property
    def model_name(self) -> str:
        """Получить название модели."""
        return self._model_name
