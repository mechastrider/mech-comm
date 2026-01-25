"""Start listening use case."""
from typing import Callable, Optional
from src.application.interfaces.audio_capture import AudioCapture
from src.application.interfaces.stt_engine import STTEngine
from src.application.interfaces.voice_activity_detector import (
    VoiceActivityDetector,
    SpeechState
)
from src.domain.entities.recognition_result import RecognitionResult
import logging

logger = logging.getLogger(__name__)


class StartListeningUseCase:
    """Use case для начала прослушивания микрофона."""
    
    def __init__(
        self,
        audio_capture: AudioCapture,
        stt_engine: STTEngine,
        recognition_callback: Callable[[RecognitionResult], None],
        vad: Optional[VoiceActivityDetector] = None
    ):
        """Инициализация use case.
        
        Args:
            audio_capture: Интерфейс захвата аудио.
            stt_engine: Интерфейс STT движка.
            recognition_callback: Callback для результатов распознавания.
            vad: Детектор голосовой активности (опционально).
                 Если указан, аудио будет передаваться в STT только при детекции речи.
        """
        self._audio_capture = audio_capture
        self._stt_engine = stt_engine
        self._recognition_callback = recognition_callback
        self._vad = vad
    
    def execute(self) -> None:
        """Начать прослушивание микрофона."""
        if self._audio_capture.is_listening():
            logger.warning("Audio capture is already listening")
            return
        
        try:
            # Сбрасываем состояние VAD перед началом
            if self._vad:
                self._vad.reset()
            
            # Начинаем потоковое распознавание
            self._stt_engine.start_streaming(self._recognition_callback)
            
            # Начинаем захват аудио с callback для обработки
            def audio_callback(audio_data: bytes) -> None:
                """Обработчик аудио данных."""
                try:
                    if self._vad:
                        # Используем VAD для фильтрации
                        vad_result = self._vad.process(audio_data)
                        
                        # Передаём в STT только если есть данные для обработки
                        if vad_result.has_audio_to_process():
                            self._process_audio_to_stt(vad_result.audio_to_process)
                            
                            if vad_result.state == SpeechState.SPEECH_START:
                                logger.debug(f"VAD: speech started, sending {len(vad_result.audio_to_process)} bytes (with pre-buffer)")
                        
                        # При SPEECH_END финализируем распознавание
                        if vad_result.state == SpeechState.SPEECH_END:
                            logger.debug("VAD: speech ended, finalizing utterance")
                            self._finalize_stt()
                    else:
                        # Без VAD - передаём всё аудио напрямую
                        self._process_audio_to_stt(audio_data)
                except Exception as e:
                    logger.error(f"Error processing audio: {e}", exc_info=True)
            
            self._audio_capture.start(audio_callback)
            
            if self._vad:
                logger.info("Started listening with VAD filtering")
            else:
                logger.info("Started listening (no VAD)")
        except Exception as e:
            logger.error(f"Error starting listening: {e}", exc_info=True)
            raise
    
    def _process_audio_to_stt(self, audio_data: bytes) -> None:
        """Передать аудио данные в STT движок.
        
        Args:
            audio_data: Аудио данные для обработки.
        """
        # Для Vosk используем специальный метод process_audio_chunk
        if hasattr(self._stt_engine, 'process_audio_chunk'):
            self._stt_engine.process_audio_chunk(audio_data)
        else:
            # Для других движков используем стандартный метод recognize
            result = self._stt_engine.recognize(audio_data)
            if result.text.strip():  # Игнорируем пустые результаты
                self._recognition_callback(result)
    
    def _finalize_stt(self) -> None:
        """Принудительно завершить текущую фразу в STT.
        
        Вызывается когда VAD определил конец речи.
        """
        if hasattr(self._stt_engine, 'finalize_utterance'):
            self._stt_engine.finalize_utterance()
        else:
            logger.debug("STT engine does not support finalize_utterance")
