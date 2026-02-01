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


@dataclass
class SystemAction:
    """Системное действие (без клавиатуры): disable_mechcomm, enable_mechcomm, disable_microphone."""

    action_id: str

    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.action_id or not self.action_id.strip():
            raise ValueError("action_id cannot be empty")


# Тип для действия команды
CommandAction = Union[KeyPressAction, KeyHoldAction, SystemAction]


@dataclass
class CommandSchema:
    """Схема команды для распознавания.
    
    Attributes:
        name: Название команды для идентификации и логирования.
        phrase_variations: Фразовые вариации команды (например, ["открыть огонь", "атаковать"]).
        action: Действие, которое выполняется при распознавании команды.
        negative_context: Слова/фразы, при наличии которых команда не срабатывает.
        priority: Приоритет команды при разрешении конфликтов (выше = важнее).
    """
    
    name: str
    phrase_variations: List[str]
    action: CommandAction
    negative_context: List[str] = field(default_factory=list)
    priority: int = 0
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.name:
            raise ValueError("Command name cannot be empty")
        if not self.phrase_variations:
            raise ValueError("phrase_variations must be provided")
        for phrase in self.phrase_variations:
            if not phrase or not str(phrase).strip():
                raise ValueError("Each phrase variation must be a non-empty string")
        if self.priority < 0:
            raise ValueError("Priority must be non-negative")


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
