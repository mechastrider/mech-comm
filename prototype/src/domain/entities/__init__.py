"""Domain entities."""
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.entities.command import (
    KeyPressAction,
    KeyHoldAction,
    CommandAction,
    CommandSchema,
    RecognizedCommand,
)

__all__ = [
    "RecognitionResult",
    "KeyPressAction",
    "KeyHoldAction",
    "CommandAction",
    "CommandSchema",
    "RecognizedCommand",
]
