"""Stop listening use case."""
from src.application.interfaces.audio_capture import AudioCapture
from src.application.interfaces.stt_engine import STTEngine
import logging

logger = logging.getLogger(__name__)


class StopListeningUseCase:
    """Use case для остановки прослушивания микрофона."""
    
    def __init__(
        self,
        audio_capture: AudioCapture,
        stt_engine: STTEngine
    ):
        """Инициализация use case.
        
        Args:
            audio_capture: Интерфейс захвата аудио.
            stt_engine: Интерфейс STT движка.
        """
        self._audio_capture = audio_capture
        self._stt_engine = stt_engine
    
    def execute(self) -> None:
        """Остановить прослушивание микрофона."""
        try:
            if self._audio_capture.is_listening():
                self._audio_capture.stop()
            
            if self._stt_engine.is_streaming():
                self._stt_engine.stop_streaming()
            
            logger.info("Stopped listening")
        except Exception as e:
            logger.error(f"Error stopping listening: {e}", exc_info=True)
            raise
