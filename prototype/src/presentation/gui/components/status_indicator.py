"""Status indicator component."""
import customtkinter as ctk
from typing import Optional


class StatusIndicator(ctk.CTkFrame):
    """Индикатор статуса прослушивания."""
    
    def __init__(self, parent, **kwargs):
        """Инициализация индикатора.
        
        Args:
            parent: Родительский виджет.
            **kwargs: Дополнительные параметры для CTkFrame.
        """
        super().__init__(parent, **kwargs)
        
        # Метка статуса
        self._status_label = ctk.CTkLabel(
            self,
            text="Статус:",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        self._status_label.pack(side=ctk.LEFT, padx=10, pady=10)
        
        # Индикатор (круг)
        self._indicator = ctk.CTkLabel(
            self,
            text="●",
            font=ctk.CTkFont(size=24),
            text_color="gray"
        )
        self._indicator.pack(side=ctk.LEFT, padx=5)
        
        # Текст статуса
        self._status_text = ctk.CTkLabel(
            self,
            text="Остановлено",
            font=ctk.CTkFont(size=12)
        )
        self._status_text.pack(side=ctk.LEFT, padx=10)
        
        self.set_stopped()
    
    def set_listening(self) -> None:
        """Установить статус "Слушает"."""
        self._indicator.configure(text_color="green")
        self._status_text.configure(text="Слушает...")
    
    def set_stopped(self) -> None:
        """Установить статус "Остановлено"."""
        self._indicator.configure(text_color="gray")
        self._status_text.configure(text="Остановлено")
    
    def set_error(self) -> None:
        """Установить статус "Ошибка"."""
        self._indicator.configure(text_color="red")
        self._status_text.configure(text="Ошибка")
