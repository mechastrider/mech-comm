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
    
    # Создание STT движка (Vosk - обязателен)
    stt_config = config.get('stt', {})
    model_path = stt_config.get('model_path', './models/vosk-model-ru-0.42')
    processing_delay = stt_config.get('processing_delay', 0.1)
    partial_words = stt_config.get('partial_words', False)
    max_queue_size = stt_config.get('max_queue_size', 100)
    
    update_status(f"Загрузка модели Vosk...")
    
    from src.infrastructure.stt.vosk_stt_engine import VoskSTTEngine
    stt_engine = VoskSTTEngine(
        model_path=model_path,
        sample_rate=sample_rate,
        processing_delay=processing_delay,
        partial_words=partial_words,
        max_queue_size=max_queue_size
    )
    logger.info(f"Using Vosk STT engine with model: {model_path}")
    logger.info(f"STT parameters: processing_delay={processing_delay}s, partial_words={partial_words}, max_queue_size={max_queue_size}")
    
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
    command_analyzer = None
    
    analyzer_config = config.get('command_analyzer', {})
    # Получаем имя файла пресета из конфига
    commands_preset_name = analyzer_config.get('commands_default_preset', 'mw5mercs.default.json')
    # Формируем полный путь к пресету (директория захардкожена)
    commands_preset_path = f"./presets/{commands_preset_name}"
    similarity_thresholds = analyzer_config.get(
        'similarity_thresholds', [0.92, 0.85, 0.75]
    )
    embedding_model = analyzer_config.get('embedding_model', 'paraphrase-multilingual-MiniLM-L12-v2')
    max_ngram_length = analyzer_config.get('max_ngram_length', 4)
    
    try:
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
        from src.infrastructure.command.phrase_command_analyzer import PhraseCommandAnalyzer
        from src.infrastructure.command.phonetic_matcher import (
            PhoneticMatcher,
            DEFAULT_PHONEME_THRESHOLD,
            DEFAULT_LEVENSHTEIN_THRESHOLD,
        )
        from src.infrastructure.embeddings.embedding_service import EmbeddingService

        # Настройки PhoneticMatcher из конфига
        phonetic_config = analyzer_config.get('phonetic_matcher', {})
        phoneme_threshold = phonetic_config.get('phoneme_threshold', DEFAULT_PHONEME_THRESHOLD)
        levenshtein_threshold = phonetic_config.get('levenshtein_threshold', DEFAULT_LEVENSHTEIN_THRESHOLD)

        # Загружаем схемы команд из пресета
        schema_repository = CommandSchemaRepository(config_path=commands_preset_path)
        schemas = schema_repository.get_schemas()

        if schemas:
            update_status("Загрузка модели эмбеддингов...")

            # Создаём сервис эмбеддингов
            embedding_service = EmbeddingService(
                model_name=embedding_model,
                cache_embeddings=True
            )

            # Фразы для PhoneticMatcher: все phrase_variations + синонимы типичных ошибок Vosk
            grammar_phrases = []
            for schema in schemas:
                for phrase in schema.phrase_variations:
                    if phrase and phrase.strip():
                        grammar_phrases.append(phrase.strip().lower())
            grammar_phrases.extend(["атакую"])  # "а такую" → атакую (фонемно совпадает)

            phonetic_matcher = PhoneticMatcher(
                phrases=grammar_phrases,
                phoneme_threshold=phoneme_threshold,
                levenshtein_threshold=levenshtein_threshold,
            )

            # Создаём фразовый анализатор команд
            command_analyzer = PhraseCommandAnalyzer(
                embedding_service=embedding_service,
                schemas=schemas,
                similarity_thresholds=similarity_thresholds,
                max_ngram_length=max_ngram_length,
                phonetic_matcher=phonetic_matcher,
            )

            logger.info(
                f"PhraseCommandAnalyzer initialized: {len(schemas)} commands, "
                f"similarity_thresholds={similarity_thresholds}, max_ngram={max_ngram_length}, "
                f"model={embedding_model}, phonetic_matcher=enabled"
            )
        else:
            logger.warning("No command schemas found, command analyzer disabled")
            
    except FileNotFoundError as e:
        logger.warning(f"Commands config not found, command analyzer disabled: {e}")
    except Exception as e:
        logger.warning(f"Failed to initialize command analyzer: {e}", exc_info=True)
        logger.warning("Command analyzer disabled due to initialization error")
    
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
    
    return controller, config


def main():
    """Главная функция приложения."""
    logger.info("Starting Mech-Comm application...")
    
    # Создание splash-экрана
    splash = SplashScreen()
    
    def on_load_complete(result):
        """Callback после успешной загрузки."""
        controller, config = result
        
        # Закрываем splash-экран
        splash.destroy()
        
        # Создание главного окна
        gui_config = config.get('gui', {})
        window_size = gui_config.get('window_size', [900, 700])
        
        app = MainWindow(controller=controller)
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
