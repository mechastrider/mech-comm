"""Command analyzer using phonetic similarity and Levenshtein distance (no embeddings)."""
from dataclasses import dataclass
from typing import List, Dict, Tuple, Optional
import logging
import re

from src.domain.entities.command import CommandSchema, RecognizedCommand

logger = logging.getLogger(__name__)


# Фонемная таблица для русского языка (совпадает с PhoneticMatcher)
PHONEME_MAP = {
    "а": "a", "о": "a", "у": "u", "ы": "i", "и": "i", "е": "e",
    "ё": "o", "э": "e", "ю": "u", "я": "a",
    "б": "b", "п": "p", "в": "v", "ф": "f", "г": "g", "к": "k",
    "д": "d", "т": "t", "ж": "zh", "ш": "sh", "з": "z", "с": "s",
    "л": "l", "м": "m", "н": "n", "р": "r", "й": "j", "ц": "ts",
    "ч": "ch", "щ": "sch", "х": "h", "ь": "", "ъ": "",
}


@dataclass
class MatchCandidate:
    """Кандидат на совпадение команды."""

    schema: CommandSchema
    phrase: str
    start_idx: int
    end_idx: int
    similarity: float
    method: str  # "exact" | "phoneme" | "levenshtein"


def _to_phonemes(text: str) -> str:
    """Преобразовать текст в строку фонем (без пробелов)."""
    text = text.lower().replace(" ", "")
    return "".join(PHONEME_MAP.get(c, c) for c in text)


def _levenshtein_similarity(s1: str, s2: str) -> float:
    """Нормализованная похожесть по Левенштейну (0.0–1.0)."""
    if s1 == s2:
        return 1.0
    max_len = max(len(s1), len(s2))
    if max_len == 0:
        return 1.0
    if len(s1) < len(s2):
        s1, s2 = s2, s1
    previous_row = list(range(len(s2) + 1))
    for i, c1 in enumerate(s1):
        current_row = [i + 1]
        for j, c2 in enumerate(s2):
            insertions = previous_row[j + 1] + 1
            deletions = current_row[j] + 1
            substitutions = previous_row[j] + (c1 != c2)
            current_row.append(min(insertions, deletions, substitutions))
        previous_row = current_row
    distance = previous_row[-1]
    return 1.0 - distance / max_len


class LevenshteinCommandAnalyzer:
    """Анализатор команд на основе фонетики и расстояния Левенштейна.

    Не использует эмбеддинги — сравнивает входные n-граммы с эталонными фразами
    по фонемному представлению и символьному расстоянию Левенштейна.

    Особенности:
    - Быстрее, чем анализаторы с эмбеддингами (нет загрузки модели, нет inference)
    - Меньше ложных срабатываний (нет «семантического» шума)
    - Хорошо работает для морфологически похожих слов (атакуй/атака)
    - Не работает для синонимов (стреляй ≠ открыть огонь)
    """

    # Пороги по умолчанию: по длине n-граммы [1 слово, 2 слова, 3+ слова]
    DEFAULT_PHONEME_THRESHOLDS = [0.90, 0.85, 0.80]
    DEFAULT_LEVENSHTEIN_THRESHOLDS = [0.85, 0.75, 0.70]
    DEFAULT_MAX_NGRAM = 4

    def __init__(
        self,
        schemas: List[CommandSchema],
        phoneme_thresholds: Optional[List[float]] = None,
        levenshtein_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = DEFAULT_MAX_NGRAM,
    ):
        """Инициализация.

        Args:
            schemas: Список схем команд для распознавания.
            phoneme_thresholds: Пороги фонемного сходства по длине n-граммы.
            levenshtein_thresholds: Пороги Левенштейна по длине n-граммы.
            max_ngram_length: Максимальная длина n-граммы в словах.
        """
        self._schemas = schemas
        self._phoneme_thresholds = list(
            phoneme_thresholds or self.DEFAULT_PHONEME_THRESHOLDS
        )
        self._levenshtein_thresholds = list(
            levenshtein_thresholds or self.DEFAULT_LEVENSHTEIN_THRESHOLDS
        )
        self._max_ngram_length = max_ngram_length

        # Предвычисляем фонемы для всех эталонных фраз
        self._phrase_phonemes: Dict[str, Tuple[str, CommandSchema]] = {}
        self._precompute_phonemes()

        logger.info(
            "LevenshteinCommandAnalyzer initialized: %d commands, "
            "phoneme_thresholds=%s, levenshtein_thresholds=%s, max_ngram=%d",
            len(schemas),
            self._phoneme_thresholds,
            self._levenshtein_thresholds,
            max_ngram_length,
        )

    def _precompute_phonemes(self) -> None:
        """Предвычислить фонемы для всех фразовых вариаций."""
        for schema in self._schemas:
            for phrase in schema.phrase_variations:
                phrase_lower = phrase.lower().strip()
                if phrase_lower:
                    phonemes = _to_phonemes(phrase_lower)
                    self._phrase_phonemes[phrase_lower] = (phonemes, schema)
        logger.info("Precomputed phonemes for %d phrases", len(self._phrase_phonemes))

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

        Args:
            text: Входной текст.

        Returns:
            Список распознанных команд.
        """
        if not text or not text.strip():
            return []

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
                "Recognized command: %s, phrase: %s, confidence: %.3f, method: %s",
                cmd.schema.name,
                cmd.matched_words,
                cmd.confidence,
                getattr(cmd, "_method", "unknown"),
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

    def _get_phoneme_threshold(self, ngram_length: int) -> float:
        """Порог фонемного сходства для данной длины n-граммы."""
        idx = min(ngram_length - 1, len(self._phoneme_thresholds) - 1)
        return self._phoneme_thresholds[max(0, idx)]

    def _get_levenshtein_threshold(self, ngram_length: int) -> float:
        """Порог Левенштейна для данной длины n-граммы."""
        idx = min(ngram_length - 1, len(self._levenshtein_thresholds) - 1)
        return self._levenshtein_thresholds[max(0, idx)]

    def _find_candidates(
        self, ngrams: List[Tuple[str, int, int]]
    ) -> List[MatchCandidate]:
        """Найти кандидатов среди n-грамм."""
        candidates: List[MatchCandidate] = []

        for ngram_phrase, start, end in ngrams:
            ngram_length = end - start
            phoneme_threshold = self._get_phoneme_threshold(ngram_length)
            lev_threshold = self._get_levenshtein_threshold(ngram_length)

            ngram_phonemes = _to_phonemes(ngram_phrase)

            for ref_phrase, (ref_phonemes, schema) in self._phrase_phonemes.items():
                # 1. Точное совпадение
                if ngram_phrase == ref_phrase:
                    candidates.append(
                        MatchCandidate(
                            schema=schema,
                            phrase=ngram_phrase,
                            start_idx=start,
                            end_idx=end,
                            similarity=1.0,
                            method="exact",
                        )
                    )
                    continue

                # 2. Фонемное сравнение
                if ngram_phonemes == ref_phonemes:
                    candidates.append(
                        MatchCandidate(
                            schema=schema,
                            phrase=ngram_phrase,
                            start_idx=start,
                            end_idx=end,
                            similarity=1.0,
                            method="phoneme",
                        )
                    )
                    continue

                phoneme_sim = _levenshtein_similarity(ngram_phonemes, ref_phonemes)
                if phoneme_sim >= phoneme_threshold:
                    candidates.append(
                        MatchCandidate(
                            schema=schema,
                            phrase=ngram_phrase,
                            start_idx=start,
                            end_idx=end,
                            similarity=phoneme_sim,
                            method="phoneme",
                        )
                    )
                    continue

                # 3. Символьный Левенштейн (fallback)
                char_sim = _levenshtein_similarity(ngram_phrase, ref_phrase)
                if char_sim >= lev_threshold:
                    candidates.append(
                        MatchCandidate(
                            schema=schema,
                            phrase=ngram_phrase,
                            start_idx=start,
                            end_idx=end,
                            similarity=char_sim,
                            method="levenshtein",
                        )
                    )

        return candidates

    def _resolve_overlaps(
        self, candidates: List[MatchCandidate]
    ) -> List[MatchCandidate]:
        """Разрешить перекрытия: приоритет — priority, similarity, длина фразы."""
        if not candidates:
            return []

        # Предпочтение методам: exact > phoneme > levenshtein
        method_priority = {"exact": 3, "phoneme": 2, "levenshtein": 1}

        sorted_candidates = sorted(
            candidates,
            key=lambda c: (
                c.schema.priority,
                method_priority.get(c.method, 0),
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
                cmd = RecognizedCommand(
                    schema=candidate.schema,
                    matched_words=[candidate.phrase],
                    confidence=confidence,
                )
                # Сохраняем метод для логирования (не часть RecognizedCommand)
                cmd._method = candidate.method  # type: ignore
                result.append(cmd)

        return result

    @property
    def phoneme_thresholds(self) -> List[float]:
        """Пороги фонемного сходства по длине n-граммы."""
        return list(self._phoneme_thresholds)

    @property
    def levenshtein_thresholds(self) -> List[float]:
        """Пороги Левенштейна по длине n-граммы."""
        return list(self._levenshtein_thresholds)

    @property
    def max_ngram_length(self) -> int:
        """Максимальная длина n-граммы."""
        return self._max_ngram_length

    @property
    def schemas(self) -> List[CommandSchema]:
        """Список схем команд."""
        return self._schemas
