"""Command entities for voice command recognition."""
from dataclasses import dataclass, field
from typing import List, Union, Optional
from abc import ABC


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
        priority: Приоритет команды при разрешении конфликтов (выше = важнее).
    """
    
    name: str
    phrase_variations: List[str]
    action: CommandAction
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


# ============================================================================
# Compound Command Hierarchy (for sequence and oneOf command types)
# ============================================================================


@dataclass
class CommandNode(ABC):
    """Базовый класс для узлов дерева команд.
    
    Attributes:
        name: Название узла команды для идентификации.
        type: Тип команды ("command", "sequence", "oneOf").
    """
    
    name: str
    type: str
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not self.name:
            raise ValueError("Command node name cannot be empty")
        if self.type not in ("command", "sequence", "oneOf"):
            raise ValueError(f"Invalid command type: {self.type}")


@dataclass
class LeafCommand(CommandNode):
    """Простая команда с фразовыми вариациями (type='command').
    
    Attributes:
        name: Название команды.
        type: Тип команды (всегда "command").
        phrase_variations: Фразовые вариации команды.
        action: Действие, которое выполняется при распознавании.
        priority: Приоритет команды при разрешении конфликтов.
    """
    
    phrase_variations: List[str] = field(default_factory=list)
    action: Optional[CommandAction] = None
    priority: int = 0
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        super().__post_init__()
        if self.type != "command":
            raise ValueError("LeafCommand must have type='command'")
        if not self.phrase_variations:
            raise ValueError("phrase_variations must be provided")
        for phrase in self.phrase_variations:
            if not phrase or not str(phrase).strip():
                raise ValueError("Each phrase variation must be a non-empty string")
        if self.action is None:
            raise ValueError("action must be provided")
        if self.priority < 0:
            raise ValueError("Priority must be non-negative")


@dataclass
class SequenceCommand(CommandNode):
    """Последовательность команд, которые должны все совпасть (type='sequence').
    
    Attributes:
        name: Название последовательности.
        type: Тип команды (всегда "sequence").
        children: Список дочерних узлов команд, которые должны совпасть последовательно.
    """
    
    children: List[CommandNode] = field(default_factory=list)
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        super().__post_init__()
        if self.type != "sequence":
            raise ValueError("SequenceCommand must have type='sequence'")
        if not self.children:
            raise ValueError("children must be provided")


@dataclass
class OneOfCommand(CommandNode):
    """Альтернативные команды, где одна должна совпасть (type='oneOf').
    
    Attributes:
        name: Название группы альтернатив.
        type: Тип команды (всегда "oneOf").
        children: Список дочерних узлов команд, где один должен совпасть.
    """
    
    children: List[CommandNode] = field(default_factory=list)
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        super().__post_init__()
        if self.type != "oneOf":
            raise ValueError("OneOfCommand must have type='oneOf'")
        if not self.children:
            raise ValueError("children must be provided")


@dataclass
class CompoundRecognizedCommand:
    """Результат сопоставления составного дерева команд.
    
    Attributes:
        root: Корневой узел сопоставленного дерева команд.
        matched_leaves: Все сопоставленные листовые команды в порядке.
        total_confidence: Общая уверенность сопоставления (0.0 - 1.0).
        matched_words: Все слова, которые были сопоставлены.
    """
    
    root: CommandNode
    matched_leaves: List[RecognizedCommand] = field(default_factory=list)
    total_confidence: float = 0.0
    matched_words: List[str] = field(default_factory=list)
    
    def __post_init__(self) -> None:
        """Валидация после создания."""
        if not 0.0 <= self.total_confidence <= 1.0:
            raise ValueError("Confidence must be between 0.0 and 1.0")


# ============================================================================
# Display Helper Functions
# ============================================================================


def get_command_display_info(
    cmd: Union[RecognizedCommand, CompoundRecognizedCommand]
) -> tuple[str, List[str], float, bool]:
    """Получить информацию для отображения команды в UI.
    
    Инкапсулирует различия между RecognizedCommand и CompoundRecognizedCommand,
    предоставляя единый интерфейс для UI компонентов.
    
    Args:
        cmd: Распознанная команда (простая или составная).
    
    Returns:
        Кортеж (name, matched_words, confidence, is_system_action):
        - name: Название команды для отображения (для составных включает листья в скобках)
        - matched_words: Список сопоставленных слов
        - confidence: Уверенность распознавания (0.0 - 1.0)
        - is_system_action: True если команда содержит системное действие
    """
    if isinstance(cmd, CompoundRecognizedCommand):
        # Для составных команд формируем name с листьями в скобках
        leaf_names = [leaf.schema.name for leaf in cmd.matched_leaves]
        name = f"{cmd.root.name} ({', '.join(leaf_names)})"
        matched_words = cmd.matched_words
        confidence = cmd.total_confidence
        
        # Проверяем, есть ли системные действия среди листьев
        is_system_action = any(
            isinstance(leaf.schema.action, SystemAction)
            for leaf in cmd.matched_leaves
        )
        
        return (name, matched_words, confidence, is_system_action)
    else:
        # Для простых команд
        name = cmd.schema.name
        matched_words = cmd.matched_words
        confidence = cmd.confidence
        is_system_action = isinstance(cmd.schema.action, SystemAction)
        
        return (name, matched_words, confidence, is_system_action)
