"""Command analyzer interface."""
from typing import Protocol, Optional, List


class CommandAnalyzer(Protocol):
    """Протокол для анализатора команд из распознанных слов."""
    
    def analyze(self, words: List[str]) -> Optional[str]:
        """Проанализировать список слов и извлечь команду.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Строка команды или None, если команда не распознана.
        """
        ...
