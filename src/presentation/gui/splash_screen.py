"""Splash screen for application loading."""
import customtkinter as ctk
from typing import Optional, Callable
import threading
import logging
import traceback

logger = logging.getLogger(__name__)


class SplashScreen(ctk.CTk):
    """Splash-экран загрузки приложения."""
    
    def __init__(self):
        """Инициализация splash-экрана."""
        super().__init__()
        
        self._dot_count = 0
        self._is_loading = True
        self._load_error: Optional[str] = None
        self._load_result = None
        self._animation_after_id: Optional[str] = None
        
        # Настройка окна
        self.title("MechComm")
        
        # Размеры окна
        width = 400
        height = 250
        
        self.geometry(f"{width}x{height}")
        self.resizable(False, False)
        
        # Центрирование окна на экране
        self.update_idletasks()
        x = (self.winfo_screenwidth() // 2) - (width // 2)
        y = (self.winfo_screenheight() // 2) - (height // 2)
        self.geometry(f"{width}x{height}+{x}+{y}")
        
        # Убираем стандартную рамку окна
        self.overrideredirect(True)
        
        # Настройка темы
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")
        
        # Основной контейнер с рамкой
        main_frame = ctk.CTkFrame(self, corner_radius=10, border_width=2)
        main_frame.pack(fill="both", expand=True, padx=2, pady=2)
        
        # Заголовок
        title_label = ctk.CTkLabel(
            main_frame,
            text="MechComm",
            font=ctk.CTkFont(size=28, weight="bold")
        )
        title_label.pack(pady=(40, 10))
        
        # Подзаголовок
        subtitle_label = ctk.CTkLabel(
            main_frame,
            text="Голосовое управление для игр",
            font=ctk.CTkFont(size=12),
            text_color="gray"
        )
        subtitle_label.pack(pady=(0, 25))
        
        # Текст загрузки с анимацией
        self._loading_label = ctk.CTkLabel(
            main_frame,
            text="Инициализация",
            font=ctk.CTkFont(size=14)
        )
        self._loading_label.pack(pady=(10, 5))
        
        # Статус загрузки
        self._status_label = ctk.CTkLabel(
            main_frame,
            text="Загрузка модели распознавания речи...",
            font=ctk.CTkFont(size=11),
            text_color="gray"
        )
        self._status_label.pack(pady=(0, 30))
        
        # Запуск анимации
        self._animate_dots()
    
    def report_callback_exception(self, exc_type, exc_value, exc_tb) -> None:  # type: ignore[override]
        """Глобальный перехватчик ошибок Tkinter callback'ов для splash-экрана."""
        try:
            logger.error(
                "Tkinter callback exception (splash)",
                exc_info=(exc_type, exc_value, exc_tb),
            )
        except Exception:
            # Не даём обработчику ошибок самоуничтожиться
            pass
    
    def _animate_dots(self) -> None:
        """Анимация точек загрузки."""
        if not self._is_loading:
            return
        
        try:
            self._dot_count = (self._dot_count + 1) % 4
            dots = "." * self._dot_count
            if self._loading_label.winfo_exists():
                self._loading_label.configure(text=f"Инициализация{dots}")
            
            # Повторяем каждые 400мс, сохраняя ID для отмены
            self._animation_after_id = self.after(400, self._animate_dots)
        except Exception:
            # Окно уже уничтожено
            pass
    
    def set_status(self, status: str) -> None:
        """Установить текст статуса.
        
        Args:
            status: Текст статуса загрузки.
        """
        try:
            if self._status_label.winfo_exists():
                self._status_label.configure(text=status)
        except Exception:
            # Окно уже уничтожено
            pass
    
    def _stop_animation(self) -> None:
        """Остановить анимацию и отменить запланированные callbacks."""
        self._is_loading = False
        
        # Отменяем запланированный callback анимации
        if self._animation_after_id:
            try:
                self.after_cancel(self._animation_after_id)
            except Exception:
                pass
            self._animation_after_id = None
    
    def destroy(self) -> None:
        """Уничтожить окно, предварительно остановив анимацию."""
        self._stop_animation()
        super().destroy()
    
    def start_loading(
        self,
        load_function: Callable,
        on_complete: Callable,
        on_error: Optional[Callable[[str], None]] = None
    ) -> None:
        """Начать загрузку в фоновом потоке.
        
        Args:
            load_function: Функция загрузки (выполняется в фоне).
            on_complete: Callback после успешной загрузки (вызывается с результатом).
            on_error: Callback при ошибке загрузки.
        """
        def load_thread():
            try:
                result = load_function()
                self._load_result = result
                self._is_loading = False
                # Вызываем callback в главном потоке
                try:
                    self.after(0, lambda: on_complete(result))
                except Exception:
                    pass
            except Exception as e:
                self._load_error = str(e)
                self._is_loading = False
                if on_error:
                    try:
                        self.after(0, lambda: on_error(str(e)))
                    except Exception:
                        pass
        
        thread = threading.Thread(target=load_thread, daemon=True)
        thread.start()
