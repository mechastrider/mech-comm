"""Main window."""
import customtkinter as ctk
import traceback
from tkinter import BooleanVar, Menu, StringVar
from typing import Optional, List, Callable, Union
from src.presentation.gui.components.status_indicator import StatusIndicator
from src.presentation.gui.components.recognition_log import RecognitionLog
from src.presentation.gui.components.audio_level_indicator import AudioLevelIndicator
from src.presentation.gui.components.recognition_metrics_display import RecognitionMetricsDisplay
from src.presentation.gui.components.vad_indicator import VADIndicator
from src.presentation.gui.components.command_popup import CommandPopup, CommandPopupConfig
from src.presentation.gui.dialogs.settings_dialog import SettingsDialog, SettingsData
from src.presentation.controllers.main_window_controller import MainWindowController
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.entities.command import (
    RecognizedCommand,
    CompoundRecognizedCommand,
    SystemAction,
    get_command_display_info
)
from src.infrastructure.metrics.metrics_collector import RecognitionMetrics
from src.application.interfaces.voice_activity_detector import SpeechState
import logging

logger = logging.getLogger(__name__)


class MainWindow(ctk.CTk):
    """Главное окно приложения."""
    
    def __init__(
        self,
        controller: MainWindowController,
        on_preset_changed: Optional[Callable[[], None]] = None,
        **kwargs
    ):
        """Инициализация главного окна.
        
        Args:
            controller: Контроллер главного окна.
            on_preset_changed: Callback перезагрузки анализатора при смене пресета.
            **kwargs: Дополнительные параметры для CTk.
        """
        super().__init__(**kwargs)
        
        self._controller = controller
        self._on_preset_changed = on_preset_changed or (lambda: None)
        self._controller.set_recognition_callback(self._on_recognition)
        self._controller.set_level_callback(self._on_audio_level)
        self._controller.set_metrics_callback(self._on_metrics)
        self._controller.set_vad_state_callback(self._on_vad_state)
        self._controller.set_command_callback(self._on_commands)
        
        self.title("MechComm - голосовое управление")
        self.geometry("900x700")
        
        # Настройка темы
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")

        # Строка меню
        menu_bar = Menu(self)
        self.configure(menu=menu_bar)
        # Приложение
        menu_app = Menu(menu_bar, tearoff=0)
        menu_bar.add_cascade(label="Приложение", menu=menu_app)
        menu_app.add_command(label="Настройки", command=self._on_settings_clicked)
        menu_app.add_separator()
        menu_app.add_command(label="Выход", command=self.quit)
        # Пресеты
        preset_var = StringVar(value=self._controller.get_current_preset_name())
        menu_presets = Menu(menu_bar, tearoff=0)
        menu_bar.add_cascade(label="Пресеты", menu=menu_presets)
        for preset_name, preset_title in self._controller.get_available_presets():
            menu_presets.add_radiobutton(
                label=preset_title,
                variable=preset_var,
                value=preset_name,
                command=lambda p=preset_name: self._on_preset_selected(p),
            )
        self._preset_menu_var = preset_var

        # Попап распознанной команды (поверх всех окон)
        popup_cfg = self._controller.get_command_popup_config()
        self._command_popup = CommandPopup(
            parent=self,
            config=CommandPopupConfig(
                enabled=bool(popup_cfg.get("enabled", True)),
                display_ms=int(popup_cfg.get("display_ms", 2000)),
                fade_ms=int(popup_cfg.get("fade_ms", 250)),
                alpha=float(popup_cfg.get("alpha", 0.9)),
                offset_x=int(popup_cfg.get("offset_x", 20)),
                offset_y=int(popup_cfg.get("offset_y", 20)),
            ),
        )
        
        # Основной контейнер
        main_frame = ctk.CTkFrame(self)
        main_frame.pack(fill="both", expand=True, padx=20, pady=20)
        
        # Заголовок
        title_label = ctk.CTkLabel(
            main_frame,
            text="MechComm - голосовое управление мехом",
            font=ctk.CTkFont(size=24, weight="bold")
        )
        title_label.pack(pady=(20, 30))
        
        # Строка 1: переключатели микрофона и голосового ввода
        switches_frame = ctk.CTkFrame(main_frame, fg_color="transparent")
        switches_frame.pack(pady=10, fill="x", padx=20)
        
        self._microphone_var = BooleanVar(value=False)
        self._microphone_switch = ctk.CTkSwitch(
            switches_frame,
            text="Микрофон",
            variable=self._microphone_var,
            onvalue=True,
            offvalue=False,
            command=self._on_microphone_switch,
            width=180,
            font=ctk.CTkFont(size=14, weight="bold"),
        )
        self._microphone_switch.pack(side="left", padx=(0, 25))
        
        self._voice_input_var = BooleanVar(value=True)
        self._voice_input_switch = ctk.CTkSwitch(
            switches_frame,
            text="Голосовой ввод",
            variable=self._voice_input_var,
            onvalue=True,
            offvalue=False,
            command=self._on_voice_input_switch,
            width=180,
            font=ctk.CTkFont(size=14, weight="bold"),
        )
        self._voice_input_switch.pack(side="left")
        
        # Строка 2: индикаторы статуса, VAD и метрики
        indicators_frame = ctk.CTkFrame(main_frame, fg_color="transparent")
        indicators_frame.pack(pady=10, fill="x", padx=20)
        
        self._status_indicator = StatusIndicator(indicators_frame)
        self._status_indicator.pack(side="left", padx=(0, 20))
        
        self._vad_indicator = VADIndicator(indicators_frame)
        self._vad_indicator.pack(side="left", padx=(0, 20))
        self._vad_indicator.set_disabled()
        
        self._metrics_display = RecognitionMetricsDisplay(indicators_frame)
        self._metrics_display.pack(side="left")
        
        # Строка 3: уровень записи
        self._audio_level_indicator = AudioLevelIndicator(main_frame)
        self._audio_level_indicator.pack(pady=10, fill="x", padx=20)
        
        # Журнал распознанных текстов
        self._recognition_log = RecognitionLog(
            main_frame,
            max_entries=100
        )
        self._recognition_log.pack(fill="both", expand=True, padx=20, pady=20)
        
        # Обновляем UI при старте
        self._update_ui()
    
    def report_callback_exception(self, exc_type, exc_value, exc_tb) -> None:  # type: ignore[override]
        """Глобальный перехватчик ошибок Tkinter callback'ов для главного окна.
        
        Tkinter по умолчанию печатает трассировку в stderr и продолжает работу.
        Здесь мы логируем ошибку и показываем пользовательский диалог.
        """
        try:
            logger.error(
                "Tkinter callback exception",
                exc_info=(exc_type, exc_value, exc_tb),
            )
            message = "".join(traceback.format_exception(exc_type, exc_value, exc_tb))
            self._show_error("Ошибка в обработчике интерфейса", message)
        except Exception:
            # Не даём обработчику ошибок самоуничтожиться
            pass
    
    def _on_microphone_switch(self) -> None:
        """Обработчик переключателя микрофона: синхронизируем контроллер с состоянием свитча."""
        try:
            want_listening = self._microphone_var.get()
            is_listening = self._controller.is_listening()
            if want_listening and not is_listening:
                self._controller.start_listening()
            elif not want_listening and is_listening:
                self._controller.stop_listening()
            self._update_ui()
        except Exception as e:
            logger.error(f"Error toggling listening: {e}", exc_info=True)
            self._status_indicator.set_error()
            self._show_error("Ошибка при управлении микрофоном", str(e))

    def _on_voice_input_switch(self) -> None:
        """Обработчик переключателя голосового ввода: синхронизируем контроллер с состоянием свитча."""
        try:
            self._controller.set_mechcomm_enabled(self._voice_input_var.get())
            self._update_ui()
        except Exception as e:
            logger.error(f"Error toggling voice input: {e}", exc_info=True)
            self._show_error("Ошибка при переключении голосового ввода", str(e))
    
    def _on_settings_clicked(self) -> None:
        """Обработчик открытия настроек из меню."""
        try:
            devices = self._controller.get_audio_devices()
            current_device = self._controller.get_current_device_index()
            available_models = self._controller.get_available_models()
            current_model_path = self._controller.get_current_model_path()
            
            dialog = SettingsDialog(
                self,
                devices=devices,
                current_device_index=current_device,
                available_models=available_models,
                current_model_path=current_model_path,
                on_save=self._on_settings_saved,
            )
            dialog.focus()
        except Exception as e:
            logger.error(f"Error opening settings: {e}", exc_info=True)
            self._show_error("Ошибка открытия настроек", str(e))

    def _on_preset_selected(self, preset_name: str) -> None:
        """Обработчик выбора пресета в меню: сохранить в конфиг и перезагрузить анализатор."""
        try:
            self._controller.save_commands_preset_name(preset_name)
            self._on_preset_changed()
        except Exception as e:
            logger.error(f"Error switching preset: {e}", exc_info=True)
            self._show_error("Ошибка смены пресета", str(e))
    
    def _on_settings_saved(self, settings: SettingsData) -> None:
        """Обработчик сохранения настроек.
        
        Args:
            settings: Данные настроек.
        """
        try:
            self._controller.save_audio_device(settings.device_index)
            if settings.model_path:
                self._controller.save_stt_model_path(settings.model_path)
            logger.info(
                f"Settings saved: device_index={settings.device_index}, "
                f"model_path={settings.model_path}"
            )
        except Exception as e:
            logger.error(f"Error saving settings: {e}", exc_info=True)
            self._show_error("Ошибка сохранения настроек", str(e))
    
    def _on_recognition(self, result: RecognitionResult) -> None:
        """Обработчик результатов распознавания.
        
        Args:
            result: Результат распознавания.
        """
        # Обновляем UI в главном потоке
        self.after(0, lambda: self._recognition_log.add_entry(result))
    
    def _on_audio_level(self, level: float) -> None:
        """Обработчик уровня громкости аудио.
        
        Args:
            level: Уровень громкости от 0.0 до 1.0+.
        """
        # Обновляем UI в главном потоке
        self.after(0, lambda: self._audio_level_indicator.update_level(level))
    
    def _on_metrics(self, metrics: RecognitionMetrics) -> None:
        """Обработчик метрик распознавания.
        
        Args:
            metrics: Метрики распознавания.
        """
        # Обновляем UI в главном потоке
        self.after(0, lambda: self._metrics_display.update_metrics(metrics))
    
    def _on_vad_state(self, state: SpeechState) -> None:
        """Обработчик изменения состояния VAD.
        
        Args:
            state: Новое состояние VAD.
        """
        # Обновляем UI в главном потоке
        self.after(0, lambda: self._vad_indicator.set_state(state))
    
    def _on_commands(
        self, commands: List[Union[RecognizedCommand, CompoundRecognizedCommand]], mechcomm_enabled: bool = True
    ) -> None:
        """Обработчик распознанных команд.
        
        Обновляет лог, попап и синхронизирует надписи кнопок (микрофон, голосовой ввод)
        с состоянием контроллера после обработки команд.
        
        Args:
            commands: Список распознанных команд (простых или составных).
            mechcomm_enabled: Включен ли голосовой ввод (состояние после обработки).
        """
        def _apply_commands_ui() -> None:
            self._recognition_log.add_commands(
                commands, is_voice_active=mechcomm_enabled
            )
            if mechcomm_enabled and commands:
                # Используем helper функцию для получения имени команды
                last_cmd_name = get_command_display_info(commands[-1])[0]
                self._command_popup.show_command(last_cmd_name)
            
            # «Отключить микрофон» выполняем здесь (главный поток), как нажатие кнопки
            # Проверяем как простые, так и составные команды
            for cmd in commands:
                if isinstance(cmd, CompoundRecognizedCommand):
                    # Для составных команд проверяем все листья
                    for leaf in cmd.matched_leaves:
                        if isinstance(leaf.schema.action, SystemAction) and \
                           leaf.schema.action.action_id == "disable_microphone":
                            self._controller.stop_listening()
                            return
                else:
                    # Для простых команд проверяем напрямую
                    if isinstance(cmd.schema.action, SystemAction) and \
                       cmd.schema.action.action_id == "disable_microphone":
                        self._controller.stop_listening()
                        return
            
            # Синхронизируем надписи кнопок с контроллером (микрофон, голосовой ввод)
            self._update_ui()

        self.after(0, _apply_commands_ui)
    
    def _update_ui(self) -> None:
        """Обновить UI в соответствии с текущим состоянием."""
        is_listening = self._controller.is_listening()
        mechcomm_enabled = self._controller.is_mechcomm_enabled()

        # Синхронизируем переключатели с контроллером (select/deselect не вызывают command)
        if is_listening:
            self._microphone_switch.select()
            self._status_indicator.set_listening()
            self._vad_indicator.set_state(SpeechState.SILENCE)
        else:
            self._microphone_switch.deselect()
            self._status_indicator.set_stopped()
            self._audio_level_indicator.reset()
            self._metrics_display.reset()
            self._vad_indicator.set_disabled()

        if mechcomm_enabled:
            self._voice_input_switch.select()
        else:
            self._voice_input_switch.deselect()
    
    def _show_error(self, title: str, message: str) -> None:
        """Показать сообщение об ошибке.
        
        Args:
            title: Заголовок сообщения.
            message: Текст сообщения.
        """
        dialog = ctk.CTkToplevel(self)
        dialog.title(title)
        dialog.geometry("400x150")
        dialog.transient(self)
        dialog.grab_set()
        
        label = ctk.CTkLabel(
            dialog,
            text=message,
            wraplength=350
        )
        label.pack(pady=20, padx=20)
        
        button = ctk.CTkButton(
            dialog,
            text="OK",
            command=dialog.destroy,
            width=100
        )
        button.pack(pady=10)
