"""Phrase-based command analyzer using n-grams and embeddings."""
from dataclasses import dataclass
from typing import List, Dict, Tuple, Optional
import logging
import threading
import re
import numpy as np

from src.domain.entities.command import CommandSchema, RecognizedCommand
from src.infrastructure.embeddings.embedding_service import EmbeddingService
from src.infrastructure.command.phonetic_matcher import PhoneticMatcher

logger = logging.getLogger(__name__)


@dataclass
class MatchCandidate:
    """Кандидат на совпадение команды.
    
    Attributes:
        schema: Схема команды.
        phrase: Сопоставленная фраза из входного текста.
        start_idx: Начальный индекс слова в исходном списке.
        end_idx: Конечный индекс слова (не включительно).
        similarity: Значение семантической близости.
    """
    schema: CommandSchema
    phrase: str
    start_idx: int
    end_idx: int
    similarity: float


class PhraseCommandAnalyzer:
    """Анализатор команд на основе фразовых вариаций и n-грамм.
    
    Использует эмбеддинги для семантического сопоставления n-грамм входного текста
    с фразовыми вариациями команд. Поддерживает:
    - Генерацию n-грамм разной длины (от 1 до max_ngram_length слов)
    - Разрешение перекрытий на основе приоритета и confidence
    - Фильтрацию по негативному контексту
    """
    
    DEFAULT_SIMILARITY_THRESHOLDS = [0.92, 0.85, 0.75]  # 1-gram, 2-gram, 3+
    DEFAULT_MAX_NGRAM = 4
    
    def __init__(
        self,
        embedding_service: EmbeddingService,
        schemas: List[CommandSchema],
        similarity_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = DEFAULT_MAX_NGRAM,
        phonetic_matcher: Optional[PhoneticMatcher] = None,
    ):
        """Инициализация анализатора.

        Args:
            embedding_service: Сервис эмбеддингов.
            schemas: Список схем команд для распознавания.
            similarity_thresholds: Пороги по длине n-граммы [1-слово, 2-слова, 3+].
                Индекс 0 — для одиночных слов, 1 — для двух слов, 2 — для 3 и более.
            max_ngram_length: Максимальная длина n-граммы в словах.
            phonetic_matcher: Опциональный фонетический сопоставитель для коррекции
                типичных ошибок STT (например, "а такую" → "атакую").
        """
        self._embedding_service = embedding_service
        self._schemas = schemas
        self._similarity_thresholds = list(
            similarity_thresholds or self.DEFAULT_SIMILARITY_THRESHOLDS
        )
        self._max_ngram_length = max_ngram_length
        self._phonetic_matcher = phonetic_matcher
        self._phrase_embeddings: Dict[str, Tuple[np.ndarray, CommandSchema]] = {}
        self._lock = threading.RLock()

        self._precompute_phrase_embeddings()

        logger.info(
            f"PhraseCommandAnalyzer initialized with {len(schemas)} commands, "
            f"similarity_thresholds={self._similarity_thresholds}, max_ngram={max_ngram_length}, "
            f"phonetic_matcher={phonetic_matcher is not None}"
        )
    
    def _precompute_phrase_embeddings(self) -> None:
        """Предварительно вычислить эмбеддинги всех фразовых вариаций."""
        all_phrases: List[Tuple[str, CommandSchema]] = []
        
        for schema in self._schemas:
            for phrase in schema.phrase_variations:
                all_phrases.append((phrase.lower(), schema))
        
        if not all_phrases:
            logger.warning("No phrase variations found in schemas")
            return
        
        phrases_only = [p for p, _ in all_phrases]
        logger.info(f"Precomputing embeddings for {len(phrases_only)} phrases")
        
        embeddings = self._embedding_service.get_embeddings_batch(phrases_only)
        
        with self._lock:
            for (phrase, schema), embedding in zip(all_phrases, embeddings):
                self._phrase_embeddings[phrase] = (embedding, schema)
        
        logger.info(f"Precomputed {len(self._phrase_embeddings)} phrase embeddings")
    
    def analyze(self, words: List[str]) -> List[RecognizedCommand]:
        """Проанализировать список слов и извлечь команды.
        
        Совместимо с протоколом CommandAnalyzer.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Список распознанных команд.
        """
        if not words:
            return []
        
        # Объединяем слова в текст для анализа
        text = " ".join(words)
        return self.analyze_text(text)
    
    def analyze_text(self, text: str) -> List[RecognizedCommand]:
        """Проанализировать текст и извлечь команды.

        Перед анализом эмбеддингами применяется фонетическая коррекция,
        если задан phonetic_matcher (например, "а такую" → "атакую").

        Args:
            text: Входной текст для анализа.

        Returns:
            Список распознанных команд.
        """
        if not text or not text.strip():
            return []

        # Фонетическая коррекция типичных ошибок STT
        if self._phonetic_matcher:
            match = self._phonetic_matcher.match(text)
            if match and match.method != "exact":
                logger.info(
                    "Phonetic correction: '%s' → '%s' (method=%s, similarity=%.2f)",
                    text.strip(),
                    match.matched_phrase,
                    match.method,
                    match.similarity,
                )
                text = match.matched_phrase

        # 1. Токенизация
        words = self._tokenize(text)
        
        if not words:
            return []
        
        # 2. Генерация n-грамм
        ngrams = self._generate_ngrams(words)
        
        if not ngrams:
            return []
        
        # 3. Поиск кандидатов
        candidates = self._find_candidates(ngrams)
        
        if not candidates:
            return []
        
        logger.debug(f"Found {len(candidates)} candidates before overlap resolution")
        
        # 4. Разрешение перекрытий
        non_overlapping = self._resolve_overlaps(candidates)
        
        logger.debug(f"After overlap resolution: {len(non_overlapping)} candidates")
        
        # 5. Фильтрация по негативному контексту
        result = self._apply_negative_filter(non_overlapping, text)
        
        for cmd in result:
            logger.info(
                f"Recognized command: {cmd.schema.name}, "
                f"phrase: {cmd.matched_words}, "
                f"confidence: {cmd.confidence:.3f}"
            )
        
        return result
    
    def _tokenize(self, text: str) -> List[str]:
        """Токенизировать текст в список слов.
        
        Args:
            text: Входной текст.
        
        Returns:
            Список слов в нижнем регистре.
        """
        # Приводим к нижнему регистру и разбиваем по пробелам/знакам препинания
        text_lower = text.lower()
        # Удаляем знаки препинания, оставляем только буквы, цифры и пробелы
        cleaned = re.sub(r'[^\w\s]', ' ', text_lower)
        # Разбиваем по пробелам и фильтруем пустые
        words = [w for w in cleaned.split() if w]
        return words
    
    def _generate_ngrams(
        self, 
        words: List[str]
    ) -> List[Tuple[str, int, int]]:
        """Сгенерировать n-граммы из списка слов.
        
        Args:
            words: Список слов.
        
        Returns:
            Список кортежей (phrase, start_idx, end_idx).
        """
        ngrams: List[Tuple[str, int, int]] = []
        num_words = len(words)
        
        # Генерируем n-граммы от 1 до max_ngram_length
        for n in range(1, min(num_words + 1, self._max_ngram_length + 1)):
            for i in range(num_words - n + 1):
                phrase = " ".join(words[i:i + n])
                ngrams.append((phrase, i, i + n))
        
        return ngrams
    
    def _get_threshold_for_ngram(self, ngram_length: int) -> float:
        """Порог семантической близости для данной длины n-граммы.
        
        Args:
            ngram_length: Количество слов в n-грамме (1, 2, 3, ...).
        
        Returns:
            Порог: индекс 0 — 1 слово, 1 — 2 слова, 2 и далее — 3+ слов.
        """
        idx = min(ngram_length - 1, len(self._similarity_thresholds) - 1)
        return self._similarity_thresholds[max(0, idx)]
    
    def _find_candidates(
        self, 
        ngrams: List[Tuple[str, int, int]]
    ) -> List[MatchCandidate]:
        """Найти кандидатов среди n-грамм.
        
        Args:
            ngrams: Список n-грамм с позициями.
        
        Returns:
            Список кандидатов, превысивших порог similarity.
        """
        candidates: List[MatchCandidate] = []
        
        # Получаем эмбеддинги для всех n-грамм за один батч
        phrases_only = [phrase for phrase, _, _ in ngrams]
        ngram_embeddings = self._embedding_service.get_embeddings_batch(phrases_only)
        
        with self._lock:
            phrase_embeddings_copy = dict(self._phrase_embeddings)
        
        # Сравниваем каждую n-грамму с каждой фразовой вариацией
        for (ngram_phrase, start, end), ngram_emb in zip(ngrams, ngram_embeddings):
            ngram_length = end - start
            threshold = self._get_threshold_for_ngram(ngram_length)
            for ref_phrase, (ref_emb, schema) in phrase_embeddings_copy.items():
                similarity = self._embedding_service.compute_similarity(
                    ngram_emb, ref_emb
                )
                
                if similarity >= threshold:
                    candidates.append(MatchCandidate(
                        schema=schema,
                        phrase=ngram_phrase,
                        start_idx=start,
                        end_idx=end,
                        similarity=similarity
                    ))
        
        return candidates
    
    def _resolve_overlaps(
        self, 
        candidates: List[MatchCandidate]
    ) -> List[MatchCandidate]:
        """Разрешить перекрытия между кандидатами.
        
        Оставляет неперекрывающиеся совпадения, отдавая приоритет:
        1. Более высокому priority команды
        2. Более высокому similarity
        3. Более длинной фразе (больше слов = точнее)
        
        Args:
            candidates: Список всех кандидатов.
        
        Returns:
            Список неперекрывающихся кандидатов.
        """
        if not candidates:
            return []
        
        # Сортируем по: priority DESC, similarity DESC, длина фразы DESC
        sorted_candidates = sorted(
            candidates,
            key=lambda c: (
                c.schema.priority,
                c.similarity,
                c.end_idx - c.start_idx
            ),
            reverse=True
        )
        
        result: List[MatchCandidate] = []
        used_positions: set = set()
        
        for candidate in sorted_candidates:
            positions = set(range(candidate.start_idx, candidate.end_idx))
            
            # Проверяем, не пересекается ли с уже использованными позициями
            if not positions & used_positions:
                result.append(candidate)
                used_positions.update(positions)
        
        # Сортируем результат по позиции во входном тексте
        result.sort(key=lambda c: c.start_idx)
        
        return result
    
    def _apply_negative_filter(
        self,
        candidates: List[MatchCandidate],
        full_text: str
    ) -> List[RecognizedCommand]:
        """Применить фильтр негативного контекста.
        
        Отфильтровывает команды, если в полном тексте присутствуют
        слова/фразы из negative_context команды.
        
        Args:
            candidates: Кандидаты после разрешения перекрытий.
            full_text: Полный входной текст.
        
        Returns:
            Список распознанных команд.
        """
        result: List[RecognizedCommand] = []
        text_lower = full_text.lower()
        
        for candidate in candidates:
            # Проверяем негативный контекст
            has_negative = False
            for neg in candidate.schema.negative_context:
                if neg in text_lower:
                    has_negative = True
                    logger.debug(
                        f"Command {candidate.schema.name} filtered by negative context: '{neg}'"
                    )
                    break
            
            if not has_negative:
                result.append(RecognizedCommand(
                    schema=candidate.schema,
                    matched_words=[candidate.phrase],
                    confidence=max(0.0, min(1.0, candidate.similarity))
                ))
        
        return result
    
    @property
    def similarity_thresholds(self) -> List[float]:
        """Пороги семантической близости по длине n-граммы [1-слово, 2-слова, 3+]."""
        return list(self._similarity_thresholds)
    
    @similarity_thresholds.setter
    def similarity_thresholds(self, value: List[float]) -> None:
        """Установить пороги по длине n-граммы."""
        if not value or not all(0.0 <= v <= 1.0 for v in value):
            raise ValueError("Similarity thresholds must be non-empty list of values in [0.0, 1.0]")
        self._similarity_thresholds = list(value)
        logger.info(f"Similarity thresholds updated to {self._similarity_thresholds}")
    
    @property
    def max_ngram_length(self) -> int:
        """Получить максимальную длину n-граммы."""
        return self._max_ngram_length
    
    @max_ngram_length.setter
    def max_ngram_length(self, value: int) -> None:
        """Установить максимальную длину n-граммы."""
        if value < 1:
            raise ValueError("Max n-gram length must be at least 1")
        self._max_ngram_length = value
        logger.info(f"Max n-gram length updated to {value}")
    
    @property
    def schemas(self) -> List[CommandSchema]:
        """Получить список схем команд."""
        return self._schemas
