"""Main entry point for the application."""
import sys
import logging
import atexit
import faulthandler
from pathlib import Path

# Настройка логирования
logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s - %(name)s - %(levelname)s - %(message)s",
    handlers=[
        logging.StreamHandler(sys.stdout),
        logging.FileHandler("app.log", encoding="utf-8"),
    ],
)

logger = logging.getLogger(__name__)

# Включаем faulthandler: при падении (SIGSEGV и т.д.) трассировка попадёт в stderr и в app.log
_faulthandler_file = open("app.log", "a", encoding="utf-8")
faulthandler.enable(file=_faulthandler_file, all_threads=True)


def _atexit_log_shutdown() -> None:
    """Логирование при нормальном завершении (atexit)."""
    try:
        logger.info("Application exiting.")
    except Exception:
        pass
    try:
        _faulthandler_file.close()
    except Exception:
        pass


atexit.register(_atexit_log_shutdown)


def _global_excepthook(exc_type, exc_value, exc_tb) -> None:
    """Глобальный перехватчик необработанных исключений.

    Логирует все исключения, которые не были пойманы вручную.
    """
    try:
        logger.critical("Unhandled exception", exc_info=(exc_type, exc_value, exc_tb))
    except Exception:
        # В крайнем случае печатаем в stderr, чтобы ошибка не потерялась
        import traceback as _tb

        _tb.print_exception(exc_type, exc_value, exc_tb, file=sys.stderr)


# Устанавливаем глобальный перехватчик сразу после настройки логирования
sys.excepthook = _global_excepthook

# Импорты после настройки логирования
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.config.config_repository_impl import ConfigRepositoryImpl
from src.infrastructure.audio.microphone_capture import MicrophoneCapture
from src.application.use_cases.start_listening_use_case import StartListeningUseCase
from src.application.use_cases.stop_listening_use_case import StopListeningUseCase
from src.presentation.controllers.main_window_controller import MainWindowController
from src.presentation.gui.main_window import MainWindow
from src.presentation.gui.splash_screen import SplashScreen


def create_command_analyzer(config_repository, config, status_callback=None):
    """Создать анализатор команд по конфигу (пресет + системные команды).

    Используется PhoneticCommandAnalyzer или PhoneticCommandAnalyzerV2 (фонетика + Левенштейн).

    Args:
        config_repository: Репозиторий конфигурации.
        config: Объединённый конфиг (с учётом override).
        status_callback: Опциональный callback для статуса загрузки.

    Returns:
        Экземпляр PhoneticCommandAnalyzer/PhoneticCommandAnalyzerV2 или None.
    """
    def _noop(_):
        pass
    status_cb = status_callback if status_callback is not None else _noop
    analyzer_config = config.get("command_analyzer", {})
    commands_preset_name = analyzer_config.get(
        "commands_default_preset", "mw5mercs.default.json"
    )
    commands_preset_path = f"./presets/{commands_preset_name}"
    max_ngram_length = analyzer_config.get("max_ngram_length", 4)
    
    # Выбор версии анализатора (v1 или v2)
    analyzer_version = analyzer_config.get("analyzer_version", "v1")
    
    command_analyzer = None
    try:
        from src.infrastructure.command.command_schema_repository import (
            CommandSchemaRepository,
        )
        from src.infrastructure.command.system_commands import get_system_schemas
        from src.domain.entities.command import LeafCommand
        
        # Импортируем нужную версию анализатора
        if analyzer_version == "v2":
            from src.infrastructure.command.phonetic_command_analyzer_v2 import (
                PhoneticCommandAnalyzerV2 as AnalyzerClass,
            )
            analyzer_name = "PhoneticCommandAnalyzerV2"
        else:
            from src.infrastructure.command.phonetic_command_analyzer import (
                PhoneticCommandAnalyzer as AnalyzerClass,
            )
            analyzer_name = "PhoneticCommandAnalyzer"
        
        schema_repository = CommandSchemaRepository(config_path=commands_preset_path)
        
        # Пробуем загрузить как command nodes (поддержка compound команд)
        try:
            command_nodes = schema_repository.get_command_nodes()
            system_schemas = get_system_schemas()
            
            # Конвертируем системные схемы в LeafCommand для добавления к командам
            system_nodes = []
            for schema in system_schemas:
                system_nodes.append(LeafCommand(
                    name=schema.name,
                    type="command",
                    phrase_variations=schema.phrase_variations,
                    action=schema.action,
                    priority=schema.priority
                ))
            
            all_nodes = system_nodes + command_nodes
            
            if not command_nodes:
                logger.warning("No command nodes found, command analyzer disabled")
            else:
                status_cb(f"Инициализация анализатора ({analyzer_name} + Compound)...")
                phoneme_thresholds = analyzer_config.get(
                    "phonetic_phoneme_thresholds", [0.90, 0.85, 0.80]
                )
                char_thresholds = analyzer_config.get(
                    "phonetic_char_thresholds", [0.85, 0.75, 0.70]
                )
                command_analyzer = AnalyzerClass(
                    command_nodes=all_nodes,
                    phoneme_thresholds=phoneme_thresholds,
                    levenshtein_thresholds=char_thresholds,
                    max_ngram_length=max_ngram_length,
                )
                logger.info(
                    "%s initialized: %d command nodes (compound commands supported)",
                    analyzer_name,
                    len(all_nodes),
                )
        except Exception as e:
            # Fallback на старый метод для обратной совместимости
            logger.warning("Failed to load command nodes, falling back to schemas: %s", e)
            schemas = schema_repository.get_schemas()
            all_schemas = get_system_schemas() + schemas
            if not schemas:
                logger.warning("No command schemas found, command analyzer disabled")
            else:
                status_cb(f"Инициализация анализатора ({analyzer_name})...")
                phoneme_thresholds = analyzer_config.get(
                    "phonetic_phoneme_thresholds", [0.90, 0.85, 0.80]
                )
                char_thresholds = analyzer_config.get(
                    "phonetic_char_thresholds", [0.85, 0.75, 0.70]
                )
                command_analyzer = AnalyzerClass(
                    schemas=all_schemas,
                    phoneme_thresholds=phoneme_thresholds,
                    levenshtein_thresholds=char_thresholds,
                    max_ngram_length=max_ngram_length,
                )
                logger.info(
                    "%s initialized: %d commands",
                    analyzer_name,
                    len(all_schemas),
                )
    except FileNotFoundError as e:
        logger.warning("Commands config not found, command analyzer disabled: %s", e)
    except ImportError as e:
        logger.warning("Command analyzer dependency missing: %s", e)
        logger.warning("Command analyzer disabled due to missing dependency")
    except Exception as e:
        logger.warning(
            "Failed to initialize command analyzer: %s", e, exc_info=True
        )
        logger.warning("Command analyzer disabled due to initialization error")
    return command_analyzer


def create_dependencies(
    base_config_path: str = "config/app_config.yaml",
    override_config_path: str = "config/app_config.override.yaml",
    status_callback=None
):
    """Создать все зависимости приложения.
    
    Args:
        base_config_path: Путь к базовому файлу конфигурации (настройки по умолчанию).
        override_config_path: Путь к файлу переопределений (пользовательские настройки).
        status_callback: Callback для обновления статуса загрузки.
    
    Returns:
        Кортеж с созданными зависимостями.
    """
    def update_status(text):
        if status_callback:
            status_callback(text)
    
    logger.info("Initializing dependencies...")
    update_status("Загрузка конфигурации...")
    
    # Загрузка конфигурации с поддержкой переопределений
    config_loader = ConfigLoader(
        base_config_path=base_config_path,
        override_config_path=override_config_path
    )
    config_repository = ConfigRepositoryImpl(config_loader)
    config = config_repository.get_all_config()
    
    # Аудио конфигурация
    audio_config = config.get('audio', {})
    sample_rate = audio_config.get('sample_rate', 16000)
    channels = audio_config.get('channels', 1)
    chunk_size = audio_config.get('chunk_size', 4096)
    device_index = config_repository.get_audio_device()
    
    update_status("Инициализация аудио...")
    
    # Создание аудио захвата
    audio_capture = MicrophoneCapture(
        sample_rate=sample_rate,
        channels=channels,
        chunk_size=chunk_size,
        device_index=device_index
    )
    
    # Создание STT движка (Vosk по умолчанию или faster-whisper)
    stt_config = config.get('stt', {})
    stt_engine_name = (stt_config.get('engine') or 'vosk').strip().lower()

    if stt_engine_name.replace("-", "_") == "faster_whisper":
        fw_cfg = stt_config.get('faster_whisper') or {}
        fw_model = fw_cfg.get('model', 'small')
        fw_device = fw_cfg.get('device', 'cpu')
        fw_compute = fw_cfg.get('compute_type', 'int8')
        fw_language = fw_cfg.get('language', stt_config.get('language', 'ru'))
        if fw_language is not None and isinstance(fw_language, str) and fw_language.lower() in ('', 'auto'):
            fw_language = None
        fw_beam = int(fw_cfg.get('beam_size', 5))
        fw_max_pending = int(fw_cfg.get('max_pending_segments', 2))
        fw_prompt = fw_cfg.get('initial_prompt')
        fw_vad_filter = bool(fw_cfg.get('vad_filter', False))
        fw_word_ts = bool(fw_cfg.get('word_timestamps', False))

        update_status("Загрузка faster-whisper...")
        from src.infrastructure.stt.faster_whisper_stt_engine import FasterWhisperSTTEngine

        stt_engine = FasterWhisperSTTEngine(
            model=fw_model,
            sample_rate=sample_rate,
            device=fw_device,
            compute_type=fw_compute,
            language=fw_language,
            beam_size=fw_beam,
            max_pending_segments=fw_max_pending,
            initial_prompt=fw_prompt,
            vad_filter=fw_vad_filter,
            word_timestamps=fw_word_ts,
        )
        logger.info(
            "Using faster-whisper STT: model=%s device=%s compute_type=%s language=%s beam=%s max_pending=%s",
            fw_model,
            fw_device,
            fw_compute,
            fw_language,
            fw_beam,
            fw_max_pending,
        )
    else:
        vosk_cfg = stt_config.get('vosk') or {}
        model_path = vosk_cfg.get('model_path') or stt_config.get(
            'model_path', './models/vosk-model-ru-0.42'
        )
        processing_delay = vosk_cfg.get(
            'processing_delay', stt_config.get('processing_delay', 0.1)
        )
        partial_words = vosk_cfg.get(
            'partial_words', stt_config.get('partial_words', False)
        )
        max_queue_size = vosk_cfg.get(
            'max_queue_size', stt_config.get('max_queue_size', 100)
        )

        update_status("Загрузка модели Vosk...")

        from src.infrastructure.stt.vosk_stt_engine import VoskSTTEngine

        stt_engine = VoskSTTEngine(
            model_path=model_path,
            sample_rate=sample_rate,
            processing_delay=processing_delay,
            partial_words=partial_words,
            max_queue_size=max_queue_size,
        )
        logger.info("Using Vosk STT engine with model: %s", model_path)
        logger.info(
            "STT parameters: processing_delay=%ss, partial_words=%s, max_queue_size=%s",
            processing_delay,
            partial_words,
            max_queue_size,
        )
    
    update_status("Инициализация VAD...")
    
    # Создание VAD (Voice Activity Detection) - ОБЯЗАТЕЛЬНЫЙ компонент
    vad_config = config.get('vad', {})
    try:
        from src.infrastructure.vad.silero_vad import SileroVoiceActivityDetector
        vad = SileroVoiceActivityDetector(
            threshold=vad_config.get('threshold', 0.5),
            sample_rate=sample_rate,
            min_speech_duration_ms=vad_config.get('min_speech_duration_ms', 250),
            min_silence_duration_ms=vad_config.get('min_silence_duration_ms', 300),
            speech_pad_ms=vad_config.get('speech_pad_ms', 30),
            pre_buffer_duration_ms=vad_config.get('pre_buffer_duration_ms', 300)
        )
        logger.info(f"VAD initialized: Silero VAD (threshold={vad_config.get('threshold', 0.5)}, pre_buffer={vad_config.get('pre_buffer_duration_ms', 300)}ms)")
    except ImportError as e:
        logger.critical(f"VAD initialization failed: PyTorch not installed ({e})")
        logger.critical("Install PyTorch: pip install torch torchaudio")
        raise RuntimeError(f"VAD is required but PyTorch is not installed: {e}")
    except Exception as e:
        logger.critical(f"VAD initialization failed: {e}")
        raise RuntimeError(f"VAD initialization failed: {e}")
    
    update_status("Создание компонентов...")
    
    # Создание use cases
    # Временный callback для StartListeningUseCase (будет заменен в контроллере)
    def dummy_callback(result):
        pass
    
    # Создаем use cases (callback будет установлен в контроллере)
    start_listening_use_case = StartListeningUseCase(
        audio_capture=audio_capture,
        stt_engine=stt_engine,
        recognition_callback=dummy_callback,
        vad=vad
    )
    
    stop_listening_use_case = StopListeningUseCase(
        audio_capture=audio_capture,
        stt_engine=stt_engine,
        vad=vad
    )
    
    # Создание сборщика метрик (привязан к VAD событиям)
    from src.infrastructure.metrics.metrics_collector import MetricsCollector
    metrics_collector = MetricsCollector()
    logger.info("Metrics collector initialized (VAD-based)")
    
    # Создание анализатора команд
    update_status("Инициализация анализатора команд...")
    command_analyzer = create_command_analyzer(
        config_repository, config, status_callback=update_status
    )
    
    # Создание симулятора клавиатуры и use case для выполнения команд
    execute_command_use_case = None
    update_status("Инициализация симулятора клавиатуры...")
    try:
        from src.infrastructure.keyboard import PynputKeyboardSimulator
        from src.application.use_cases.execute_command_use_case import ExecuteCommandUseCase

        keyboard_simulator = PynputKeyboardSimulator()
        execute_command_use_case = ExecuteCommandUseCase(keyboard_simulator=keyboard_simulator)

        logger.info("Keyboard simulator and execute command use case initialized")
    except Exception as e:
        logger.warning(f"Failed to initialize keyboard simulator: {e}", exc_info=True)
        logger.warning("Command execution will be disabled")

    # Создание контроллера
    controller = MainWindowController(
        start_listening_use_case=start_listening_use_case,
        stop_listening_use_case=stop_listening_use_case,
        audio_capture=audio_capture,
        stt_engine=stt_engine,
        config_repository=config_repository,
        vad=vad,
        command_analyzer=command_analyzer,
        metrics_collector=metrics_collector,
        execute_command_use_case=execute_command_use_case
    )
    
    logger.info("Dependencies initialized successfully")
    
    return controller, config, config_repository


def main():
    """Главная функция приложения."""
    logger.info("Starting Mech-Comm application...")
    
    # Создание splash-экрана
    splash = SplashScreen()
    
    def on_load_complete(result):
        """Callback после успешной загрузки."""
        controller, config, config_repository = result

        def reload_command_analyzer():
            cfg = config_repository.get_all_config()
            new_analyzer = create_command_analyzer(config_repository, cfg)
            controller.set_command_analyzer(new_analyzer)

        # Закрываем splash-экран
        splash.destroy()

        # Создание главного окна
        gui_config = config.get('gui', {})
        window_size = gui_config.get('window_size', [900, 700])

        app = MainWindow(
            controller=controller,
            on_preset_changed=reload_command_analyzer,
        )
        app.geometry(f"{window_size[0]}x{window_size[1]}")
        
        # Запуск приложения
        logger.info("Application started successfully")
        app.mainloop()
    
    def on_load_error(error_message):
        """Callback при ошибке загрузки."""
        logger.critical(f"Critical error during initialization: {error_message}")
        splash.destroy()
        
        # Показываем окно с ошибкой
        import customtkinter as ctk
        error_window = ctk.CTk()
        error_window.title("Ошибка запуска")
        error_window.geometry("500x200")
        
        ctk.CTkLabel(
            error_window,
            text="Ошибка инициализации",
            font=ctk.CTkFont(size=18, weight="bold")
        ).pack(pady=20)
        
        ctk.CTkLabel(
            error_window,
            text=error_message,
            wraplength=450
        ).pack(pady=10, padx=20)
        
        ctk.CTkButton(
            error_window,
            text="Закрыть",
            command=lambda: sys.exit(1)
        ).pack(pady=20)
        
        error_window.mainloop()
    
    def load_function():
        """Функция загрузки зависимостей."""
        return create_dependencies(
            status_callback=lambda text: splash.after(0, lambda: splash.set_status(text))
        )
    
    # Запускаем загрузку в фоновом потоке
    splash.start_loading(
        load_function=load_function,
        on_complete=on_load_complete,
        on_error=on_load_error
    )
    
    # Запускаем главный цикл splash-экрана
    try:
        splash.mainloop()
    except KeyboardInterrupt:
        logger.info("Application interrupted by user")
    except Exception as e:
        logger.critical(f"Critical error: {e}", exc_info=True)
        sys.exit(1)


if __name__ == "__main__":
    main()
