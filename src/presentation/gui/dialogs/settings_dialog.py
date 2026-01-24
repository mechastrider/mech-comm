"""Settings dialog."""
import customtkinter as ctk
from typing import Optional, Callable
from src.application.interfaces.audio_capture import AudioDevice


class SettingsDialog(ctk.CTkToplevel):
    """Диалог настроек приложения."""
    
    def __init__(
        self,
        parent,
        devices: list[AudioDevice],
        current_device_index: Optional[int],
        on_save: Callable[[Optional[int]], None],
        **kwargs
    ):
        """Инициализация диалога настроек.
        
        Args:
            parent: Родительское окно.
            devices: Список доступных аудио устройств.
            current_device_index: Текущий индекс выбранного устройства.
            on_save: Callback для сохранения настроек.
            **kwargs: Дополнительные параметры для CTkToplevel.
        """
        super().__init__(parent, **kwargs)
        
        self._on_save = on_save
        self._selected_device_index: Optional[int] = current_device_index
        
        self.title("Настройки")
        self.geometry("500x300")
        self.resizable(False, False)
        
        # Делаем окно модальным
        self.transient(parent)
        self.grab_set()
        
        # Основной контейнер
        main_frame = ctk.CTkFrame(self)
        main_frame.pack(fill="both", expand=True, padx=20, pady=20)
        
        # Заголовок
        title_label = ctk.CTkLabel(
            main_frame,
            text="Настройки аудио",
            font=ctk.CTkFont(size=18, weight="bold")
        )
        title_label.pack(pady=(10, 20))
        
        # Выбор устройства
        device_label = ctk.CTkLabel(
            main_frame,
            text="Источник микрофона:",
            font=ctk.CTkFont(size=12)
        )
        device_label.pack(anchor="w", padx=20, pady=(10, 5))
        
        # Combobox для выбора устройства
        device_options = ["По умолчанию"]
        device_values = [None]
        
        for device in devices:
            device_options.append(f"{device.name} (каналов: {device.channels}, {device.sample_rate} Hz)")
            device_values.append(device.index)
        
        # Находим текущий индекс в списке
        current_index = 0
        if current_device_index is not None:
            try:
                current_index = device_values.index(current_device_index)
            except ValueError:
                current_index = 0
        
        self._device_combobox = ctk.CTkComboBox(
            main_frame,
            values=device_options,
            command=self._on_device_selected,
            width=400
        )
        self._device_combobox.set(device_options[current_index])
        self._device_combobox.pack(padx=20, pady=5, fill="x")
        
        # Сохраняем маппинг значений
        self._device_values = device_values
        
        # Кнопки
        button_frame = ctk.CTkFrame(main_frame)
        button_frame.pack(pady=20, fill="x", padx=20)
        
        save_button = ctk.CTkButton(
            button_frame,
            text="Сохранить",
            command=self._on_save_clicked,
            width=120
        )
        save_button.pack(side=ctk.LEFT, padx=10)
        
        cancel_button = ctk.CTkButton(
            button_frame,
            text="Отмена",
            command=self._on_cancel_clicked,
            width=120,
            fg_color="gray"
        )
        cancel_button.pack(side=ctk.LEFT, padx=10)
    
    def _on_device_selected(self, choice: str) -> None:
        """Обработчик выбора устройства.
        
        Args:
            choice: Выбранный вариант.
        """
        # Находим индекс выбранного устройства
        index = self._device_combobox.cget("values").index(choice)
        self._selected_device_index = self._device_values[index]
    
    def _on_save_clicked(self) -> None:
        """Обработчик нажатия кнопки Сохранить."""
        self._on_save(self._selected_device_index)
        self.destroy()
    
    def _on_cancel_clicked(self) -> None:
        """Обработчик нажатия кнопки Отмена."""
        self.destroy()
