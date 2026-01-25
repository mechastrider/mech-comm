"""Metrics collector for speech recognition."""
import time
from typing import Optional
from dataclasses import dataclass
import logging

logger = logging.getLogger(__name__)


@dataclass
class RecognitionMetrics:
    """Метрики распознавания речи."""
    
    latency_ms: float  # Задержка в миллисекундах
    speech_start_time: float  # Время начала речи (perf_counter)
    recognition_time: float  # Время получения результата (perf_counter)


class MetricsCollector:
    """Сборщик метрик для распознавания речи."""
    
    def __init__(self, threshold: float = 0.1, min_silence_duration: float = 0.5):
        """Инициализация сборщика метрик.
        
        Args:
            threshold: Пороговое значение уровня звука для определения начала речи.
            min_silence_duration: Минимальная длительность тишины (сек) для сброса состояния речи.
                                 Предотвращает перезапись времени начала при кратковременных падениях уровня.
        """
        self._threshold = threshold
        self._min_silence_duration = min_silence_duration
        self._speech_start_time: Optional[float] = None
        self._is_speaking = False
        self._silence_start_time: Optional[float] = None
    
    def on_audio_level(self, level: float) -> None:
        """Обработать уровень звука.
        
        Args:
            level: Уровень звука от 0.0 до 1.0+.
        """
        current_time = time.perf_counter()
        
        if not self._is_speaking:
            # Не говорим - проверяем начало речи
            if level >= self._threshold:
                # Начало речи - превышен порог
                self._speech_start_time = current_time
                self._is_speaking = True
                self._silence_start_time = None
                logger.info(f"Speech started (level={level:.3f}, threshold={self._threshold})")
        else:
            # Говорим - проверяем конец речи
            if level < self._threshold * 0.5:
                # Уровень упал ниже половины порога - начинаем отсчет тишины
                if self._silence_start_time is None:
                    self._silence_start_time = current_time
                
                # Проверяем, достаточно ли долго тишина
                silence_duration = current_time - self._silence_start_time
                if silence_duration >= self._min_silence_duration:
                    # Тишина достаточно долгая - считаем речь законченной
                    self._is_speaking = False
                    self._silence_start_time = None
                    logger.debug(f"Speech ended (level={level:.3f}, silence_duration={silence_duration:.2f}s)")
                    # НЕ сбрасываем _speech_start_time, чтобы можно было измерить задержку
            else:
                # Уровень снова поднялся - сбрасываем отсчет тишины
                self._silence_start_time = None
    
    def measure_latency(self) -> Optional[RecognitionMetrics]:
        """Измерить задержку распознавания.
        
        Returns:
            Метрики распознавания или None, если речь не была начата.
        """
        if self._speech_start_time is None:
            logger.debug("measure_latency called but speech_start_time is None")
            return None
        
        recognition_time = time.perf_counter()
        latency_seconds = recognition_time - self._speech_start_time
        latency_ms = latency_seconds * 1000.0
        
        metrics = RecognitionMetrics(
            latency_ms=latency_ms,
            speech_start_time=self._speech_start_time,
            recognition_time=recognition_time
        )
        
        logger.debug(f"Measured latency: {latency_ms:.2f} ms")
        
        # Сбрасываем время начала для следующего измерения
        self._speech_start_time = None
        self._is_speaking = False
        
        return metrics
    
    def reset(self) -> None:
        """Сбросить состояние сборщика метрик."""
        self._speech_start_time = None
        self._is_speaking = False
        self._silence_start_time = None
