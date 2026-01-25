"""Main entry point for the application."""
import sys
import logging
from pathlib import Path

# Настройка логирования
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s',
    handlers=[
        logging.StreamHandler(sys.stdout),
        logging.FileHandler('app.log', encoding='utf-8')
    ]
)

logger = logging.getLogger(__name__)

# Импорты после настройки логирования
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.config.config_repository_impl import ConfigRepositoryImpl
from src.infrastructure.audio.microphone_capture import MicrophoneCapture
from src.application.use_cases.start_listening_use_case import StartListeningUseCase
from src.application.use_cases.stop_listening_use_case import StopListeningUseCase
from src.presentation.controllers.main_window_controller import MainWindowController
from src.presentation.gui.main_window import MainWindow


def create_dependencies(config_path: str = "config/app_config.yaml"):
    """Создать все зависимости приложения.
    
    Args:
        config_path: Путь к файлу конфигурации.
    
    Returns:
        Кортеж с созданными зависимостями.
    """
    logger.info("Initializing dependencies...")
    
    # Загрузка конфигурации
    config_loader = ConfigLoader(config_path)
    config_repository = ConfigRepositoryImpl(config_loader)
    config = config_repository.get_all_config()
    
    # Аудио конфигурация
    audio_config = config.get('audio', {})
    sample_rate = audio_config.get('sample_rate', 16000)
    channels = audio_config.get('channels', 1)
    chunk_size = audio_config.get('chunk_size', 4096)
    threshold = audio_config.get('threshold', 0.1)
    min_silence_duration = audio_config.get('min_silence_duration', 0.5)
    device_index = config_repository.get_audio_device()
    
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
    
    # Создание VAD (Voice Activity Detection)
    vad = None
    vad_config = config.get('vad', {})
    if vad_config.get('enabled', True):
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
            logger.info(f"VAD enabled: Silero VAD (threshold={vad_config.get('threshold', 0.5)}, pre_buffer={vad_config.get('pre_buffer_duration_ms', 300)}ms)")
        except ImportError as e:
            logger.warning(f"VAD disabled: PyTorch not installed ({e})")
        except Exception as e:
            logger.warning(f"VAD disabled: Failed to initialize ({e})")
    else:
        logger.info("VAD disabled by configuration")
    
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
    
    # Создание сборщика метрик
    from src.infrastructure.metrics.metrics_collector import MetricsCollector
    metrics_collector = MetricsCollector(threshold=threshold, min_silence_duration=min_silence_duration)
    logger.info(f"Metrics collector initialized with threshold={threshold}, min_silence_duration={min_silence_duration}s")
    
    # Создание контроллера
    controller = MainWindowController(
        start_listening_use_case=start_listening_use_case,
        stop_listening_use_case=stop_listening_use_case,
        audio_capture=audio_capture,
        stt_engine=stt_engine,
        config_repository=config_repository,
        metrics_collector=metrics_collector,
        vad=vad
    )
    
    logger.info("Dependencies initialized successfully")
    
    return controller, config


def main():
    """Главная функция приложения."""
    try:
        logger.info("Starting Mech-Comm application...")
        
        # Создание зависимостей
        controller, config = create_dependencies()
        
        # Создание главного окна
        gui_config = config.get('gui', {})
        window_size = gui_config.get('window_size', [900, 700])
        
        app = MainWindow(controller=controller)
        app.geometry(f"{window_size[0]}x{window_size[1]}")
        
        # Запуск приложения
        logger.info("Application started successfully")
        app.mainloop()
        
    except KeyboardInterrupt:
        logger.info("Application interrupted by user")
    except Exception as e:
        logger.critical(f"Critical error: {e}", exc_info=True)
        sys.exit(1)
    finally:
        logger.info("Application stopped")


if __name__ == "__main__":
    main()
