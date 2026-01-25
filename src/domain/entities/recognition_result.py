"""Recognition result entity."""
from dataclasses import dataclass, field
from datetime import datetime
from typing import List


@dataclass
class RecognitionResult:
    """Результат распознавания речи."""
    
    text: str
    confidence: float
    timestamp: datetime
    words: List[str] = field(default_factory=list)
    is_final: bool = False  # Является ли результат финальным
    
    def __post_init__(self) -> None:
        """Инициализация после создания объекта."""
        if self.timestamp is None:
            self.timestamp = datetime.now()
