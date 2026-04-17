"""Command analyzer using phonetic similarity and Levenshtein distance (no embeddings)."""
from dataclasses import dataclass, field
from typing import List, Dict, Tuple, Optional, Union
import logging
import re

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


@dataclass
class MatchCandidate:
    """Кандидат на совпадение команды."""

    schema: CommandSchema
    phrase: str
    start_idx: int
    end_idx: int
    similarity: float
    method: str  # "exact" | "phoneme" | "levenshtein"


@dataclass
class NodeMatchResult:
    """Результат сопоставления узла команды."""
    
    matched: bool
    end_pos: int  # Позиция после потребленных токенов
    leaves: List[RecognizedCommand] = field(default_factory=list)  # Все сопоставленные листовые команды
    confidence: float = 0.0
    matched_words: List[str] = field(default_factory=list)  # Все сопоставленные слова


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


class PhoneticCommandAnalyzer:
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
            self._schemas = schemas
            self._command_nodes: List[CommandNode] = []
        elif command_nodes is not None:
            self._command_nodes = command_nodes
            # Извлекаем все листовые команды для обратной совместимости
            self._schemas = self._extract_leaf_schemas(command_nodes)
        else:
            self._schemas = []
            self._command_nodes = []
        
        self._phoneme_thresholds = list(
            phoneme_thresholds or self.DEFAULT_PHONEME_THRESHOLDS
        )
        self._levenshtein_thresholds = list(
            levenshtein_thresholds or self.DEFAULT_LEVENSHTEIN_THRESHOLDS
        )
        self._max_ngram_length = max_ngram_length

        # Предвычисляем фонемы для всех эталонных фраз из листовых команд
        self._phrase_phonemes: Dict[str, Tuple[str, Union[CommandSchema, LeafCommand]]] = {}
        self._precompute_phonemes()

        total_commands = len(self._schemas) if self._schemas else len(self._command_nodes)
        logger.info(
            "PhoneticCommandAnalyzer initialized: %d commands, "
            "phoneme_thresholds=%s, levenshtein_thresholds=%s, max_ngram=%d",
            total_commands,
            self._phoneme_thresholds,
            self._levenshtein_thresholds,
            max_ngram_length,
        )
    
    def _extract_leaf_schemas(self, nodes: List[CommandNode]) -> List[CommandSchema]:
        """Извлечь листовые команды верхнего уровня (CommandSchema).
        
        Извлекает только те листовые команды, которые не являются частью compound структур.
        Это нужно для fallback n-gram matching.
        
        Args:
            nodes: Список узлов команд.
        
        Returns:
            Список схем команд (только листья верхнего уровня).
        """
        schemas: List[CommandSchema] = []
        
        for node in nodes:
            # Извлекаем только листовые команды верхнего уровня
            # Листья внутри SequenceCommand и OneOfCommand игнорируем - 
            # они должны сопоставляться только как часть compound структур
            if isinstance(node, LeafCommand):
                schema = CommandSchema(
                    name=node.name,
                    phrase_variations=node.phrase_variations,
                    action=node.action,
                    priority=node.priority
                )
                schemas.append(schema)
        
        return schemas

    def _precompute_phonemes(self) -> None:
        """Предвычислить фонемы для всех фразовых вариаций."""
        # Предвычисляем для старых схем
        for schema in self._schemas:
            for phrase in schema.phrase_variations:
                phrase_lower = phrase.lower().strip()
                if phrase_lower:
                    phonemes = _to_phonemes(phrase_lower)
                    self._phrase_phonemes[phrase_lower] = (phonemes, schema)
        
        # Предвычисляем для листовых команд верхнего уровня
        # Листья внутри compound структур НЕ предвычисляем - они используются только при рекурсивном сопоставлении
        for node in self._command_nodes:
            if isinstance(node, LeafCommand):
                for phrase in node.phrase_variations:
                    phrase_lower = phrase.lower().strip()
                    if phrase_lower:
                        phonemes = _to_phonemes(phrase_lower)
                        self._phrase_phonemes[phrase_lower] = (phonemes, node)
        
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

        # Сначала пробуем сопоставить compound commands
        compound_results = []
        if self._command_nodes:
            compound_results = self._match_compound_commands(words)
        
        if compound_results:
            # Если нашли compound команды, возвращаем их
            for cmd in compound_results:
                if isinstance(cmd, CompoundRecognizedCommand):
                    logger.info(
                        "Recognized compound command: %s with %d leaves, confidence: %.3f",
                        cmd.root.name,
                        len(cmd.matched_leaves),
                        cmd.total_confidence,
                    )
                else:
                    logger.info(
                        "Recognized command: %s, phrase: %s, confidence: %.3f",
                        cmd.schema.name,
                        cmd.matched_words,
                        cmd.confidence,
                    )
            return compound_results

        # Fallback на старый метод сопоставления n-грамм для обратной совместимости
        ngrams = self._generate_ngrams(words)
        if not ngrams:
            return []

        candidates = self._find_candidates(ngrams)
        if not candidates:
            return []

        logger.debug("Found %d candidates before overlap resolution", len(candidates))
        non_overlapping = self._resolve_overlaps(candidates)
        logger.debug("After overlap resolution: %d candidates", len(non_overlapping))

        result = self._to_recognized_commands(non_overlapping)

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

    def _to_recognized_commands(
        self, candidates: List[MatchCandidate]
    ) -> List[RecognizedCommand]:
        """Преобразовать кандидатов в RecognizedCommand."""
        result: List[RecognizedCommand] = []
        for candidate in candidates:
            confidence = max(0.0, min(1.0, candidate.similarity))
            cmd = RecognizedCommand(
                schema=candidate.schema,
                matched_words=[candidate.phrase],
                confidence=confidence,
            )
            cmd._method = candidate.method  # type: ignore
            result.append(cmd)
        return result

    def _match_compound_commands(self, words: List[str]) -> List[Union[RecognizedCommand, CompoundRecognizedCommand]]:
        """Сопоставить compound команды с входными словами.
        
        Для каждой позиции собирает ВСЕ совпадения и выбирает лучшее по confidence,
        чтобы избежать ложных срабатываний при фонетически близких фразах
        (например, "включить мехком" vs "отключить мехком").
        
        Args:
            words: Список слов для сопоставления.
        
        Returns:
            Список распознанных команд.
        """
        results: List[Union[RecognizedCommand, CompoundRecognizedCommand]] = []
        used_positions: set = set()
        
        # Пробуем сопоставить каждый узел команды с начальных позиций
        for start_pos in range(len(words)):
            if start_pos in used_positions:
                continue
            
            # Собираем ВСЕ совпадения для этой позиции (не break на первом)
            # best_match: (positions, cmd, confidence, method_priority) для корректного сравнения
            best_match: Optional[Tuple[set, Union[RecognizedCommand, CompoundRecognizedCommand], float, int]] = None
            method_priority = {"exact": 3, "phoneme": 2, "levenshtein": 1}
            
            for node in self._command_nodes:
                match_result = self._match_node(node, words, start_pos)
                
                if match_result.matched:
                    positions = set(range(start_pos, match_result.end_pos))
                    if positions & used_positions:
                        continue
                    
                    # Формируем результат
                    if isinstance(node, LeafCommand) and match_result.leaves:
                        cmd: Union[RecognizedCommand, CompoundRecognizedCommand] = match_result.leaves[0]
                    elif isinstance(node, OneOfCommand) and len(match_result.leaves) == 1:
                        cmd = match_result.leaves[0]
                    else:
                        cmd = CompoundRecognizedCommand(
                            root=node,
                            matched_leaves=match_result.leaves,
                            total_confidence=match_result.confidence,
                            matched_words=match_result.matched_words
                        )
                    
                    # Выбираем лучшее совпадение: сначала confidence, затем method (exact > phoneme > levenshtein)
                    cmd_method = getattr(cmd, "_method", "phoneme") if hasattr(cmd, "_method") else "phoneme"
                    if isinstance(cmd, CompoundRecognizedCommand):
                        cmd_method = "phoneme"  # compound не имеет _method
                    mp = method_priority.get(cmd_method, 0)
                    score = (match_result.confidence, mp)
                    
                    if best_match is None or score > (best_match[2], best_match[3]):
                        best_match = (positions, cmd, match_result.confidence, mp)
            
            if best_match:
                positions, cmd, _, _ = best_match
                results.append(cmd)
                used_positions.update(positions)
        
        return results
    
    def _match_node(self, node: CommandNode, words: List[str], start_pos: int) -> NodeMatchResult:
        """Рекурсивно сопоставить узел команды с токенами.
        
        Args:
            node: Узел команды для сопоставления.
            words: Список слов.
            start_pos: Начальная позиция в списке слов.
        
        Returns:
            Результат сопоставления.
        """
        if isinstance(node, LeafCommand):
            return self._match_leaf(node, words, start_pos)
        elif isinstance(node, SequenceCommand):
            return self._match_sequence(node, words, start_pos)
        elif isinstance(node, OneOfCommand):
            return self._match_oneof(node, words, start_pos)
        else:
            return NodeMatchResult(matched=False, end_pos=start_pos)
    
    def _match_leaf(self, node: LeafCommand, words: List[str], start_pos: int) -> NodeMatchResult:
        """Сопоставить листовую команду с токенами.
        
        Args:
            node: Листовая команда.
            words: Список слов.
            start_pos: Начальная позиция.
        
        Returns:
            Результат сопоставления.
        """
        # Генерируем n-граммы начиная с start_pos
        best_match: Optional[Tuple[int, float, str, str]] = None  # (end_pos, similarity, phrase, method)
        
        for n in range(1, min(len(words) - start_pos + 1, self._max_ngram_length + 1)):
            end_pos = start_pos + n
            ngram_phrase = " ".join(words[start_pos:end_pos])
            ngram_length = n
            
            phoneme_threshold = self._get_phoneme_threshold(ngram_length)
            lev_threshold = self._get_levenshtein_threshold(ngram_length)
            
            ngram_phonemes = _to_phonemes(ngram_phrase)
            
            # Проверяем соответствие с фразовыми вариациями этого узла
            for phrase_var in node.phrase_variations:
                phrase_lower = phrase_var.lower().strip()
                
                # 1. Точное совпадение
                if ngram_phrase == phrase_lower:
                    if best_match is None or 1.0 > best_match[1]:
                        best_match = (end_pos, 1.0, ngram_phrase, "exact")
                    continue
                
                # 2. Фонемное сравнение
                ref_phonemes = _to_phonemes(phrase_lower)
                if ngram_phonemes == ref_phonemes:
                    if best_match is None or 1.0 > best_match[1]:
                        best_match = (end_pos, 1.0, ngram_phrase, "phoneme")
                    continue
                
                phoneme_sim = _levenshtein_similarity(ngram_phonemes, ref_phonemes)
                if phoneme_sim >= phoneme_threshold:
                    if best_match is None or phoneme_sim > best_match[1]:
                        best_match = (end_pos, phoneme_sim, ngram_phrase, "phoneme")
                    continue
                
                # 3. Символьный Левенштейн
                char_sim = _levenshtein_similarity(ngram_phrase, phrase_lower)
                if char_sim >= lev_threshold:
                    if best_match is None or char_sim > best_match[1]:
                        best_match = (end_pos, char_sim, ngram_phrase, "levenshtein")
        
        if best_match:
            end_pos, similarity, matched_phrase, method = best_match
            # Создаем RecognizedCommand для листовой команды
            schema = CommandSchema(
                name=node.name,
                phrase_variations=node.phrase_variations,
                action=node.action,
                priority=node.priority
            )
            recognized = RecognizedCommand(
                schema=schema,
                matched_words=[matched_phrase],
                confidence=similarity
            )
            recognized._method = method  # type: ignore
            
            return NodeMatchResult(
                matched=True,
                end_pos=end_pos,
                leaves=[recognized],
                confidence=similarity,
                matched_words=words[start_pos:end_pos]
            )
        
        return NodeMatchResult(matched=False, end_pos=start_pos)
    
    def _match_sequence(self, node: SequenceCommand, words: List[str], start_pos: int) -> NodeMatchResult:
        """Сопоставить последовательную команду с токенами.
        
        Все дочерние узлы должны сопоставиться последовательно.
        
        Args:
            node: Последовательная команда.
            words: Список слов.
            start_pos: Начальная позиция.
        
        Returns:
            Результат сопоставления.
        """
        current_pos = start_pos
        all_leaves: List[RecognizedCommand] = []
        confidences: List[float] = []
        all_matched_words: List[str] = []
        
        for child in node.children:
            child_result = self._match_node(child, words, current_pos)
            
            if not child_result.matched:
                # Если хотя бы один дочерний узел не сопоставился, вся последовательность не подходит
                return NodeMatchResult(matched=False, end_pos=start_pos)
            
            all_leaves.extend(child_result.leaves)
            confidences.append(child_result.confidence)
            all_matched_words.extend(child_result.matched_words)
            current_pos = child_result.end_pos
        
        # Все дочерние узлы сопоставились успешно
        avg_confidence = sum(confidences) / len(confidences) if confidences else 0.0
        
        return NodeMatchResult(
            matched=True,
            end_pos=current_pos,
            leaves=all_leaves,
            confidence=avg_confidence,
            matched_words=all_matched_words
        )
    
    def _match_oneof(self, node: OneOfCommand, words: List[str], start_pos: int) -> NodeMatchResult:
        """Сопоставить команду с альтернативами.
        
        Хотя бы один дочерний узел должен сопоставиться.
        
        Args:
            node: Команда с альтернативами.
            words: Список слов.
            start_pos: Начальная позиция.
        
        Returns:
            Результат сопоставления (первый успешный).
        """
        for child in node.children:
            child_result = self._match_node(child, words, start_pos)
            
            if child_result.matched:
                # Возвращаем первый успешный результат
                return child_result
        
        # Ни один вариант не сопоставился
        return NodeMatchResult(matched=False, end_pos=start_pos)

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
