"""Phonetic matcher for correcting STT misrecognitions (e.g. "а такую" -> "атакую")."""
from dataclasses import dataclass
from typing import List, Optional, Dict, Tuple
import re


# Пороги по умолчанию (используются в приложении и тестах при отсутствии конфига)
DEFAULT_PHONEME_THRESHOLD = 0.95
DEFAULT_LEVENSHTEIN_THRESHOLD = 0.75


@dataclass
class PhoneticMatch:
    """Результат фонетического сопоставления."""

    original_text: str
    matched_phrase: str
    similarity: float
    method: str  # "exact" | "phoneme" | "levenshtein"


class PhoneticMatcher:
    """Фонетический сопоставитель для русского языка.

    Сопоставляет распознанный текст с эталонными фразами команд,
    учитывая фонетическое сходство (например, "а такую" → "атакую").
    """

    # Фонемная таблица для русского языка
    PHONEME_MAP = {
        "а": "a", "о": "a", "у": "u", "ы": "i", "и": "i", "е": "e",
        "ё": "o", "э": "e", "ю": "u", "я": "a",
        "б": "b", "п": "p", "в": "v", "ф": "f", "г": "g", "к": "k",
        "д": "d", "т": "t", "ж": "zh", "ш": "sh", "з": "z", "с": "s",
        "л": "l", "м": "m", "н": "n", "р": "r", "й": "j", "ц": "ts",
        "ч": "ch", "щ": "sch", "х": "h", "ь": "", "ъ": "",
    }

    def __init__(
        self,
        phrases: List[str],
        phoneme_threshold: float = DEFAULT_PHONEME_THRESHOLD,
        levenshtein_threshold: float = DEFAULT_LEVENSHTEIN_THRESHOLD,
    ):
        """Инициализация.

        Args:
            phrases: Список эталонных фраз для сопоставления.
            phoneme_threshold: Порог для фонемного сравнения (0.0-1.0).
            levenshtein_threshold: Порог для Левенштейна (0.0-1.0).
        """
        self._phrases = list(dict.fromkeys(p.lower().strip() for p in phrases if p))
        self._phoneme_threshold = phoneme_threshold
        self._levenshtein_threshold = levenshtein_threshold
        self._phrase_phonemes: Dict[str, str] = {
            phrase: self._to_phonemes(phrase) for phrase in self._phrases
        }

    def match(self, text: str) -> Optional[PhoneticMatch]:
        """Найти наилучшее фонетическое совпадение.

        Args:
            text: Распознанный текст.

        Returns:
            PhoneticMatch или None, если совпадение не найдено.
        """
        if not text or not text.strip():
            return None

        text_normalized = self._normalize(text)

        # 1. Точное совпадение
        if text_normalized in self._phrases:
            return PhoneticMatch(
                original_text=text,
                matched_phrase=text_normalized,
                similarity=1.0,
                method="exact",
            )

        # 2. Фонемное сравнение (без пробелов)
        text_phonemes = self._to_phonemes(text_normalized)
        best_phoneme_match: Optional[Tuple[str, float]] = None

        for phrase, phrase_phonemes in self._phrase_phonemes.items():
            if text_phonemes == phrase_phonemes:
                return PhoneticMatch(
                    original_text=text,
                    matched_phrase=phrase,
                    similarity=1.0,
                    method="phoneme",
                )
            sim = self._levenshtein_similarity(text_phonemes, phrase_phonemes)
            if sim >= self._phoneme_threshold:
                if best_phoneme_match is None or sim > best_phoneme_match[1]:
                    best_phoneme_match = (phrase, sim)

        if best_phoneme_match:
            return PhoneticMatch(
                original_text=text,
                matched_phrase=best_phoneme_match[0],
                similarity=best_phoneme_match[1],
                method="phoneme",
            )

        # 3. Расстояние Левенштейна (fallback)
        best_lev_match: Optional[Tuple[str, float]] = None
        for phrase in self._phrases:
            sim = self._levenshtein_similarity(text_normalized, phrase)
            if sim >= self._levenshtein_threshold:
                if best_lev_match is None or sim > best_lev_match[1]:
                    best_lev_match = (phrase, sim)

        if best_lev_match:
            return PhoneticMatch(
                original_text=text,
                matched_phrase=best_lev_match[0],
                similarity=best_lev_match[1],
                method="levenshtein",
            )

        return None

    def _normalize(self, text: str) -> str:
        """Нормализовать текст: lowercase, убрать лишние пробелы."""
        return re.sub(r"\s+", " ", text.lower().strip())

    def _to_phonemes(self, text: str) -> str:
        """Преобразовать текст в строку фонем (без пробелов)."""
        text = text.lower().replace(" ", "")
        return "".join(self.PHONEME_MAP.get(c, c) for c in text)

    def _levenshtein_similarity(self, s1: str, s2: str) -> float:
        """Нормализованная похожесть по Левенштейну (0.0-1.0)."""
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
