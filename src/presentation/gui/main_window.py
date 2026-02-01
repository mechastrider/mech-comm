"""Main window."""
import customtkinter as ctk
import traceback
from typing import Optional, List
from src.presentation.gui.components.status_indicator import StatusIndicator
from src.presentation.gui.components.recognition_log import RecognitionLog
from src.presentation.gui.components.audio_level_indicator import AudioLevelIndicator
from src.presentation.gui.components.recognition_metrics_display import RecognitionMetricsDisplay
from src.presentation.gui.components.vad_indicator import VADIndicator
from src.presentation.gui.components.command_popup import CommandPopup, CommandPopupConfig
from src.presentation.gui.dialogs.settings_dialog import SettingsDialog, SettingsData
from src.presentation.controllers.main_window_controller import MainWindowController
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.entities.command import RecognizedCommand, SystemAction
from src.infrastructure.metrics.metrics_collector import RecognitionMetrics
from src.application.interfaces.voice_activity_detector import SpeechState
import logging

logger = logging.getLogger(__name__)


class MainWindow(ctk.CTk):
    """Главное окно приложения."""
    
    def __init__(self, controller: MainWindowController, **kwargs):
        """Инициализация главного окна.
        
        Args:
            controller: Контроллер главного окна.
            **kwargs: Дополнительные параметры для CTk.
        """
        super().__init__(**kwargs)
        
        self._controller = controller
        self._controller.set_recognition_callback(self._on_recognition)
        self._controller.set_level_callback(self._on_audio_level)
        self._controller.set_metrics_callback(self._on_metrics)
        self._controller.set_vad_state_callback(self._on_vad_state)
        self._controller.set_command_callback(self._on_commands)
        
        self.title("Mech-Comm - Голосовое управление")
        self.geometry("900x700")
        
        # Настройка темы
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")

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
            text="Голосовое управление для игр",
            font=ctk.CTkFont(size=24, weight="bold")
        )
        title_label.pack(pady=(20, 30))
        
        # Фрейм для индикаторов статуса (горизонтальное расположение)
        indicators_frame = ctk.CTkFrame(main_frame, fg_color="transparent")
        indicators_frame.pack(pady=10, fill="x", padx=20)
        
        # Индикатор статуса
        self._status_indicator = StatusIndicator(indicators_frame)
        self._status_indicator.pack(side="left", padx=(0, 20))
        
        # Индикатор VAD
        self._vad_indicator = VADIndicator(indicators_frame)
        self._vad_indicator.pack(side="left", padx=(0, 20))
        self._vad_indicator.set_disabled()  # Отключён до начала прослушивания
        
        # Индикатор уровня записи
        self._audio_level_indicator = AudioLevelIndicator(main_frame)
        self._audio_level_indicator.pack(pady=10, fill="x", padx=20)
        
        # Метрики распознавания
        self._metrics_display = RecognitionMetricsDisplay(main_frame)
        self._metrics_display.pack(pady=5, fill="x", padx=20)
        
        # Фрейм для кнопок микрофона и голосового ввода
        buttons_frame = ctk.CTkFrame(main_frame, fg_color="transparent")
        buttons_frame.pack(pady=20)
        
        # Кнопка управления микрофоном
        self._toggle_button = ctk.CTkButton(
            buttons_frame,
            text="Включить микрофон",
            command=self._on_toggle_clicked,
            width=200,
            height=40,
            font=ctk.CTkFont(size=14, weight="bold")
        )
        self._toggle_button.pack(side="left", padx=(0, 15))
        
        # Кнопка включить/выключить голосовой ввод
        self._voice_input_button = ctk.CTkButton(
            buttons_frame,
            text="Выключить голосовой ввод",
            command=self._on_voice_input_toggle_clicked,
            width=220,
            height=40,
            font=ctk.CTkFont(size=14, weight="bold")
        )
        self._voice_input_button.pack(side="left")
        
        # Кнопка настроек
        settings_button = ctk.CTkButton(
            main_frame,
            text="Настройки",
            command=self._on_settings_clicked,
            width=150,
            height=35,
            fg_color="gray"
        )
        settings_button.pack(pady=10)
        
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
    
    def _on_toggle_clicked(self) -> None:
        """Обработчик нажатия кнопки переключения микрофона."""
        try:
            self._controller.toggle_listening()
            self._update_ui()
        except Exception as e:
            logger.error(f"Error toggling listening: {e}", exc_info=True)
            self._status_indicator.set_error()
            # Показываем сообщение об ошибке
            self._show_error("Ошибка при управлении микрофоном", str(e))

    def _on_voice_input_toggle_clicked(self) -> None:
        """Обработчик нажатия кнопки включить/выключить голосовой ввод."""
        try:
            self._controller.toggle_mechcomm_enabled()
            self._update_ui()
        except Exception as e:
            logger.error(f"Error toggling voice input: {e}", exc_info=True)
            self._show_error("Ошибка при переключении голосового ввода", str(e))
    
    def _on_settings_clicked(self) -> None:
        """Обработчик нажатия кнопки настроек."""
        try:
            devices = self._controller.get_audio_devices()
            current_device = self._controller.get_current_device_index()
            available_models = self._controller.get_available_models()
            current_model_path = self._controller.get_current_model_path()
            available_presets = self._controller.get_available_presets()
            current_preset_name = self._controller.get_current_preset_name()
            
            dialog = SettingsDialog(
                self,
                devices=devices,
                current_device_index=current_device,
                available_models=available_models,
                current_model_path=current_model_path,
                available_presets=available_presets,
                current_preset_path=current_preset_name,
                on_save=self._on_settings_saved
            )
            dialog.focus()
        except Exception as e:
            logger.error(f"Error opening settings: {e}", exc_info=True)
            self._show_error("Ошибка открытия настроек", str(e))
    
    def _on_settings_saved(self, settings: SettingsData) -> None:
        """Обработчик сохранения настроек.
        
        Args:
            settings: Данные настроек.
        """
        try:
            self._controller.save_audio_device(settings.device_index)
            
            if settings.model_path:
                self._controller.save_stt_model_path(settings.model_path)
            
            if settings.commands_preset_path:
                self._controller.save_commands_preset_name(settings.commands_preset_path)
            
            logger.info(
                f"Settings saved: device_index={settings.device_index}, "
                f"model_path={settings.model_path}, "
                f"preset_path={settings.commands_preset_path}"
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
        self, commands: List[RecognizedCommand], mechcomm_enabled: bool = True
    ) -> None:
        """Обработчик распознанных команд.
        
        Обновляет лог, попап и синхронизирует надписи кнопок (микрофон, голосовой ввод)
        с состоянием контроллера после обработки команд.
        
        Args:
            commands: Список распознанных команд.
            mechcomm_enabled: Включен ли голосовой ввод (состояние после обработки).
        """
        def _apply_commands_ui() -> None:
            self._recognition_log.add_commands(
                commands, is_voice_active=mechcomm_enabled
            )
            if mechcomm_enabled and commands:
                self._command_popup.show_command(commands[-1].schema.name)
            # «Отключить микрофон» выполняем здесь (главный поток), как нажатие кнопки
            for cmd in commands:
                if isinstance(cmd.schema.action, SystemAction) and cmd.schema.action.action_id == "disable_microphone":
                    self._controller.stop_listening()
                    break
            # Синхронизируем надписи кнопок с контроллером (микрофон, голосовой ввод)
            self._update_ui()

        self.after(0, _apply_commands_ui)
    
    def _update_ui(self) -> None:
        """Обновить UI в соответствии с текущим состоянием."""
        is_listening = self._controller.is_listening()
        mechcomm_enabled = self._controller.is_mechcomm_enabled()

        if is_listening:
            self._toggle_button.configure(text="Выключить микрофон")
            self._status_indicator.set_listening()
            # Сбрасываем VAD индикатор в состояние тишины при старте
            self._vad_indicator.set_state(SpeechState.SILENCE)
        else:
            self._toggle_button.configure(text="Включить микрофон")
            self._status_indicator.set_stopped()
            self._audio_level_indicator.reset()
            self._metrics_display.reset()
            # Отключаем VAD индикатор
            self._vad_indicator.set_disabled()

        # Кнопка голосового ввода: текст по текущему состоянию
        if mechcomm_enabled:
            self._voice_input_button.configure(text="Выключить голосовой ввод")
        else:
            self._voice_input_button.configure(text="Включить голосовой ввод")
    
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
