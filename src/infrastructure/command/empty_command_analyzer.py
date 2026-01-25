"""Empty command analyzer implementation (stub)."""
from typing import List
from src.application.interfaces.command_analyzer import CommandAnalyzer
from src.domain.entities.command import RecognizedCommand
import logging

logger = logging.getLogger(__name__)


class EmptyCommandAnalyzer:
    """Пустая реализация анализатора команд (заглушка).
    
    Всегда возвращает пустой список, не выполняя никакого анализа.
    """
    
    def analyze(self, words: List[str]) -> List[RecognizedCommand]:
        """Проанализировать список слов и извлечь команды.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Всегда возвращает пустой список (заглушка).
        """
        # Заглушка - ничего не делает
        logger.debug(f"EmptyCommandAnalyzer.analyze() called with words: {words}")
        return []
