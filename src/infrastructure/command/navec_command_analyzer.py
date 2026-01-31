"""Command analyzer using Navec word-level embeddings and n-grams."""
from dataclasses import dataclass
from typing import List, Dict, Tuple, Optional
import logging
import re
import numpy as np

from src.domain.entities.command import CommandSchema, RecognizedCommand
from src.infrastructure.embeddings.navec_embedding_service import NavecEmbeddingService
from src.infrastructure.command.phonetic_matcher import PhoneticMatcher

logger = logging.getLogger(__name__)


@dataclass
class MatchCandidate:
    """Кандидат на совпадение команды."""

    schema: CommandSchema
    phrase: str
    start_idx: int
    end_idx: int
    similarity: float


class NavecCommandAnalyzer:
    """Анализатор команд на основе Navec word-level эмбеддингов и n-грамм.

    Использует mean pooling для фраз, n-граммы, разрешение перекрытий и
    фильтр по негативному контексту. Совместим с протоколом CommandAnalyzer.
    Поддерживает PhoneticMatcher для коррекции типичных ошибок STT.
    """

    DEFAULT_SIMILARITY_THRESHOLDS = [0.85, 0.80, 0.75]  # 1-gram, 2-gram, 3+
    DEFAULT_MAX_NGRAM = 4

    def __init__(
        self,
        embedding_service: NavecEmbeddingService,
        schemas: List[CommandSchema],
        similarity_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = DEFAULT_MAX_NGRAM,
        phonetic_matcher: Optional[PhoneticMatcher] = None,
    ):
        """Инициализация.

        Args:
            embedding_service: Сервис Navec эмбеддингов.
            schemas: Список схем команд для распознавания.
            similarity_thresholds: Пороги по длине n-граммы [1-слово, 2-слова, 3+].
            max_ngram_length: Максимальная длина n-граммы в словах.
            phonetic_matcher: Опциональный фонетический сопоставитель для коррекции STT.
        """
        self._embedding_service = embedding_service
        self._schemas = schemas
        self._similarity_thresholds = list(
            similarity_thresholds or self.DEFAULT_SIMILARITY_THRESHOLDS
        )
        self._max_ngram_length = max_ngram_length
        self._phonetic_matcher = phonetic_matcher
        self._phrase_embeddings: Dict[str, Tuple[np.ndarray, CommandSchema]] = {}

        self._precompute_phrase_embeddings()

        logger.info(
            "NavecCommandAnalyzer initialized with %d commands, "
            "similarity_thresholds=%s, max_ngram=%d, phonetic_matcher=%s",
            len(schemas),
            self._similarity_thresholds,
            max_ngram_length,
            phonetic_matcher is not None,
        )

    def _precompute_phrase_embeddings(self) -> None:
        """Предвычислить эмбеддинги всех фразовых вариаций."""
        all_phrases: List[Tuple[str, CommandSchema]] = []
        for schema in self._schemas:
            for phrase in schema.phrase_variations:
                all_phrases.append((phrase.lower(), schema))

        if not all_phrases:
            logger.warning("No phrase variations found in schemas")
            return

        phrases_only = [p for p, _ in all_phrases]
        logger.info("Precomputing Navec embeddings for %d phrases", len(phrases_only))

        embeddings = self._embedding_service.get_embeddings_batch(phrases_only)
        for (phrase, schema), embedding in zip(all_phrases, embeddings):
            self._phrase_embeddings[phrase] = (embedding, schema)

        logger.info("Precomputed %d phrase embeddings", len(self._phrase_embeddings))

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
        text = " ".join(words)
        return self.analyze_text(text)

    def analyze_text(self, text: str) -> List[RecognizedCommand]:
        """Проанализировать текст и извлечь команды.

        Перед анализом применяется фонетическая коррекция, если задан phonetic_matcher.

        Args:
            text: Входной текст.

        Returns:
            Список распознанных команд.
        """
        if not text or not text.strip():
            return []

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

        words = self._tokenize(text)
        if not words:
            return []

        ngrams = self._generate_ngrams(words)
        if not ngrams:
            return []

        candidates = self._find_candidates(ngrams)
        if not candidates:
            return []

        logger.debug("Found %d candidates before overlap resolution", len(candidates))
        non_overlapping = self._resolve_overlaps(candidates)
        logger.debug("After overlap resolution: %d candidates", len(non_overlapping))
        result = self._apply_negative_filter(non_overlapping, text)

        for cmd in result:
            logger.info(
                "Recognized command: %s, phrase: %s, confidence: %.3f",
                cmd.schema.name,
                cmd.matched_words,
                cmd.confidence,
            )

        return result

    def _tokenize(self, text: str) -> List[str]:
        """Токенизировать текст в список слов."""
        text_lower = text.lower()
        cleaned = re.sub(r"[^\w\s]", " ", text_lower)
        return [w for w in cleaned.split() if w]

    def _generate_ngrams(
        self, words: List[str]
    ) -> List[Tuple[str, int, int]]:
        """Сгенерировать n-граммы. Возвращает список (phrase, start_idx, end_idx)."""
        ngrams: List[Tuple[str, int, int]] = []
        num_words = len(words)
        for n in range(1, min(num_words + 1, self._max_ngram_length + 1)):
            for i in range(num_words - n + 1):
                phrase = " ".join(words[i : i + n])
                ngrams.append((phrase, i, i + n))
        return ngrams

    def _get_threshold_for_ngram(self, ngram_length: int) -> float:
        """Порог семантической близости для данной длины n-граммы."""
        idx = min(ngram_length - 1, len(self._similarity_thresholds) - 1)
        return self._similarity_thresholds[max(0, idx)]

    def _find_candidates(
        self, ngrams: List[Tuple[str, int, int]]
    ) -> List[MatchCandidate]:
        """Найти кандидатов среди n-грамм."""
        candidates: List[MatchCandidate] = []
        phrases_only = [phrase for phrase, _, _ in ngrams]
        ngram_embeddings = self._embedding_service.get_embeddings_batch(phrases_only)

        for (ngram_phrase, start, end), ngram_emb in zip(ngrams, ngram_embeddings):
            ngram_length = end - start
            threshold = self._get_threshold_for_ngram(ngram_length)
            for ref_phrase, (ref_emb, schema) in self._phrase_embeddings.items():
                similarity = self._embedding_service.compute_similarity(
                    ngram_emb, ref_emb
                )
                if similarity >= threshold:
                    candidates.append(
                        MatchCandidate(
                            schema=schema,
                            phrase=ngram_phrase,
                            start_idx=start,
                            end_idx=end,
                            similarity=similarity,
                        )
                    )

        return candidates

    def _resolve_overlaps(
        self, candidates: List[MatchCandidate]
    ) -> List[MatchCandidate]:
        """Разрешить перекрытия: приоритет — priority, similarity, длина фразы."""
        if not candidates:
            return []

        sorted_candidates = sorted(
            candidates,
            key=lambda c: (
                c.schema.priority,
                c.similarity,
                c.end_idx - c.start_idx,
            ),
            reverse=True,
        )

        result: List[MatchCandidate] = []
        used_positions: set = set()

        for candidate in sorted_candidates:
            positions = set(range(candidate.start_idx, candidate.end_idx))
            if not positions & used_positions:
                result.append(candidate)
                used_positions.update(positions)

        result.sort(key=lambda c: c.start_idx)
        return result

    def _apply_negative_filter(
        self,
        candidates: List[MatchCandidate],
        full_text: str,
    ) -> List[RecognizedCommand]:
        """Применить фильтр по негативному контексту и собрать RecognizedCommand."""
        result: List[RecognizedCommand] = []
        text_lower = full_text.lower()

        for candidate in candidates:
            has_negative = False
            for neg in candidate.schema.negative_context:
                if neg in text_lower:
                    has_negative = True
                    logger.debug(
                        "Command %s filtered by negative context: '%s'",
                        candidate.schema.name,
                        neg,
                    )
                    break
            if not has_negative:
                confidence = max(0.0, min(1.0, candidate.similarity))
                result.append(
                    RecognizedCommand(
                        schema=candidate.schema,
                        matched_words=[candidate.phrase],
                        confidence=confidence,
                    )
                )

        return result

    @property
    def similarity_thresholds(self) -> List[float]:
        """Пороги семантической близости по длине n-граммы."""
        return list(self._similarity_thresholds)

    @property
    def max_ngram_length(self) -> int:
        """Максимальная длина n-граммы."""
        return self._max_ngram_length

    @property
    def schemas(self) -> List[CommandSchema]:
        """Список схем команд."""
        return self._schemas
