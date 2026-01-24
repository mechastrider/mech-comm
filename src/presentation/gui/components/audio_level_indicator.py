"""Audio level indicator component."""
import customtkinter as ctk


class AudioLevelIndicator(ctk.CTkFrame):
    """Индикатор уровня записи микрофона."""
    
    def __init__(self, parent, **kwargs):
        """Инициализация индикатора уровня.
        
        Args:
            parent: Родительский виджет.
            **kwargs: Дополнительные параметры для CTkFrame.
        """
        super().__init__(parent, **kwargs)
        
        # Метка
        label = ctk.CTkLabel(
            self,
            text="Уровень записи:",
            font=ctk.CTkFont(size=12)
        )
        label.pack(side=ctk.LEFT, padx=(10, 5), pady=10)
        
        # Прогресс-бар для уровня
        self._progress_bar = ctk.CTkProgressBar(
            self,
            width=300,
            height=20,
            progress_color="green"
        )
        self._progress_bar.pack(side=ctk.LEFT, padx=5, pady=10)
        self._progress_bar.set(0)
        
        # Метка уровня в процентах
        self._level_label = ctk.CTkLabel(
            self,
            text="0%",
            font=ctk.CTkFont(size=11),
            width=40
        )
        self._level_label.pack(side=ctk.LEFT, padx=(5, 10), pady=10)
    
    def update_level(self, level: float) -> None:
        """Обновить уровень записи.
        
        Args:
            level: Уровень от 0.0 до 1.0 (или больше для перегрузки).
        """
        # Ограничиваем уровень до максимума 1.0 для прогресс-бара
        display_level = min(level, 1.0)
        self._progress_bar.set(display_level)
        
        # Вычисляем процент
        percentage = int(level * 100)
        self._level_label.configure(text=f"{percentage}%")
        
        # Меняем цвет в зависимости от уровня
        if level < 0.3:
            color = "green"
        elif level < 0.7:
            color = "yellow"
        elif level < 0.95:
            color = "orange"
        else:
            color = "red"  # Перегрузка
        
        self._progress_bar.configure(progress_color=color)
    
    def reset(self) -> None:
        """Сбросить индикатор уровня."""
        self._progress_bar.set(0)
        self._level_label.configure(text="0%")
        self._progress_bar.configure(progress_color="green")
