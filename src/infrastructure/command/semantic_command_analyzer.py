"""Semantic command analyzer using embeddings for matching."""
from typing import List, Dict, Tuple, Optional
import logging
import threading
import numpy as np

from src.domain.entities.command import CommandSchema, RecognizedCommand
from src.infrastructure.embeddings.embedding_service import EmbeddingService

logger = logging.getLogger(__name__)


class SemanticCommandAnalyzer:
    """Анализатор команд на основе семантической близости.
    
    Использует эмбеддинги для сопоставления входных слов с ключевыми
    словами команд. Поддерживает последовательное распознавание
    нескольких команд во входном потоке.
    """
    
    DEFAULT_THRESHOLD = 0.7
    
    def __init__(
        self,
        embedding_service: EmbeddingService,
        schemas: List[CommandSchema],
        threshold: float = DEFAULT_THRESHOLD
    ):
        """Инициализация анализатора.
        
        Args:
            embedding_service: Сервис эмбеддингов.
            schemas: Список схем команд для распознавания.
            threshold: Порог семантической близости (0.0 - 1.0).
        """
        self._embedding_service = embedding_service
        self._schemas = schemas
        self._threshold = threshold
        self._keyword_embeddings: Dict[str, np.ndarray] = {}
        self._keyword_lock = threading.RLock()
        
        self._precompute_keyword_embeddings()
        
        logger.info(
            f"SemanticCommandAnalyzer initialized with {len(schemas)} commands, "
            f"threshold={threshold}"
        )
    
    def _precompute_keyword_embeddings(self) -> None:
        """Предварительно вычислить эмбеддинги всех ключевых слов."""
        all_keywords: List[str] = []
        
        for schema in self._schemas:
            for variation in schema.keyword_variations:
                all_keywords.extend(variation)
        
        # Убираем дубликаты
        unique_keywords = list(set(all_keywords))
        
        if unique_keywords:
            logger.info(f"Precomputing embeddings for {len(unique_keywords)} keywords")
            embeddings = self._embedding_service.get_embeddings_batch(unique_keywords)
            with self._keyword_lock:
                for keyword, embedding in zip(unique_keywords, embeddings):
                    self._keyword_embeddings[keyword.lower()] = embedding
            logger.info(f"Precomputed {len(self._keyword_embeddings)} keyword embeddings")
    
    def analyze(self, words: List[str]) -> List[RecognizedCommand]:
        """Проанализировать список слов и извлечь команды.
        
        Последовательно проверяет слова и сопоставляет их с эталонными
        ключевыми словами команд. При превышении порога семантической
        близости команда считается распознанной, сопоставленные слова
        исключаются из дальнейшего анализа.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Список распознанных команд.
        """
        if not words:
            return []
        
        # Нормализуем входные слова
        remaining_words = [w.lower().strip() for w in words if w.strip()]
        
        if not remaining_words:
            return []
        
        # Получаем эмбеддинги входных слов
        word_embeddings = self._embedding_service.get_embeddings_batch(remaining_words)
        word_to_embedding = {
            word: emb for word, emb in zip(remaining_words, word_embeddings)
        }
        
        recognized_commands: List[RecognizedCommand] = []
        used_word_indices: set = set()
        
        # Проверяем каждую схему команды
        for schema in self._schemas:
            match_result = self._try_match_command(
                schema,
                remaining_words,
                word_to_embedding,
                used_word_indices
            )
            
            if match_result:
                recognized_command, matched_indices = match_result
                recognized_commands.append(recognized_command)
                used_word_indices.update(matched_indices)
                
                logger.info(
                    f"Recognized command: {schema.name}, "
                    f"matched words: {recognized_command.matched_words}, "
                    f"confidence: {recognized_command.confidence:.3f}"
                )
        
        return recognized_commands
    
    def _try_match_command(
        self,
        schema: CommandSchema,
        words: List[str],
        word_embeddings: Dict[str, np.ndarray],
        used_indices: set
    ) -> Optional[Tuple[RecognizedCommand, set]]:
        """Попытаться сопоставить схему команды с входными словами.
        
        Args:
            schema: Схема команды.
            words: Список входных слов.
            word_embeddings: Эмбеддинги входных слов.
            used_indices: Индексы уже использованных слов.
        
        Returns:
            Кортеж (RecognizedCommand, set использованных индексов) или None.
        """
        best_match: Optional[Tuple[RecognizedCommand, set]] = None
        best_confidence = 0.0
        
        # Проверяем каждую вариацию ключевых слов
        for var_idx, variation in enumerate(schema.keyword_variations):
            match_result = self._try_match_variation(
                variation,
                words,
                word_embeddings,
                used_indices
            )
            
            if match_result:
                matched_words, matched_indices, avg_confidence = match_result
                
                # Ограничиваем confidence диапазоном [0.0, 1.0]
                # (косинусное сходство может быть от -1.0 до 1.0)
                clamped_confidence = max(0.0, min(1.0, avg_confidence))
                
                if clamped_confidence > best_confidence:
                    best_confidence = clamped_confidence
                    best_match = (
                        RecognizedCommand(
                            schema=schema,
                            matched_words=matched_words,
                            confidence=clamped_confidence,
                            matched_variation_index=var_idx
                        ),
                        matched_indices
                    )
        
        return best_match
    
    def _try_match_variation(
        self,
        keywords: List[str],
        words: List[str],
        word_embeddings: Dict[str, np.ndarray],
        used_indices: set
    ) -> Optional[Tuple[List[str], set, float]]:
        """Попытаться сопоставить вариацию ключевых слов.
        
        Args:
            keywords: Список ключевых слов вариации.
            words: Входные слова.
            word_embeddings: Эмбеддинги входных слов.
            used_indices: Уже использованные индексы.
        
        Returns:
            Кортеж (matched_words, matched_indices, avg_confidence) или None.
        """
        matched_words: List[str] = []
        matched_indices: set = set()
        total_similarity = 0.0
        
        # Для каждого ключевого слова ищем лучшее совпадение
        for keyword in keywords:
            keyword_lower = keyword.lower()
            with self._keyword_lock:
                keyword_embedding = self._keyword_embeddings.get(keyword_lower)
                if keyword_embedding is None:
                    keyword_embedding = self._embedding_service.get_embedding(
                        keyword_lower
                    )
                    self._keyword_embeddings[keyword_lower] = keyword_embedding
                else:
                    keyword_embedding = keyword_embedding.copy()
            
            best_word_idx = -1
            best_word = None
            best_similarity = 0.0
            
            # Ищем лучшее совпадение среди неиспользованных слов
            for idx, word in enumerate(words):
                if idx in used_indices or idx in matched_indices:
                    continue
                
                word_embedding = word_embeddings.get(word)
                if word_embedding is None:
                    continue
                
                similarity = self._embedding_service.compute_similarity(
                    keyword_embedding,
                    word_embedding
                )
                
                if similarity > best_similarity:
                    best_similarity = similarity
                    best_word = word
                    best_word_idx = idx
            
            # Проверяем порог
            if best_similarity >= self._threshold and best_word is not None:
                matched_words.append(best_word)
                matched_indices.add(best_word_idx)
                total_similarity += best_similarity
            else:
                # Если хотя бы одно ключевое слово не сопоставлено,
                # вариация не подходит
                return None
        
        # Все ключевые слова сопоставлены
        avg_confidence = total_similarity / len(keywords) if keywords else 0.0
        return matched_words, matched_indices, avg_confidence
    
    @property
    def threshold(self) -> float:
        """Получить порог семантической близости."""
        return self._threshold
    
    @threshold.setter
    def threshold(self, value: float) -> None:
        """Установить порог семантической близости."""
        if not 0.0 <= value <= 1.0:
            raise ValueError("Threshold must be between 0.0 and 1.0")
        self._threshold = value
        logger.info(f"Similarity threshold updated to {value}")
    
    @property
    def schemas(self) -> List[CommandSchema]:
        """Получить список схем команд."""
        return self._schemas
