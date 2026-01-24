"""Empty command analyzer implementation (stub)."""
from typing import Optional, List
from src.application.interfaces.command_analyzer import CommandAnalyzer
import logging

logger = logging.getLogger(__name__)


class EmptyCommandAnalyzer:
    """Пустая реализация анализатора команд (заглушка).
    
    Всегда возвращает None, не выполняя никакого анализа.
    """
    
    def analyze(self, words: List[str]) -> Optional[str]:
        """Проанализировать список слов и извлечь команду.
        
        Args:
            words: Список распознанных слов.
        
        Returns:
            Всегда возвращает None (заглушка).
        """
        # Заглушка - ничего не делает
        logger.debug(f"EmptyCommandAnalyzer.analyze() called with words: {words}")
        return None
