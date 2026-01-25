"""Recognition metrics component."""
import customtkinter as ctk
from src.infrastructure.metrics.metrics_collector import RecognitionMetrics
import logging

logger = logging.getLogger(__name__)


class RecognitionMetricsDisplay(ctk.CTkFrame):
    """Компонент для отображения метрик распознавания речи."""
    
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
            text="Метрики распознавания:",
            font=ctk.CTkFont(size=12, weight="bold")
        )
        header.pack(side=ctk.LEFT, padx=(10, 5), pady=10)
        
        # Метка задержки
        self._latency_label = ctk.CTkLabel(
            self,
            text="Задержка: --",
            font=ctk.CTkFont(size=11)
        )
        self._latency_label.pack(side=ctk.LEFT, padx=5, pady=10)
    
    def update_metrics(self, metrics: RecognitionMetrics) -> None:
        """Обновить отображаемые метрики.
        
        Args:
            metrics: Метрики распознавания.
        """
        latency_text = f"Задержка: {metrics.latency_ms:.1f} мс"
        self._latency_label.configure(text=latency_text)
        logger.debug(f"Metrics display updated: {metrics.latency_ms:.2f} ms")
    
    def reset(self) -> None:
        """Сбросить отображение метрик."""
        self._latency_label.configure(text="Задержка: --")
