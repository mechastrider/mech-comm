## PhoneticMatcher: подробный разбор

### Суть подхода

PhoneticMatcher — это слой постобработки, который автоматически находит фонетически похожие слова и сопоставляет их с командами. В отличие от Grammar (ограничение на входе), PhoneticMatcher работает **после** Vosk — анализирует вывод и исправляет типичные ошибки.

### Когда это полезно

1. **Grammar недостаточно** — Vosk с грамматикой всё равно может выдать не то слово из списка.
2. **Нужна гибкость** — хотите распознавать произвольную речь, но при этом ловить команды.
3. **Динамический словарь** — команды часто меняются, перезапускать Vosk неудобно.

### Алгоритмы фонетического сопоставления для русского языка

#### 1. Русский Metaphone (фонетическое кодирование)

Metaphone кодирует слово в «фонетический ключ» по правилам произношения. Слова с одинаковым ключом считаются похожими.

```python
class RussianMetaphone:
    """Фонетическое кодирование для русского языка."""
    
    # Правила: гласные сжимаются, глухие/звонкие пары объединяются
    VOWELS = set("аеёиоуыэюя")
    VOICED_TO_VOICELESS = {
        "б": "п", "в": "ф", "г": "к", "д": "т", "ж": "ш", "з": "с"
    }
    
    def encode(self, word: str) -> str:
        """Преобразовать слово в фонетический код."""
        word = word.lower().strip()
        result = []
        
        for i, char in enumerate(word):
            # Пропускаем повторяющиеся буквы
            if result and char == result[-1]:
                continue
            
            # Заменяем звонкие на глухие (оглушение)
            char = self.VOICED_TO_VOICELESS.get(char, char)
            
            # Гласные: оставляем только первую
            if char in self.VOWELS:
                if not result or result[-1] not in self.VOWELS:
                    result.append("а")  # Все гласные → "а"
                continue
            
            result.append(char)
        
        return "".join(result)
```

**Пример:**


| Слово   | Код      |
| ------- | -------- |
| атакую  | `атака`  |
| а такую | `атака`  |
| атакуй  | `атакай` |


Проблема: «атакую» и «атакуй» дают разные коды из-за окончания. Нужно учитывать морфологию.

---

#### 2. Расстояние Левенштейна (редакционное расстояние)

Считает минимальное количество операций (вставка, удаление, замена) для превращения одной строки в другую.

```python
def levenshtein_distance(s1: str, s2: str) -> int:
    """Вычислить расстояние Левенштейна между двумя строками."""
    if len(s1) < len(s2):
        return levenshtein_distance(s2, s1)
    
    if len(s2) == 0:
        return len(s1)
    
    previous_row = range(len(s2) + 1)
    for i, c1 in enumerate(s1):
        current_row = [i + 1]
        for j, c2 in enumerate(s2):
            insertions = previous_row[j + 1] + 1
            deletions = current_row[j] + 1
            substitutions = previous_row[j] + (c1 != c2)
            current_row.append(min(insertions, deletions, substitutions))
        previous_row = current_row
    
    return previous_row[-1]


def levenshtein_similarity(s1: str, s2: str) -> float:
    """Нормализованная похожесть (0.0 - 1.0)."""
    max_len = max(len(s1), len(s2))
    if max_len == 0:
        return 1.0
    return 1.0 - levenshtein_distance(s1, s2) / max_len
```

**Пример:**


| Слово 1 | Слово 2 | Расстояние | Похожесть |
| ------- | ------- | ---------- | --------- |
| атакую  | а такую | 1 (пробел) | 0.86      |
| атакую  | атакуй  | 1 (ю→й)    | 0.83      |
| атакую  | такой   | 3          | 0.50      |


---

#### 3. Фонемное сравнение (Phoneme-based)

Более точный подход: преобразовать слова в последовательность фонем и сравнивать их.

```python
class PhonemeConverter:
    """Преобразование русских слов в фонемы."""
    
    # Упрощённая таблица фонем
    PHONEME_MAP = {
        "а": "a", "о": "a", "у": "u", "ы": "i", "и": "i", "е": "e",
        "ё": "o", "э": "e", "ю": "u", "я": "a",
        "б": "b", "п": "p", "в": "v", "ф": "f", "г": "g", "к": "k",
        "д": "d", "т": "t", "ж": "zh", "ш": "sh", "з": "z", "с": "s",
        "л": "l", "м": "m", "н": "n", "р": "r", "й": "j", "ц": "ts",
        "ч": "ch", "щ": "sch", "х": "h", "ь": "", "ъ": "",
    }
    
    def to_phonemes(self, word: str) -> str:
        """Преобразовать слово в строку фонем."""
        word = word.lower().replace(" ", "")  # Убираем пробелы
        return "".join(self.PHONEME_MAP.get(c, c) for c in word)
```

**Пример:**


| Слово   | Фонемы   |
| ------- | -------- |
| атакую  | `atakuu` |
| а такую | `atakuu` |
| атакуй  | `atakuj` |


«атакую» и «а такую» дают **идентичные** фонемы! Это именно то, что нужно.

---

### Архитектура PhoneticMatcher

```
                    ┌─────────────────────────────────────┐
                    │          PhoneticMatcher            │
                    ├─────────────────────────────────────┤
                    │ + match(text, commands) → Command?  │
                    │ - _normalize(text) → str            │
                    │ - _to_phonemes(word) → str          │
                    │ - _compute_similarity(a, b) → float │
                    └─────────────────────────────────────┘
                                      │
                    ┌─────────────────┴─────────────────┐
                    │                                   │
           ┌────────▼────────┐              ┌──────────▼──────────┐
           │ PhonemeConverter │              │ LevenshteinMatcher │
           │ (фонемы)         │              │ (редакц. расстояние)│
           └─────────────────┘              └─────────────────────┘
```

### Полная реализация

```python
from dataclasses import dataclass
from typing import List, Optional, Dict, Tuple
import re


@dataclass
class PhoneticMatch:
    """Результат фонетического сопоставления."""
    original_text: str
    matched_phrase: str
    similarity: float
    method: str  # "phoneme" | "levenshtein" | "exact"


class PhoneticMatcher:
    """Фонетический сопоставитель для русского языка.
    
    Сопоставляет распознанный текст с эталонными фразами команд,
    учитывая фонетическое сходство (для случаев вроде "а такую" → "атакую").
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
        phoneme_threshold: float = 0.95,
        levenshtein_threshold: float = 0.75,
    ):
        """
        Args:
            phrases: Список эталонных фраз для сопоставления.
            phoneme_threshold: Порог для фонемного сравнения (0.0-1.0).
            levenshtein_threshold: Порог для Левенштейна (0.0-1.0).
        """
        self._phrases = phrases
        self._phoneme_threshold = phoneme_threshold
        self._levenshtein_threshold = levenshtein_threshold
        
        # Предвычисляем фонемы для всех эталонных фраз
        self._phrase_phonemes: Dict[str, str] = {
            phrase: self._to_phonemes(phrase) for phrase in phrases
        }
    
    def match(self, text: str) -> Optional[PhoneticMatch]:
        """Найти наилучшее фонетическое совпадение.
        
        Args:
            text: Распознанный текст.
        
        Returns:
            PhoneticMatch или None, если совпадение не найдено.
        """
        text_normalized = self._normalize(text)
        
        # 1. Точное совпадение
        if text_normalized in self._phrases:
            return PhoneticMatch(
                original_text=text,
                matched_phrase=text_normalized,
                similarity=1.0,
                method="exact"
            )
        
        # 2. Фонемное сравнение (без пробелов)
        text_phonemes = self._to_phonemes(text_normalized)
        best_phoneme_match: Optional[Tuple[str, float]] = None
        
        for phrase, phrase_phonemes in self._phrase_phonemes.items():
            if text_phonemes == phrase_phonemes:
                # Идеальное фонемное совпадение
                return PhoneticMatch(
                    original_text=text,
                    matched_phrase=phrase,
                    similarity=1.0,
                    method="phoneme"
                )
            
            sim = self._phoneme_similarity(text_phonemes, phrase_phonemes)
            if sim >= self._phoneme_threshold:
                if best_phoneme_match is None or sim > best_phoneme_match[1]:
                    best_phoneme_match = (phrase, sim)
        
        if best_phoneme_match:
            return PhoneticMatch(
                original_text=text,
                matched_phrase=best_phoneme_match[0],
                similarity=best_phoneme_match[1],
                method="phoneme"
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
                method="levenshtein"
            )
        
        return None
    
    def _normalize(self, text: str) -> str:
        """Нормализовать текст: lowercase, убрать лишние пробелы."""
        return re.sub(r'\s+', ' ', text.lower().strip())
    
    def _to_phonemes(self, text: str) -> str:
        """Преобразовать текст в строку фонем (без пробелов)."""
        text = text.lower().replace(" ", "")
        return "".join(self.PHONEME_MAP.get(c, c) for c in text)
    
    def _phoneme_similarity(self, p1: str, p2: str) -> float:
        """Вычислить похожесть двух фонемных строк."""
        return self._levenshtein_similarity(p1, p2)
    
    def _levenshtein_similarity(self, s1: str, s2: str) -> float:
        """Нормализованная похожесть по Левенштейну (0.0-1.0)."""
        if s1 == s2:
            return 1.0
        
        max_len = max(len(s1), len(s2))
        if max_len == 0:
            return 1.0
        
        # Вычисляем расстояние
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
```

---

### Как встроить в текущую архитектуру

Вариант 1: **В `PhraseCommandAnalyzer`** — добавить этап фонетической предобработки текста перед анализом эмбеддингами.

```python
class PhraseCommandAnalyzer:
    def __init__(self, ..., phonetic_matcher: Optional[PhoneticMatcher] = None):
        self._phonetic_matcher = phonetic_matcher
    
    def analyze_text(self, text: str) -> List[RecognizedCommand]:
        # Фонетическая коррекция перед основным анализом
        if self._phonetic_matcher:
            match = self._phonetic_matcher.match(text)
            if match and match.method != "exact":
                logger.info(f"Phonetic correction: '{text}' → '{match.matched_phrase}'")
                text = match.matched_phrase
        
        # Далее стандартный анализ эмбеддингами...
```

Вариант 2: **Отдельный слой перед анализатором** — `PhoneticPreprocessor` в use case.

---

### Сравнение Grammar vs PhoneticMatcher


| Критерий                | Grammar (Vosk)   | PhoneticMatcher     |
| ----------------------- | ---------------- | ------------------- |
| **Где работает**        | До распознавания | После распознавания |
| **Эффективность**       | ⭐⭐⭐⭐⭐            | ⭐⭐⭐                 |
| **Гибкость**            | Низкая           | Высокая             |
| **Нагрузка на CPU**     | Снижает          | Добавляет           |
| **Ложные срабатывания** | Устраняет        | Исправляет          |


**Рекомендация:** Grammar — основной инструмент, PhoneticMatcher — страховка для случаев, когда Grammar не помогла (например, Vosk выбрал не ту фразу из списка).