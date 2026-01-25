"""Recognition metrics component for VAD-based measurements."""
import customtkinter as ctk
from src.infrastructure.metrics.metrics_collector import RecognitionMetrics
import logging

logger = logging.getLogger(__name__)


class RecognitionMetricsDisplay(ctk.CTkFrame):
    """Компонент для отображения метрик распознавания речи на основе VAD.
    
    Отображает две метрики:
    - Задержка от начала речи (SPEECH_START) до результата
    - Задержка от конца речи (SPEECH_END) до результата
    """
    
    def __init__(self, parent, **kwargs):
        """Инициализация компонента метрик.
        
        Args:
            parent: Родительский виджет.
            **kwargs: Дополнительные параметры для CTkFrame.
        """
        super().__init__(parent, **kwargs)
        
        # Метка заголовка
        header = ctk.CTkLabel(
            self,
            text="Метрики:",
            font=ctk.CTkFont(size=12, weight="bold")
        )
        header.pack(side=ctk.LEFT, padx=(10, 5), pady=10)
        
        # Метка задержки от начала речи
        self._latency_start_label = ctk.CTkLabel(
            self,
            text="От начала: --",
            font=ctk.CTkFont(size=11)
        )
        self._latency_start_label.pack(side=ctk.LEFT, padx=5, pady=10)
        
        # Разделитель
        separator = ctk.CTkLabel(
            self,
            text="|",
            font=ctk.CTkFont(size=11),
            text_color="gray"
        )
        separator.pack(side=ctk.LEFT, padx=2, pady=10)
        
        # Метка задержки от конца речи
        self._latency_end_label = ctk.CTkLabel(
            self,
            text="От конца: --",
            font=ctk.CTkFont(size=11)
        )
        self._latency_end_label.pack(side=ctk.LEFT, padx=5, pady=10)
    
    def update_metrics(self, metrics: RecognitionMetrics) -> None:
        """Обновить отображаемые метрики.
        
        Args:
            metrics: Метрики распознавания.
        """
        start_text = f"От начала: {metrics.latency_from_start_ms:.0f} мс"
        end_text = f"От конца: {metrics.latency_from_end_ms:.0f} мс"
        
        self._latency_start_label.configure(text=start_text)
        self._latency_end_label.configure(text=end_text)
        
        logger.debug(
            f"Metrics display updated: from_start={metrics.latency_from_start_ms:.0f}ms, "
            f"from_end={metrics.latency_from_end_ms:.0f}ms"
        )
    
    def reset(self) -> None:
        """Сбросить отображение метрик."""
        self._latency_start_label.configure(text="От начала: --")
        self._latency_end_label.configure(text="От конца: --")
