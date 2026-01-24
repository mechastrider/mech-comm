"""Start listening use case."""
from typing import Callable
from src.application.interfaces.audio_capture import AudioCapture
from src.application.interfaces.stt_engine import STTEngine
from src.domain.entities.recognition_result import RecognitionResult
import logging

logger = logging.getLogger(__name__)


class StartListeningUseCase:
    """Use case для начала прослушивания микрофона."""
    
    def __init__(
        self,
        audio_capture: AudioCapture,
        stt_engine: STTEngine,
        recognition_callback: Callable[[RecognitionResult], None]
    ):
        """Инициализация use case.
        
        Args:
            audio_capture: Интерфейс захвата аудио.
            stt_engine: Интерфейс STT движка.
            recognition_callback: Callback для результатов распознавания.
        """
        self._audio_capture = audio_capture
        self._stt_engine = stt_engine
        self._recognition_callback = recognition_callback
    
    def execute(self) -> None:
        """Начать прослушивание микрофона."""
        if self._audio_capture.is_listening():
            logger.warning("Audio capture is already listening")
            return
        
        try:
            # Начинаем потоковое распознавание
            self._stt_engine.start_streaming(self._recognition_callback)
            
            # Начинаем захват аудио с callback для обработки
            def audio_callback(audio_data: bytes) -> None:
                """Обработчик аудио данных."""
                try:
                    # Для Vosk используем специальный метод process_audio_chunk
                    if hasattr(self._stt_engine, 'process_audio_chunk'):
                        self._stt_engine.process_audio_chunk(audio_data)
                    else:
                        # Для других движков используем стандартный метод recognize
                        result = self._stt_engine.recognize(audio_data)
                        if result.text.strip():  # Игнорируем пустые результаты
                            self._recognition_callback(result)
                except Exception as e:
                    logger.error(f"Error recognizing audio: {e}", exc_info=True)
            
            self._audio_capture.start(audio_callback)
            logger.info("Started listening")
        except Exception as e:
            logger.error(f"Error starting listening: {e}", exc_info=True)
            raise
