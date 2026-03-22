"""Main window controller."""
from typing import Optional, Callable, List, Tuple, Union
from src.application.use_cases.start_listening_use_case import StartListeningUseCase
from src.application.use_cases.stop_listening_use_case import StopListeningUseCase
from src.application.use_cases.execute_command_use_case import ExecuteCommandUseCase
from src.application.interfaces.audio_capture import AudioCapture
from src.application.interfaces.stt_engine import STTEngine
from src.application.interfaces.command_analyzer import CommandAnalyzer
from src.application.interfaces.voice_activity_detector import (
    VoiceActivityDetector,
    SpeechState
)
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.entities.command import RecognizedCommand, CompoundRecognizedCommand, SystemAction
from src.domain.repositories.config_repository import ConfigRepository
from src.infrastructure.metrics.metrics_collector import MetricsCollector
from src.infrastructure.config.config_repository_impl import ConfigRepositoryImpl
import logging

logger = logging.getLogger(__name__)


class MainWindowController:
    """Контроллер главного окна."""
    
    def __init__(
        self,
        start_listening_use_case: StartListeningUseCase,
        stop_listening_use_case: StopListeningUseCase,
        audio_capture: AudioCapture,
        stt_engine: STTEngine,
        config_repository: ConfigRepository,
        vad: VoiceActivityDetector,
        command_analyzer: Optional[CommandAnalyzer] = None,
        metrics_collector: Optional[MetricsCollector] = None,
        execute_command_use_case: Optional[ExecuteCommandUseCase] = None
    ):
        """Инициализация контроллера.
        
        Args:
            start_listening_use_case: Use case для начала прослушивания.
            stop_listening_use_case: Use case для остановки прослушивания.
            audio_capture: Интерфейс захвата аудио.
            stt_engine: STT движок.
            config_repository: Репозиторий конфигурации.
            vad: Детектор голосовой активности (обязателен).
            command_analyzer: Анализатор команд (опционально).
            metrics_collector: Сборщик метрик (опционально).
            execute_command_use_case: Use case для выполнения команд (опционально).
        """
        self._start_listening_use_case = start_listening_use_case
        self._stop_listening_use_case = stop_listening_use_case
        self._audio_capture = audio_capture
        self._stt_engine = stt_engine
        self._config_repository = config_repository
        self._vad = vad
        self._command_analyzer = command_analyzer
        self._metrics_collector = metrics_collector
        self._execute_command_use_case = execute_command_use_case
        
        self._is_listening = False
        self._mechcomm_enabled = True
        self._recognition_callback: Optional[callable] = None
        self._level_callback: Optional[callable] = None
        self._metrics_callback: Optional[callable] = None
        self._vad_state_callback: Optional[Callable[[SpeechState], None]] = None
        self._command_callback: Optional[Callable[[List[Union[RecognizedCommand, CompoundRecognizedCommand]], bool], None]] = None
    
    def set_recognition_callback(self, callback: callable) -> None:
        """Установить callback для результатов распознавания.
        
        Args:
            callback: Функция обратного вызова.
        """
        self._recognition_callback = callback
    
    def set_level_callback(self, callback: callable) -> None:
        """Установить callback для уровня громкости аудио.
        
        Args:
            callback: Функция обратного вызова с уровнем громкости (float).
        """
        self._level_callback = callback
        
        # Устанавливаем callback в audio_capture
        if hasattr(self._audio_capture, 'set_level_callback'):
            self._audio_capture.set_level_callback(callback)
            logger.debug("Level callback set")
        else:
            logger.warning("Audio capture does not support set_level_callback")
    
    def set_metrics_callback(self, callback: callable) -> None:
        """Установить callback для метрик распознавания.
        
        Args:
            callback: Функция обратного вызова с метриками.
        """
        self._metrics_callback = callback
    
    def set_command_callback(
        self,
        callback: Optional[Callable[[List[Union[RecognizedCommand, CompoundRecognizedCommand]], bool], None]]
    ) -> None:
        """Установить callback для распознанных команд.

        Args:
            callback: Функция обратного вызова (список команд, mechcomm_enabled).
                     None для отключения уведомлений.
        """
        self._command_callback = callback
        logger.debug("Command callback set")
    
    def set_vad_state_callback(self, callback: Optional[Callable[[SpeechState], None]]) -> None:
        """Установить callback для изменения состояния VAD.
        
        Args:
            callback: Функция обратного вызова с состоянием SpeechState.
                     None для отключения уведомлений.
        """
        self._vad_state_callback = callback
        
        # Устанавливаем callback в VAD
        self._vad.set_state_callback(self._on_vad_state_change)
        logger.debug("VAD state callback set")
    
    def _on_vad_state_change(self, state: SpeechState) -> None:
        """Внутренний обработчик изменения состояния VAD.
        
        Передаёт события в MetricsCollector и в GUI.
        
        Args:
            state: Новое состояние VAD.
        """
        # Передаём события в MetricsCollector
        if self._metrics_collector:
            if state == SpeechState.SPEECH_START:
                self._metrics_collector.on_speech_start()
            elif state == SpeechState.SPEECH_END:
                self._metrics_collector.on_speech_end()
        
        # Передаём в GUI
        if self._vad_state_callback:
            try:
                self._vad_state_callback(state)
            except Exception as e:
                logger.error(f"Error in VAD state callback: {e}", exc_info=True)
    
    def toggle_listening(self) -> bool:
        """Переключить состояние прослушивания.
        
        Returns:
            True если прослушивание активно, False иначе.
        """
        if self._is_listening:
            self.stop_listening()
        else:
            self.start_listening()
        
        return self._is_listening
    
    def start_listening(self) -> None:
        """Начать прослушивание."""
        if self._is_listening:
            return
        
        try:
            # Создаем use case с VAD
            start_use_case = StartListeningUseCase(
                self._audio_capture,
                self._stt_engine,
                self._on_recognition,
                vad=self._vad
            )
            start_use_case.execute()
            
            self._is_listening = True
            logger.info("Started listening with VAD")
        except Exception as e:
            logger.error(f"Error starting listening: {e}", exc_info=True)
            self._is_listening = False
            raise
    
    def stop_listening(self) -> None:
        """Остановить прослушивание."""
        if not self._is_listening:
            return
        
        try:
            self._stop_listening_use_case.execute()
            self._is_listening = False
            
            # Сбрасываем метрики при остановке
            if self._metrics_collector:
                self._metrics_collector.reset()
            
            # Сбрасываем VAD и уведомляем GUI
            self._vad.reset()
            if self._vad_state_callback:
                self._vad_state_callback(SpeechState.SILENCE)
            
            logger.info("Stopped listening")
        except Exception as e:
            logger.error(f"Error stopping listening: {e}", exc_info=True)
            raise
    
    def is_listening(self) -> bool:
        """Проверить, активно ли прослушивание.

        Returns:
            True если прослушивание активно, False иначе.
        """
        return self._is_listening

    def set_command_analyzer(
        self, analyzer: Optional[CommandAnalyzer]
    ) -> None:
        """Установить анализатор команд (для перезагрузки при смене пресета)."""
        self._command_analyzer = analyzer

    def is_mechcomm_enabled(self) -> bool:
        """Проверить, включена ли симуляция клавиш (голосовой ввод)."""
        return self._mechcomm_enabled

    def set_mechcomm_enabled(self, enabled: bool) -> None:
        """Включить или выключить симуляцию клавиш (голосовой ввод)."""
        self._mechcomm_enabled = enabled

    def toggle_mechcomm_enabled(self) -> bool:
        """Переключить состояние голосового ввода. Возвращает новое значение."""
        self._mechcomm_enabled = not self._mechcomm_enabled
        return self._mechcomm_enabled
    
    def get_audio_devices(self):
        """Получить список аудио устройств.
        
        Returns:
            Список доступных устройств.
        """
        return self._audio_capture.get_devices()
    
    def get_current_device_index(self) -> Optional[int]:
        """Получить текущий индекс устройства.
        
        Returns:
            Индекс устройства или None.
        """
        return self._config_repository.get_audio_device()
    
    def save_audio_device(self, device_index: Optional[int]) -> None:
        """Сохранить индекс аудио устройства.
        
        Args:
            device_index: Индекс устройства или None.
        """
        self._config_repository.save_audio_device(device_index)
        
        # Обновляем устройство в audio capture
        if not self._is_listening:
            self._audio_capture.set_device(device_index)
    
    def get_available_models(self) -> List[str]:
        """Получить список доступных моделей Vosk.
        
        Returns:
            Список путей к моделям.
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            return self._config_repository.scan_vosk_models()
        return []
    
    def get_current_model_path(self) -> str:
        """Получить текущий путь к модели STT.
        
        Returns:
            Путь к модели.
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            return self._config_repository.get_stt_model_path()
        return ""
    
    def save_stt_model_path(self, model_path: str) -> None:
        """Сохранить путь к модели STT.
        
        Args:
            model_path: Путь к модели Vosk.
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            self._config_repository.save_stt_model_path(model_path)
            logger.info(f"Saved STT model path: {model_path}")
    
    def get_available_presets(self) -> List[Tuple[str, str]]:
        """Получить список доступных пресетов команд.
        
        Returns:
            Список кортежей (preset_path, preset_title).
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            return self._config_repository.scan_command_presets()
        return []

    def get_command_popup_config(self) -> dict:
        """Получить конфиг попапа распознанной команды (GUI overlay).

        Returns:
            Словарь настроек из секции gui.command_popup.
        """
        try:
            cfg = self._config_repository.get_all_config()
            return cfg.get("gui", {}).get("command_popup", {}) or {}
        except Exception as e:
            logger.warning(f"Failed to read command_popup config: {e}", exc_info=True)
            return {}
    
    def get_current_preset_name(self) -> str:
        """Получить текущее имя файла активного пресета команд.
        
        Returns:
            Имя файла пресета (например, "mw5mercs.default.json").
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            return self._config_repository.get_commands_default_preset()
        return "mw5mercs.default.json"
    
    def save_commands_preset_name(self, preset_name: str) -> None:
        """Сохранить имя файла активного пресета команд.
        
        Args:
            preset_name: Имя файла пресета команд (например, "mw5mercs.default.json").
        """
        if isinstance(self._config_repository, ConfigRepositoryImpl):
            self._config_repository.save_commands_default_preset(preset_name)
            logger.info(f"Saved commands preset name: {preset_name}")
    
    def _on_recognition(self, result: RecognitionResult) -> None:
        """Обработчик результатов распознавания.
        
        Args:
            result: Результат распознавания.
        """
        logger.debug(f"Recognition result: is_final={result.is_final}, text='{result.text}'")
        
        # Измеряем метрики только для финальных результатов с текстом
        if self._metrics_collector and result.is_final and result.text.strip():
            metrics = self._metrics_collector.measure_latency()
            if metrics:
                logger.info(
                    f"Recognition metrics: from_start={metrics.latency_from_start_ms:.0f}ms, "
                    f"from_end={metrics.latency_from_end_ms:.0f}ms (text: '{result.text}')"
                )
                if self._metrics_callback:
                    try:
                        self._metrics_callback(metrics)
                    except Exception as e:
                        logger.error(f"Error in metrics callback: {e}", exc_info=True)
            else:
                logger.debug(f"No metrics for final result: '{result.text}'")
        
        # Передаём результат распознавания в GUI
        if self._recognition_callback:
            try:
                self._recognition_callback(result)
            except Exception as e:
                logger.error(f"Error in recognition callback: {e}", exc_info=True)
        
        # Финальный результат: Vosk заполняет words; faster-whisper без word_timestamps — только text
        if self._command_analyzer and result.is_final:
            try:
                if result.words:
                    recognized_commands = self._command_analyzer.analyze(result.words)
                else:
                    text = (result.text or "").strip()
                    if not text:
                        recognized_commands = []
                    else:
                        analyze_text = getattr(self._command_analyzer, "analyze_text", None)
                        if callable(analyze_text):
                            recognized_commands = analyze_text(text)
                        else:
                            recognized_commands = self._command_analyzer.analyze(
                                [w for w in text.lower().split() if w]
                            )

                if recognized_commands:
                    # Логируем распознанные команды
                    for cmd in recognized_commands:
                        if isinstance(cmd, CompoundRecognizedCommand):
                            logger.info(
                                f"Compound command recognized: {cmd.root.name} "
                                f"(leaves: {len(cmd.matched_leaves)}, confidence: {cmd.total_confidence:.3f})"
                            )
                        else:
                            logger.info(
                                f"Command recognized: {cmd.schema.name} "
                                f"(matched: {cmd.matched_words}, confidence: {cmd.confidence:.3f})"
                            )

                    # Обрабатываем системные команды (без клавиатуры).
                    # disable_microphone выполняем в GUI (главный поток), чтобы не блокировать поток распознавания.
                    for cmd in recognized_commands:
                        # Извлекаем листовые команды для проверки системных действий
                        leaf_commands = []
                        if isinstance(cmd, CompoundRecognizedCommand):
                            leaf_commands = cmd.matched_leaves
                        else:
                            leaf_commands = [cmd]
                        
                        for leaf_cmd in leaf_commands:
                            action = leaf_cmd.schema.action
                            if isinstance(action, SystemAction):
                                if action.action_id == "disable_mechcomm":
                                    self.set_mechcomm_enabled(False)
                                elif action.action_id == "enable_mechcomm":
                                    self.set_mechcomm_enabled(True)
                                # disable_microphone: команда передаётся в GUI, stop_listening() вызовется там

                    # Выполняем несистемные команды через use case только при включённом голосовом вводе
                    if self._execute_command_use_case and self._mechcomm_enabled:
                        for cmd in recognized_commands:
                            # Проверяем системные действия
                            has_system_action = False
                            if isinstance(cmd, CompoundRecognizedCommand):
                                # Для compound команд проверяем все листья
                                has_system_action = any(
                                    isinstance(leaf.schema.action, SystemAction)
                                    for leaf in cmd.matched_leaves
                                )
                            else:
                                has_system_action = isinstance(cmd.schema.action, SystemAction)
                            
                            if not has_system_action:
                                try:
                                    self._execute_command_use_case.execute(cmd)
                                except Exception as e:
                                    cmd_name = cmd.root.name if isinstance(cmd, CompoundRecognizedCommand) else cmd.schema.name
                                    logger.error(
                                        f"Error executing command '{cmd_name}': {e}",
                                        exc_info=True
                                    )

                    # Передаём команды в GUI с флагом mechcomm_enabled
                    if self._command_callback:
                        try:
                            self._command_callback(recognized_commands, self._mechcomm_enabled)
                        except Exception as e:
                            logger.error(f"Error in command callback: {e}", exc_info=True)
            except Exception as e:
                logger.error(f"Error analyzing commands: {e}", exc_info=True)
