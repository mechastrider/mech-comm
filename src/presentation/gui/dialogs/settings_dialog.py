"""Settings dialog."""
import customtkinter as ctk
from typing import Optional, Callable, List, Tuple
from dataclasses import dataclass
from src.application.interfaces.audio_capture import AudioDevice


@dataclass
class SettingsData:
    """Данные настроек для сохранения."""
    device_index: Optional[int]
    model_path: Optional[str]
    commands_preset_path: Optional[str] = None


class SettingsDialog(ctk.CTkToplevel):
    """Диалог настроек приложения."""
    
    def __init__(
        self,
        parent,
        devices: list[AudioDevice],
        current_device_index: Optional[int],
        available_models: List[str],
        current_model_path: str,
            available_presets: List[Tuple[str, str]],
            current_preset_path: str,  # Имя файла пресета (например, "mw5mercs.default.json")
        on_save: Callable[[SettingsData], None],
        **kwargs
    ):
        """Инициализация диалога настроек.
        
        Args:
            parent: Родительское окно.
            devices: Список доступных аудио устройств.
            current_device_index: Текущий индекс выбранного устройства.
            available_models: Список доступных моделей Vosk.
            current_model_path: Текущий путь к модели.
            available_presets: Список кортежей (preset_path, preset_title) для доступных пресетов.
            current_preset_path: Текущий путь к активному пресету команд.
            on_save: Callback для сохранения настроек.
            **kwargs: Дополнительные параметры для CTkToplevel.
        """
        super().__init__(parent, **kwargs)
        
        self._on_save = on_save
        self._selected_device_index: Optional[int] = current_device_index
        self._selected_model_path: str = current_model_path
        self._available_models = available_models
        self._available_presets = available_presets
        self._selected_preset_path: str = current_preset_path
        
        self.title("Настройки")
        self.geometry("600x650")
        self.resizable(False, False)
        
        # Делаем окно модальным
        self.transient(parent)
        self.grab_set()
        
        # Основной контейнер с прокруткой
        main_frame = ctk.CTkScrollableFrame(self)
        main_frame.pack(fill="both", expand=True, padx=20, pady=20)
        
        # Заголовок
        title_label = ctk.CTkLabel(
            main_frame,
            text="Настройки",
            font=ctk.CTkFont(size=18, weight="bold")
        )
        title_label.pack(pady=(10, 20))
        
        # === Секция аудио ===
        audio_section_label = ctk.CTkLabel(
            main_frame,
            text="Аудио",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        audio_section_label.pack(anchor="w", padx=20, pady=(10, 5))
        
        # Выбор устройства
        device_label = ctk.CTkLabel(
            main_frame,
            text="Источник микрофона:",
            font=ctk.CTkFont(size=12)
        )
        device_label.pack(anchor="w", padx=20, pady=(5, 5))
        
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
            width=450
        )
        self._device_combobox.set(device_options[current_index])
        self._device_combobox.pack(padx=20, pady=5, fill="x")
        
        # Сохраняем маппинг значений
        self._device_values = device_values
        
        # === Секция распознавания речи ===
        stt_section_label = ctk.CTkLabel(
            main_frame,
            text="Распознавание речи",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        stt_section_label.pack(anchor="w", padx=20, pady=(20, 5))
        
        # Выбор модели Vosk
        model_label = ctk.CTkLabel(
            main_frame,
            text="Модель Vosk:",
            font=ctk.CTkFont(size=12)
        )
        model_label.pack(anchor="w", padx=20, pady=(5, 5))
        
        # Формируем список моделей для отображения
        if available_models:
            model_options = available_models.copy()
        else:
            model_options = [current_model_path] if current_model_path else ["Модели не найдены"]
        
        # Находим текущую модель в списке
        current_model_index = 0
        if current_model_path in model_options:
            current_model_index = model_options.index(current_model_path)
        
        self._model_combobox = ctk.CTkComboBox(
            main_frame,
            values=model_options,
            command=self._on_model_selected,
            width=450
        )
        self._model_combobox.set(model_options[current_model_index])
        self._model_combobox.pack(padx=20, pady=5, fill="x")
        
        # Примечание о перезапуске
        restart_note = ctk.CTkLabel(
            main_frame,
            text="* Изменение модели требует перезапуска приложения",
            font=ctk.CTkFont(size=10),
            text_color="gray"
        )
        restart_note.pack(anchor="w", padx=20, pady=(2, 10))
        
        # === Секция команд ===
        commands_section_label = ctk.CTkLabel(
            main_frame,
            text="Команды",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        commands_section_label.pack(anchor="w", padx=20, pady=(20, 5))
        
        # Выбор пресета команд
        preset_label = ctk.CTkLabel(
            main_frame,
            text="Профиль команд:",
            font=ctk.CTkFont(size=12)
        )
        preset_label.pack(anchor="w", padx=20, pady=(5, 5))
        
        # Формируем список заголовков пресетов для отображения
        preset_titles = [title for _, title in available_presets]
        
        # Находим текущий пресет в списке (сравниваем по имени файла)
        current_preset_index = 0
        for idx, (preset_name, _) in enumerate(available_presets):
            if preset_name == current_preset_path:
                current_preset_index = idx
                break
        
        self._preset_combobox = ctk.CTkComboBox(
            main_frame,
            values=preset_titles,
            command=self._on_preset_selected,
            width=450
        )
        if preset_titles:
            self._preset_combobox.set(preset_titles[current_preset_index])
        self._preset_combobox.pack(padx=20, pady=5, fill="x")
        
        # Кнопки (внизу окна, вне main_frame для гарантированной видимости)
        button_frame = ctk.CTkFrame(self, fg_color="transparent")
        button_frame.pack(side="bottom", pady=20, fill="x", padx=20)
        
        # Центрируем кнопки
        buttons_container = ctk.CTkFrame(button_frame, fg_color="transparent")
        buttons_container.pack()
        
        save_button = ctk.CTkButton(
            buttons_container,
            text="Сохранить",
            command=self._on_save_clicked,
            width=150,
            height=35
        )
        save_button.pack(side=ctk.LEFT, padx=15)
        
        cancel_button = ctk.CTkButton(
            buttons_container,
            text="Отмена",
            command=self._on_cancel_clicked,
            width=150,
            height=35,
            fg_color="gray"
        )
        cancel_button.pack(side=ctk.LEFT, padx=15)
    
    def _on_device_selected(self, choice: str) -> None:
        """Обработчик выбора устройства.
        
        Args:
            choice: Выбранный вариант.
        """
        # Находим индекс выбранного устройства
        index = self._device_combobox.cget("values").index(choice)
        self._selected_device_index = self._device_values[index]
    
    def _on_model_selected(self, choice: str) -> None:
        """Обработчик выбора модели.
        
        Args:
            choice: Выбранный вариант (путь к модели).
        """
        self._selected_model_path = choice
    
    def _on_preset_selected(self, choice: str) -> None:
        """Обработчик выбора пресета команд.
        
        Args:
            choice: Выбранный заголовок пресета.
        """
        # Находим имя файла пресета по заголовку
        for preset_name, preset_title in self._available_presets:
            if preset_title == choice:
                self._selected_preset_path = preset_name
                break
    
    def _on_save_clicked(self) -> None:
        """Обработчик нажатия кнопки Сохранить."""
        settings = SettingsData(
            device_index=self._selected_device_index,
            model_path=self._selected_model_path,
            commands_preset_path=self._selected_preset_path
        )
        self._on_save(settings)
        self.destroy()
    
    def _on_cancel_clicked(self) -> None:
        """Обработчик нажатия кнопки Отмена."""
        self.destroy()
