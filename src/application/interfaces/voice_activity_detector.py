"""Voice Activity Detector interface."""
from typing import Protocol, Callable, Optional
from dataclasses import dataclass, field
from enum import Enum


class SpeechState(Enum):
    """Состояние голосовой активности."""
    SILENCE = "silence"
    SPEECH_START = "speech_start"
    SPEECH = "speech"
    SPEECH_END = "speech_end"


@dataclass
class VADResult:
    """Результат обработки аудио детектором голосовой активности.
    
    Attributes:
        state: Текущее состояние голосовой активности.
        audio_data: Оригинальные входные аудио данные.
        audio_to_process: Аудио данные для передачи в STT.
                         При SPEECH_START включает pre-buffer для захвата начала речи.
                         При SILENCE - пустой bytes.
        probability: Вероятность речи 0.0-1.0.
    """
    
    state: SpeechState
    audio_data: bytes
    audio_to_process: bytes  # данные для отправки в STT (с pre-buffer)
    probability: float  # вероятность речи 0.0-1.0
    
    def is_speech(self) -> bool:
        """Проверить, является ли текущее состояние речью.
        
        Returns:
            True если состояние SPEECH_START или SPEECH.
        """
        return self.state in (SpeechState.SPEECH_START, SpeechState.SPEECH)
    
    def has_audio_to_process(self) -> bool:
        """Проверить, есть ли аудио данные для обработки STT.
        
        Returns:
            True если есть данные для STT.
        """
        return len(self.audio_to_process) > 0


class VoiceActivityDetector(Protocol):
    """Протокол для детектора голосовой активности (VAD)."""
    
    def process(self, audio_data: bytes) -> VADResult:
        """Обработать аудио чанк и определить наличие речи.
        
        Args:
            audio_data: Аудио данные в формате bytes (16-bit PCM).
        
        Returns:
            Результат детекции голосовой активности.
        """
        ...
    
    def reset(self) -> None:
        """Сбросить внутреннее состояние детектора."""
        ...
    
    def set_state_callback(self, callback: Optional[Callable[[SpeechState], None]]) -> None:
        """Установить callback для уведомления об изменении состояния.
        
        Args:
            callback: Функция обратного вызова, вызываемая при изменении состояния.
                     None для отключения уведомлений.
        """
        ...
    
    def is_speech_active(self) -> bool:
        """Проверить, активна ли речь в данный момент.
        
        Returns:
            True если детектирована речь, False иначе.
        """
        ...
