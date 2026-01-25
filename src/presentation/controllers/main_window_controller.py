"""Main window controller."""
from typing import Optional, Callable
from src.application.use_cases.start_listening_use_case import StartListeningUseCase
from src.application.use_cases.stop_listening_use_case import StopListeningUseCase
from src.application.interfaces.audio_capture import AudioCapture
from src.application.interfaces.stt_engine import STTEngine
from src.application.interfaces.voice_activity_detector import (
    VoiceActivityDetector,
    SpeechState
)
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.repositories.config_repository import ConfigRepository
from src.infrastructure.metrics.metrics_collector import MetricsCollector
import logging

logger = logging.getLogger(__name__)


class MainWindowController:
    """Контроллер главного окна."""
    
    def __init__(
        self,
        start_listening_use_case: StartListeningUseCase,
        stop_listening_use_case: StopListeningUseCase,
        audio_capture: AudioCapture,
        stt_engine: STTEngine,
        config_repository: ConfigRepository,
        metrics_collector: Optional[MetricsCollector] = None,
        vad: Optional[VoiceActivityDetector] = None
    ):
        """Инициализация контроллера.
        
        Args:
            start_listening_use_case: Use case для начала прослушивания.
            stop_listening_use_case: Use case для остановки прослушивания.
            audio_capture: Интерфейс захвата аудио.
            stt_engine: STT движок.
            config_repository: Репозиторий конфигурации.
            metrics_collector: Сборщик метрик (опционально).
            vad: Детектор голосовой активности (опционально).
        """
        self._start_listening_use_case = start_listening_use_case
        self._stop_listening_use_case = stop_listening_use_case
        self._audio_capture = audio_capture
        self._stt_engine = stt_engine
        self._config_repository = config_repository
        self._metrics_collector = metrics_collector
        self._vad = vad
        
        self._is_listening = False
        self._recognition_callback: Optional[callable] = None
        self._level_callback: Optional[callable] = None
        self._metrics_callback: Optional[callable] = None
        self._vad_state_callback: Optional[Callable[[SpeechState], None]] = None
    
    def set_recognition_callback(self, callback: callable) -> None:
        """Установить callback для результатов распознавания.
        
        Args:
            callback: Функция обратного вызова.
        """
        self._recognition_callback = callback
    
    def set_level_callback(self, callback: callable) -> None:
        """Установить callback для уровня громкости аудио.
        
        Args:
            callback: Функция обратного вызова с уровнем громкости (float).
        """
        self._level_callback = callback
        
        # Создаем комбинированный callback для уровня и метрик
        def combined_level_callback(level: float) -> None:
            # Передаем уровень в GUI
            if self._level_callback:
                self._level_callback(level)
            
            # Передаем уровень в metrics collector
            if self._metrics_collector:
                self._metrics_collector.on_audio_level(level)
            else:
                logger.warning("Metrics collector is None in combined_level_callback")
        
        # Устанавливаем комбинированный callback в audio_capture
        if hasattr(self._audio_capture, 'set_level_callback'):
            self._audio_capture.set_level_callback(combined_level_callback)
            logger.debug(f"Level callback set, metrics_collector={'present' if self._metrics_collector else 'None'}")
        else:
            logger.warning("Audio capture does not support set_level_callback")
    
    def set_metrics_callback(self, callback: callable) -> None:
        """Установить callback для метрик распознавания.
        
        Args:
            callback: Функция обратного вызова с метриками.
        """
        self._metrics_callback = callback
    
    def set_vad_state_callback(self, callback: Optional[Callable[[SpeechState], None]]) -> None:
        """Установить callback для изменения состояния VAD.
        
        Args:
            callback: Функция обратного вызова с состоянием SpeechState.
                     None для отключения уведомлений.
        """
        self._vad_state_callback = callback
        
        # Устанавливаем callback в VAD
        if self._vad:
            self._vad.set_state_callback(self._on_vad_state_change)
            logger.debug("VAD state callback set")
    
    def _on_vad_state_change(self, state: SpeechState) -> None:
        """Внутренний обработчик изменения состояния VAD.
        
        Args:
            state: Новое состояние VAD.
        """
        if self._vad_state_callback:
            try:
                self._vad_state_callback(state)
            except Exception as e:
                logger.error(f"Error in VAD state callback: {e}", exc_info=True)
    
    def has_vad(self) -> bool:
        """Проверить, доступен ли VAD.
        
        Returns:
            True если VAD инициализирован, False иначе.
        """
        return self._vad is not None
    
    def toggle_listening(self) -> bool:
        """Переключить состояние прослушивания.
        
        Returns:
            True если прослушивание активно, False иначе.
        """
        if self._is_listening:
            self.stop_listening()
        else:
            self.start_listening()
        
        return self._is_listening
    
    def start_listening(self) -> None:
        """Начать прослушивание."""
        if self._is_listening:
            return
        
        try:
            # Создаем use case с VAD (если доступен)
            start_use_case = StartListeningUseCase(
                self._audio_capture,
                self._stt_engine,
                self._on_recognition,
                vad=self._vad
            )
            start_use_case.execute()
            
            self._is_listening = True
            logger.info(f"Started listening (VAD={'enabled' if self._vad else 'disabled'})")
        except Exception as e:
            logger.error(f"Error starting listening: {e}", exc_info=True)
            self._is_listening = False
            raise
    
    def stop_listening(self) -> None:
        """Остановить прослушивание."""
        if not self._is_listening:
            return
        
        try:
            self._stop_listening_use_case.execute()
            self._is_listening = False
            
            # Сбрасываем метрики при остановке
            if self._metrics_collector:
                self._metrics_collector.reset()
            
            # Сбрасываем VAD и уведомляем GUI
            if self._vad:
                self._vad.reset()
                # Уведомляем GUI что VAD перешёл в состояние тишины
                if self._vad_state_callback:
                    self._vad_state_callback(SpeechState.SILENCE)
            
            logger.info("Stopped listening")
        except Exception as e:
            logger.error(f"Error stopping listening: {e}", exc_info=True)
            raise
    
    def is_listening(self) -> bool:
        """Проверить, активно ли прослушивание.
        
        Returns:
            True если прослушивание активно, False иначе.
        """
        return self._is_listening
    
    def get_audio_devices(self):
        """Получить список аудио устройств.
        
        Returns:
            Список доступных устройств.
        """
        return self._audio_capture.get_devices()
    
    def get_current_device_index(self) -> Optional[int]:
        """Получить текущий индекс устройства.
        
        Returns:
            Индекс устройства или None.
        """
        return self._config_repository.get_audio_device()
    
    def save_audio_device(self, device_index: Optional[int]) -> None:
        """Сохранить индекс аудио устройства.
        
        Args:
            device_index: Индекс устройства или None.
        """
        self._config_repository.save_audio_device(device_index)
        
        # Обновляем устройство в audio capture
        if not self._is_listening:
            self._audio_capture.set_device(device_index)
    
    def _on_recognition(self, result: RecognitionResult) -> None:
        """Обработчик результатов распознавания.
        
        Args:
            result: Результат распознавания.
        """
        logger.debug(f"Recognition result received: is_final={result.is_final}, text='{result.text}', has_metrics_collector={self._metrics_collector is not None}")
        
        # Измеряем задержку распознавания только для финальных результатов с текстом
        if self._metrics_collector and result.is_final and result.text.strip():
            metrics = self._metrics_collector.measure_latency()
            if metrics:
                logger.info(f"Recognition latency: {metrics.latency_ms:.2f} ms (text: '{result.text}')")
                if self._metrics_callback:
                    try:
                        self._metrics_callback(metrics)
                    except Exception as e:
                        logger.error(f"Error in metrics callback: {e}", exc_info=True)
            else:
                logger.warning(f"Final recognition result received but no metrics (text: '{result.text}', speech_start_time was None)")
        
        if self._recognition_callback:
            try:
                self._recognition_callback(result)
            except Exception as e:
                logger.error(f"Error in recognition callback: {e}", exc_info=True)
