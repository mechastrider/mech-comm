"""Metrics collector for VAD-based speech recognition."""
import time
from typing import Optional
from dataclasses import dataclass
import logging

logger = logging.getLogger(__name__)


@dataclass
class RecognitionMetrics:
    """Метрики распознавания речи на основе VAD.
    
    Attributes:
        latency_from_start_ms: Задержка от SPEECH_START до результата распознавания (мс).
        latency_from_end_ms: Задержка от SPEECH_END до результата распознавания (мс).
        speech_start_time: Время начала речи (perf_counter).
        speech_end_time: Время конца речи (perf_counter).
        recognition_time: Время получения результата (perf_counter).
    """
    
    latency_from_start_ms: float  # От SPEECH_START до результата
    latency_from_end_ms: float    # От SPEECH_END до результата
    speech_start_time: float      # Время SPEECH_START (perf_counter)
    speech_end_time: float        # Время SPEECH_END (perf_counter)
    recognition_time: float       # Время получения результата (perf_counter)


class MetricsCollector:
    """Сборщик метрик распознавания речи на основе VAD событий.
    
    Метрики привязаны к событиям VAD:
    - SPEECH_START: начало речи
    - SPEECH_END: конец речи
    
    Измеряемые метрики:
    - latency_from_start_ms: от начала речи до результата распознавания
    - latency_from_end_ms: от конца речи до результата распознавания
    """
    
    def __init__(self):
        """Инициализация сборщика метрик."""
        self._speech_start_time: Optional[float] = None
        self._speech_end_time: Optional[float] = None
    
    def on_speech_start(self) -> None:
        """Обработать событие начала речи (SPEECH_START от VAD)."""
        self._speech_start_time = time.perf_counter()
        self._speech_end_time = None  # Сбрасываем время конца для новой фразы
        logger.debug(f"Metrics: speech started at {self._speech_start_time:.3f}")
    
    def on_speech_end(self) -> None:
        """Обработать событие конца речи (SPEECH_END от VAD)."""
        self._speech_end_time = time.perf_counter()
        logger.debug(f"Metrics: speech ended at {self._speech_end_time:.3f}")
    
    def measure_latency(self) -> Optional[RecognitionMetrics]:
        """Измерить задержки распознавания.
        
        Вызывается при получении финального результата распознавания.
        
        Returns:
            Метрики распознавания или None, если нет данных для измерения.
        """
        if self._speech_start_time is None:
            logger.debug("measure_latency: speech_start_time is None")
            return None
        
        if self._speech_end_time is None:
            logger.debug("measure_latency: speech_end_time is None")
            return None
        
        recognition_time = time.perf_counter()
        
        latency_from_start = (recognition_time - self._speech_start_time) * 1000.0
        latency_from_end = (recognition_time - self._speech_end_time) * 1000.0
        
        metrics = RecognitionMetrics(
            latency_from_start_ms=latency_from_start,
            latency_from_end_ms=latency_from_end,
            speech_start_time=self._speech_start_time,
            speech_end_time=self._speech_end_time,
            recognition_time=recognition_time
        )
        
        logger.debug(
            f"Measured latency: from_start={latency_from_start:.1f}ms, "
            f"from_end={latency_from_end:.1f}ms"
        )
        
        # Сбрасываем состояние для следующей фразы
        self._speech_start_time = None
        self._speech_end_time = None
        
        return metrics
    
    def reset(self) -> None:
        """Сбросить состояние сборщика метрик."""
        self._speech_start_time = None
        self._speech_end_time = None
        logger.debug("Metrics collector reset")
