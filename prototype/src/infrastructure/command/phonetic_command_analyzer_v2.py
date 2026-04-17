"""Command analyzer V2 using flattened phrase combinations (no recursive tree traversal).

This version pre-expands all phrase_variations combinations at initialization time,
making the matching algorithm simpler and more straightforward.

Optimization: Uses BK-tree for fast fuzzy lookup of first word phonemes.
"""
from dataclasses import dataclass, field
from typing import List, Dict, Tuple, Optional, Union, Set
from collections import defaultdict
import logging
import re
import itertools

from src.domain.entities.command import (
    CommandSchema,
    RecognizedCommand,
    CommandNode,
    LeafCommand,
    SequenceCommand,
    OneOfCommand,
    CompoundRecognizedCommand
)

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


# ============================================================================
# BK-Tree Implementation for fuzzy string matching
# ============================================================================


def _levenshtein_distance(s1: str, s2: str) -> int:
    """Расстояние Левенштейна между двумя строками."""
    if s1 == s2:
        return 0
    if len(s1) < len(s2):
        s1, s2 = s2, s1
    if len(s2) == 0:
        return len(s1)
    
    previous_row = list(range(len(s2) + 1))
    for i, c1 in enumerate(s1):
        current_row = [i + 1]
        for j, c2 in enumerate(s2):
            insertions = previous_row[j + 1] + 1
            deletions = current_row[j] + 1
            substitutions = previous_row[j] + (c1 != c2)
            current_row.append(min(insertions, deletions, substitutions))
        previous_row = current_row
    return previous_row[-1]


class BKTreeNode:
    """Узел BK-дерева."""
    
    def __init__(self, word: str):
        self.word = word
        self.children: Dict[int, 'BKTreeNode'] = {}


class BKTree:
    """BK-дерево (Burkhard-Keller tree) для быстрого fuzzy-поиска строк.
    
    Позволяет найти все строки на расстоянии Левенштейна <= max_distance
    за время O(log n) вместо O(n) при полном переборе.
    """
    
    def __init__(self):
        self.root: Optional[BKTreeNode] = None
        self._size = 0
    
    def add(self, word: str) -> None:
        """Добавить слово в дерево."""
        if self.root is None:
            self.root = BKTreeNode(word)
            self._size = 1
            return
        
        node = self.root
        while True:
            distance = _levenshtein_distance(word, node.word)
            if distance == 0:
                # Слово уже есть в дереве
                return
            
            if distance in node.children:
                node = node.children[distance]
            else:
                node.children[distance] = BKTreeNode(word)
                self._size += 1
                return
    
    def query(self, word: str, max_distance: int) -> List[Tuple[str, int]]:
        """Найти все слова на расстоянии <= max_distance.
        
        Args:
            word: Искомое слово.
            max_distance: Максимальное расстояние Левенштейна.
        
        Returns:
            Список кортежей (найденное_слово, расстояние).
        """
        if self.root is None:
            return []
        
        results: List[Tuple[str, int]] = []
        candidates = [self.root]
        
        while candidates:
            node = candidates.pop()
            distance = _levenshtein_distance(word, node.word)
            
            if distance <= max_distance:
                results.append((node.word, distance))
            
            # Добавляем дочерние узлы в диапазоне [distance - max_distance, distance + max_distance]
            low = max(0, distance - max_distance)
            high = distance + max_distance
            
            for d in range(low, high + 1):
                if d in node.children:
                    candidates.append(node.children[d])
        
        return results
    
    def __len__(self) -> int:
        return self._size


@dataclass
class ExpandedPhrase:
    """Развёрнутая комбинация фраз с предвычисленными фонемами.
    
    Attributes:
        phrase: Склеенная фраза (например, "весь отряд атакуй").
        root: Корневой узел команды.
        leaves: Листовые команды в порядке последовательности.
        phonemes: Предвычисленные фонемы для быстрого сравнения.
        word_count: Количество слов в фразе (для определения порога).
        first_word_phonemes: Фонемы первого слова для индексации в BK-дереве.
    """
    phrase: str
    root: CommandNode
    leaves: List[LeafCommand]
    phonemes: str
    word_count: int
    first_word_phonemes: str = ""


@dataclass
class MatchCandidate:
    """Кандидат на совпадение команды."""
    
    expanded: ExpandedPhrase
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


class PhoneticCommandAnalyzerV2:
    """Анализатор команд V2 на основе развёрнутых комбинаций фраз.
    
    Вместо рекурсивного обхода дерева при каждом сопоставлении,
    этот анализатор предварительно развёртывает все возможные комбинации
    phrase_variations в плоский список при инициализации.
    
    Преимущества:
    - Простой линейный алгоритм сопоставления (без рекурсии)
    - Логика развёртывания отделена от логики сопоставления
    - Легко отлаживать (можно вывести все комбинации)
    - Развёртывание один раз при инициализации
    """

    # Пороги по умолчанию: по длине n-граммы [1 слово, 2 слова, 3+ слова]
    DEFAULT_PHONEME_THRESHOLDS = [0.90, 0.85, 0.80]
    DEFAULT_LEVENSHTEIN_THRESHOLDS = [0.85, 0.75, 0.70]
    DEFAULT_MAX_NGRAM = 4

    def __init__(
        self,
        schemas: Optional[List[CommandSchema]] = None,
        command_nodes: Optional[List[CommandNode]] = None,
        phoneme_thresholds: Optional[List[float]] = None,
        levenshtein_thresholds: Optional[List[float]] = None,
        max_ngram_length: int = DEFAULT_MAX_NGRAM,
    ):
        """Инициализация.

        Args:
            schemas: Список схем команд для распознавания (для обратной совместимости).
            command_nodes: Список узлов команд (поддерживает compound commands).
            phoneme_thresholds: Пороги фонемного сходства по длине n-граммы.
            levenshtein_thresholds: Пороги Левенштейна по длине n-граммы.
            max_ngram_length: Максимальная длина n-граммы в словах.
        """
        # Поддержка обратной совместимости: если передан schemas, конвертируем в command_nodes
        if schemas is not None and command_nodes is None:
            self._command_nodes: List[CommandNode] = [
                LeafCommand(
                    name=s.name,
                    type="command",
                    phrase_variations=s.phrase_variations,
                    action=s.action,
                    priority=s.priority
                )
                for s in schemas
            ]
        elif command_nodes is not None:
            self._command_nodes = command_nodes
        else:
            self._command_nodes = []
        
        self._phoneme_thresholds = list(
            phoneme_thresholds or self.DEFAULT_PHONEME_THRESHOLDS
        )
        self._levenshtein_thresholds = list(
            levenshtein_thresholds or self.DEFAULT_LEVENSHTEIN_THRESHOLDS
        )
        self._max_ngram_length = max_ngram_length

        # Развёртываем все комбинации фраз при инициализации
        self._expanded_phrases: List[ExpandedPhrase] = []
        
        # BK-дерево для быстрого fuzzy-поиска по фонемам первого слова
        self._bk_tree = BKTree()
        
        # Индекс: фонемы первого слова -> список ExpandedPhrase
        self._first_word_index: Dict[str, List[ExpandedPhrase]] = defaultdict(list)
        
        # Индекс для exact match: полные фонемы -> список ExpandedPhrase
        self._exact_phonemes_index: Dict[str, List[ExpandedPhrase]] = defaultdict(list)
        
        # Индекс для exact match: оригинальная фраза -> список ExpandedPhrase
        self._exact_phrase_index: Dict[str, List[ExpandedPhrase]] = defaultdict(list)
        
        self._expand_all_combinations()

        logger.info(
            "PhoneticCommandAnalyzerV2 initialized: %d command nodes, "
            "%d expanded phrase combinations, BK-tree size: %d, "
            "phoneme_thresholds=%s, levenshtein_thresholds=%s, max_ngram=%d",
            len(self._command_nodes),
            len(self._expanded_phrases),
            len(self._bk_tree),
            self._phoneme_thresholds,
            self._levenshtein_thresholds,
            max_ngram_length,
        )

    def _expand_all_combinations(self) -> None:
        """Развернуть все возможные комбинации phrase_variations для всех команд.
        
        Также строит BK-дерево и индекс по фонемам первого слова для быстрого поиска.
        """
        for node in self._command_nodes:
            expansions = self._expand_node(node)
            
            for phrase_parts, leaves in expansions:
                # Склеиваем части фразы в одну строку
                phrase = " ".join(phrase_parts)
                phonemes = _to_phonemes(phrase)
                word_count = len(phrase_parts)
                
                # Фонемы первого слова для индексации
                first_word = phrase_parts[0] if phrase_parts else ""
                first_word_phonemes = _to_phonemes(first_word)
                
                expanded = ExpandedPhrase(
                    phrase=phrase,
                    root=node,
                    leaves=leaves,
                    phonemes=phonemes,
                    word_count=word_count,
                    first_word_phonemes=first_word_phonemes
                )
                self._expanded_phrases.append(expanded)
                
                # Добавляем в BK-дерево и индекс по первому слову
                self._bk_tree.add(first_word_phonemes)
                self._first_word_index[first_word_phonemes].append(expanded)
                
                # Добавляем в индексы для exact match
                self._exact_phonemes_index[phonemes].append(expanded)
                self._exact_phrase_index[phrase].append(expanded)
        
        logger.debug(
            "Expanded %d phrase combinations from %d command nodes, "
            "BK-tree contains %d unique first-word phonemes",
            len(self._expanded_phrases),
            len(self._command_nodes),
            len(self._bk_tree)
        )

    def _expand_node(
        self, node: CommandNode
    ) -> List[Tuple[List[str], List[LeafCommand]]]:
        """Рекурсивно развернуть узел в список (phrase_parts, leaves).
        
        Args:
            node: Узел команды для развёртывания.
        
        Returns:
            Список кортежей (phrase_parts, leaves), где:
            - phrase_parts: список строк фраз
            - leaves: список листовых команд в порядке
        """
        if isinstance(node, LeafCommand):
            # Каждая phrase_variation -> отдельная комбинация
            return [([phrase], [node]) for phrase in node.phrase_variations]
        
        elif isinstance(node, OneOfCommand):
            # Объединение всех дочерних развёрток
            result: List[Tuple[List[str], List[LeafCommand]]] = []
            for child in node.children:
                result.extend(self._expand_node(child))
            return result
        
        elif isinstance(node, SequenceCommand):
            # Декартово произведение дочерних развёрток
            children_expansions = [self._expand_node(child) for child in node.children]
            result: List[Tuple[List[str], List[LeafCommand]]] = []
            
            for combination in itertools.product(*children_expansions):
                phrases: List[str] = []
                leaves: List[LeafCommand] = []
                for parts, leaf_list in combination:
                    phrases.extend(parts)
                    leaves.extend(leaf_list)
                result.append((phrases, leaves))
            
            return result
        
        else:
            logger.warning("Unknown node type: %s", type(node))
            return []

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

    def analyze_text(self, text: str) -> List[Union[RecognizedCommand, CompoundRecognizedCommand]]:
        """Проанализировать текст и извлечь команды.

        Args:
            text: Входной текст.

        Returns:
            Список распознанных команд (может включать CompoundRecognizedCommand).
        """
        if not text or not text.strip():
            return []

        words = self._tokenize(text)
        if not words:
            return []

        # Генерируем n-граммы
        ngrams = self._generate_ngrams(words)
        if not ngrams:
            return []

        # Ищем кандидатов среди развёрнутых фраз
        candidates = self._find_candidates(ngrams)
        if not candidates:
            return []

        logger.debug("Found %d candidates before overlap resolution", len(candidates))
        
        # Разрешаем перекрытия
        non_overlapping = self._resolve_overlaps(candidates)
        logger.debug("After overlap resolution: %d candidates", len(non_overlapping))

        # Преобразуем в RecognizedCommand или CompoundRecognizedCommand
        result = self._to_recognized_commands(non_overlapping)

        for cmd in result:
            if isinstance(cmd, CompoundRecognizedCommand):
                logger.info(
                    "Recognized compound command: %s with %d leaves, confidence: %.3f",
                    cmd.root.name,
                    len(cmd.matched_leaves),
                    cmd.total_confidence,
                )
            else:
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
        """Сгенерировать n-граммы. Возвращает список (phrase, start_idx, end_idx).
        
        Сортирует n-граммы от длинных к коротким для приоритетного поиска
        более специфичных команд.
        """
        ngrams: List[Tuple[str, int, int]] = []
        num_words = len(words)
        # Генерируем от длинных к коротким (reverse order)
        for n in range(min(num_words, self._max_ngram_length), 0, -1):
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
        """Найти кандидатов среди n-грамм.
        
        Оптимизации:
        1. Сначала проверяем exact match через хэш-индексы (O(1))
        2. Если нет exact match, используем BK-дерево для fuzzy поиска
        3. Ранний выход при нахождении exact match
        """
        candidates: List[MatchCandidate] = []
        covered_positions: Set[int] = set()  # Позиции уже покрытые найденными командами

        for ngram_phrase, start, end in ngrams:
            # Пропускаем n-граммы, полностью покрытые уже найденными командами
            ngram_positions = set(range(start, end))
            if ngram_positions <= covered_positions:
                continue
                
            ngram_length = end - start
            ngram_phonemes = _to_phonemes(ngram_phrase)
            
            # === ФАЗА 1: Exact match через индексы (O(1)) ===
            
            found_match = False
            
            # 1a. Точное совпадение фразы
            exact_phrase_matches = self._exact_phrase_index.get(ngram_phrase, [])
            if exact_phrase_matches:
                for expanded in exact_phrase_matches:
                    if abs(ngram_length - expanded.word_count) <= 2:
                        candidates.append(
                            MatchCandidate(
                                expanded=expanded,
                                start_idx=start,
                                end_idx=end,
                                similarity=1.0,
                                method="exact",
                            )
                        )
                        covered_positions.update(ngram_positions)
                        found_match = True
                        break
                if found_match:
                    continue
            
            # 1b. Точное совпадение фонем
            exact_phoneme_matches = self._exact_phonemes_index.get(ngram_phonemes, [])
            if exact_phoneme_matches:
                for expanded in exact_phoneme_matches:
                    if abs(ngram_length - expanded.word_count) <= 2:
                        candidates.append(
                            MatchCandidate(
                                expanded=expanded,
                                start_idx=start,
                                end_idx=end,
                                similarity=1.0,
                                method="phoneme",
                            )
                        )
                        covered_positions.update(ngram_positions)
                        found_match = True
                        break
                if found_match:
                    continue
            
            # === ФАЗА 2: Fuzzy match через BK-дерево ===
            
            phoneme_threshold = self._get_phoneme_threshold(ngram_length)
            lev_threshold = self._get_levenshtein_threshold(ngram_length)
            
            # Получаем фонемы первого слова n-граммы
            ngram_words = ngram_phrase.split()
            first_word_phonemes = _to_phonemes(ngram_words[0]) if ngram_words else ""
            
            # Динамическое расстояние на основе длины фонем
            length = len(first_word_phonemes)
            bk_max_distance = 1 if length <= 3 else (2 if length <= 5 else 3)
            
            # Используем BK-дерево для быстрого поиска похожих первых слов
            similar_first_words = self._bk_tree.query(first_word_phonemes, bk_max_distance)
            
            # Собираем кандидатов из индекса
            seen_ids: Set[int] = set()
            potential_phrases: List[ExpandedPhrase] = []
            for similar_phonemes, _ in similar_first_words:
                for phrase in self._first_word_index.get(similar_phonemes, []):
                    phrase_id = id(phrase)
                    if phrase_id not in seen_ids:
                        seen_ids.add(phrase_id)
                        potential_phrases.append(phrase)
            
            # Fallback на полный перебор если BK-дерево не нашло кандидатов
            if not potential_phrases:
                potential_phrases = self._expanded_phrases
            
            # Fuzzy matching
            for expanded in potential_phrases:
                if abs(ngram_length - expanded.word_count) > 2:
                    continue
                
                # Пропускаем exact matches (уже проверили выше)
                if ngram_phrase == expanded.phrase or ngram_phonemes == expanded.phonemes:
                    continue

                phoneme_sim = _levenshtein_similarity(ngram_phonemes, expanded.phonemes)
                if phoneme_sim >= phoneme_threshold:
                    candidates.append(
                        MatchCandidate(
                            expanded=expanded,
                            start_idx=start,
                            end_idx=end,
                            similarity=phoneme_sim,
                            method="phoneme",
                        )
                    )
                    continue

                # Символьный Левенштейн (fallback)
                char_sim = _levenshtein_similarity(ngram_phrase, expanded.phrase)
                if char_sim >= lev_threshold:
                    candidates.append(
                        MatchCandidate(
                            expanded=expanded,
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
        """Разрешить перекрытия: приоритет — method, word_count_match, similarity, phrase_length, priority."""
        if not candidates:
            return []

        # Предпочтение методам: exact > phoneme > levenshtein
        method_priority = {"exact": 3, "phoneme": 2, "levenshtein": 1}

        # Получаем приоритет команды (для листовых и составных)
        def get_priority(candidate: MatchCandidate) -> int:
            root = candidate.expanded.root
            if isinstance(root, LeafCommand):
                return root.priority
            # Для составных используем максимальный приоритет листьев
            if candidate.expanded.leaves:
                return max(leaf.priority for leaf in candidate.expanded.leaves)
            return 0
        
        # Функция для определения точности совпадения количества слов
        def word_count_exact_match(candidate: MatchCandidate) -> int:
            ngram_length = candidate.end_idx - candidate.start_idx
            return 1 if ngram_length == candidate.expanded.word_count else 0

        sorted_candidates = sorted(
            candidates,
            key=lambda c: (
                method_priority.get(c.method, 0),  # Метод важнее всего
                word_count_exact_match(c),  # Точное совпадение количества слов
                c.similarity,  # Похожесть
                c.end_idx - c.start_idx,  # Длина фразы
                get_priority(c),  # Приоритет команды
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

    def _to_recognized_commands(
        self, candidates: List[MatchCandidate]
    ) -> List[Union[RecognizedCommand, CompoundRecognizedCommand]]:
        """Преобразовать кандидатов в RecognizedCommand или CompoundRecognizedCommand."""
        result: List[Union[RecognizedCommand, CompoundRecognizedCommand]] = []
        
        for candidate in candidates:
            confidence = max(0.0, min(1.0, candidate.similarity))
            expanded = candidate.expanded
            
            # Если это простая листовая команда верхнего уровня
            if isinstance(expanded.root, LeafCommand) and len(expanded.leaves) == 1:
                leaf = expanded.leaves[0]
                schema = CommandSchema(
                    name=leaf.name,
                    phrase_variations=leaf.phrase_variations,
                    action=leaf.action,
                    priority=leaf.priority
                )
                cmd = RecognizedCommand(
                    schema=schema,
                    matched_words=[candidate.expanded.phrase],
                    confidence=confidence,
                )
                cmd._method = candidate.method  # type: ignore
                result.append(cmd)
            else:
                # Составная команда
                # Создаём RecognizedCommand для каждого листа
                recognized_leaves: List[RecognizedCommand] = []
                for leaf in expanded.leaves:
                    schema = CommandSchema(
                        name=leaf.name,
                        phrase_variations=leaf.phrase_variations,
                        action=leaf.action,
                        priority=leaf.priority
                    )
                    recognized = RecognizedCommand(
                        schema=schema,
                        matched_words=[],  # Детальное сопоставление слов не сохраняем
                        confidence=confidence,
                    )
                    recognized._method = candidate.method  # type: ignore
                    recognized_leaves.append(recognized)
                
                # Разбиваем фразу на слова для matched_words
                matched_words = candidate.expanded.phrase.split()
                
                compound_cmd = CompoundRecognizedCommand(
                    root=expanded.root,
                    matched_leaves=recognized_leaves,
                    total_confidence=confidence,
                    matched_words=matched_words
                )
                result.append(compound_cmd)
        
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
    def expanded_phrases(self) -> List[ExpandedPhrase]:
        """Список развёрнутых комбинаций фраз."""
        return list(self._expanded_phrases)
