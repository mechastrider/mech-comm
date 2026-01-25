"""Command entities for voice command recognition."""
from dataclasses import dataclass, field
from typing import List, Union


@dataclass
class KeyPressAction:
    """Действие однократного нажатия клавиши."""
    
    key: str  # Клавиша для нажатия
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.key:
            raise ValueError("Key cannot be empty")


@dataclass
class KeyHoldAction:
    """Действие удержания клавиши в течение указанного времени."""
    
    key: str  # Клавиша для удержания
    duration_ms: int  # Длительность удержания в миллисекундах
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.key:
            raise ValueError("Key cannot be empty")
        if self.duration_ms <= 0:
            raise ValueError("Duration must be positive")


# Тип для действия команды
CommandAction = Union[KeyPressAction, KeyHoldAction]


@dataclass
class CommandSchema:
    """Схема команды для распознавания.
    
    Attributes:
        name: Название команды для идентификации и логирования.
        keyword_variations: Списки вариаций ключевых слов.
            Каждый внутренний список - это набор слов, которые должны
            присутствовать вместе для активации команды.
        action: Действие, которое выполняется при распознавании команды.
    """
    
    name: str
    keyword_variations: List[List[str]]
    action: CommandAction
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.name:
            raise ValueError("Command name cannot be empty")
        if not self.keyword_variations:
            raise ValueError("Keyword variations cannot be empty")
        for variation in self.keyword_variations:
            if not variation:
                raise ValueError("Each keyword variation must contain at least one word")


@dataclass
class RecognizedCommand:
    """Распознанная команда.
    
    Attributes:
        schema: Схема команды, которая была распознана.
        matched_words: Слова из входного потока, которые были сопоставлены.
        confidence: Уверенность сопоставления (0.0 - 1.0).
        matched_variation_index: Индекс сопоставленной вариации ключевых слов.
    """
    
    schema: CommandSchema
    matched_words: List[str] = field(default_factory=list)
    confidence: float = 0.0
    matched_variation_index: int = 0
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not 0.0 <= self.confidence <= 1.0:
            raise ValueError("Confidence must be between 0.0 and 1.0")
