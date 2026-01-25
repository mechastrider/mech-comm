"""Command analyzer interface."""
from typing import Protocol, List

from src.domain.entities.command import RecognizedCommand


class CommandAnalyzer(Protocol):
    """Протокол для анализатора команд из распознанных слов."""
    
    def analyze(self, words: List[str]) -> List[RecognizedCommand]:
        """Проанализировать список слов и извлечь команды.
        
        Анализатор последовательно проверяет слова и сопоставляет их
        с эталонными ключевыми словами команд. При превышении порога
        семантической близости команда считается распознанной,
        сопоставленные слова исключаются из дальнейшего анализа.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Список распознанных команд. Пустой список, если команды
            не распознаны.
        """
        ...
