"""STT engine interface."""
from typing import Protocol, Callable
from src.domain.entities.recognition_result import RecognitionResult


class STTEngine(Protocol):
    """Протокол для движка распознавания речи (Speech-to-Text)."""
    
    def recognize(self, audio_data: bytes) -> RecognitionResult:
        """Распознать речь из аудио данных.
        
        Args:
            audio_data: Аудио данные в формате bytes.
        
        Returns:
            Результат распознавания.
        """
        ...
    
    def start_streaming(self, callback: Callable[[RecognitionResult], None]) -> None:
        """Начать потоковое распознавание.
        
        Args:
            callback: Функция обратного вызова для результатов распознавания.
        """
        ...
    
    def stop_streaming(self) -> None:
        """Остановить потоковое распознавание."""
        ...
    
    def finalize_utterance(self) -> None:
        """Принудительно завершить текущую фразу и получить финальный результат.
        
        Используется когда VAD определил конец речи, но STT ещё не вернул
        финальный результат. Вызывает callback с финальным результатом.
        """
        ...
    
    def is_streaming(self) -> bool:
        """Проверить, активно ли потоковое распознавание.
        
        Returns:
            True если распознавание активно, False иначе.
        """
        ...
