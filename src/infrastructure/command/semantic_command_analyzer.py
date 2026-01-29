"""Semantic command analyzer using embeddings for matching."""
from typing import List, Dict, Tuple, Optional
import logging
import threading
import numpy as np

from src.domain.entities.command import CommandSchema, RecognizedCommand
from src.infrastructure.embeddings.embedding_service import EmbeddingService

logger = logging.getLogger(__name__)


class SemanticCommandAnalyzer:
    """Анализатор команд на основе семантической близости фраз.
    
    Сопоставляет объединённый текст (из списка слов) с фразовыми вариациями
    команд через эмбеддинги. Поддерживает распознавание нескольких команд.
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
        self._phrase_embeddings: Dict[str, Tuple[np.ndarray, CommandSchema, int]] = {}
        self._lock = threading.RLock()
        
        self._precompute_phrase_embeddings()
        
        logger.info(
            f"SemanticCommandAnalyzer initialized with {len(schemas)} commands, "
            f"threshold={threshold}"
        )
    
    def _precompute_phrase_embeddings(self) -> None:
        """Предварительно вычислить эмбеддинги всех фразовых вариаций."""
        all_phrases: List[Tuple[str, CommandSchema, int]] = []
        
        for schema in self._schemas:
            for var_idx, phrase in enumerate(schema.phrase_variations):
                all_phrases.append((phrase.lower(), schema, var_idx))
        
        if not all_phrases:
            logger.warning("No phrase variations found in schemas")
            return
        
        phrases_only = [p for p, _, _ in all_phrases]
        unique_phrases = list(dict.fromkeys(phrases_only))
        embeddings = self._embedding_service.get_embeddings_batch(unique_phrases)
        phrase_to_emb = dict(zip(unique_phrases, embeddings))
        
        with self._lock:
            for phrase, schema, var_idx in all_phrases:
                self._phrase_embeddings[phrase] = (
                    phrase_to_emb[phrase].copy(),
                    schema,
                    var_idx
                )
        logger.info(f"Precomputed {len(self._phrase_embeddings)} phrase embeddings")
    
    def analyze(self, words: List[str]) -> List[RecognizedCommand]:
        """Проанализировать список слов и извлечь команды.
        
        Объединяет слова в текст и сопоставляет с фразовыми вариациями
        команд. При превышении порога семантической близости команда
        считается распознанной.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Список распознанных команд.
        """
        if not words:
            return []
        
        remaining_words = [w.lower().strip() for w in words if w.strip()]
        if not remaining_words:
            return []
        
        text = " ".join(remaining_words)
        text_embedding = self._embedding_service.get_embedding(text)
        
        recognized_commands: List[RecognizedCommand] = []
        best_per_schema: Dict[str, Tuple[float, str, int]] = {}
        
        with self._lock:
            phrase_embeddings_copy = dict(self._phrase_embeddings)
        
        for phrase, (phrase_emb, schema, var_idx) in phrase_embeddings_copy.items():
            similarity = self._embedding_service.compute_similarity(
                text_embedding, phrase_emb
            )
            clamped = max(0.0, min(1.0, similarity))
            
            if clamped >= self._threshold:
                key = schema.name
                if key not in best_per_schema or clamped > best_per_schema[key][0]:
                    best_per_schema[key] = (clamped, phrase, var_idx)
        
        for schema in self._schemas:
            if schema.name in best_per_schema:
                conf, matched_phrase, var_idx = best_per_schema[schema.name]
                recognized_commands.append(RecognizedCommand(
                    schema=schema,
                    matched_words=[matched_phrase],
                    confidence=conf,
                    matched_variation_index=var_idx
                ))
                logger.info(
                    f"Recognized command: {schema.name}, "
                    f"matched phrase: {matched_phrase}, confidence: {conf:.3f}"
                )
        
        return recognized_commands
    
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
