"""Config repository implementation."""
from pathlib import Path
from typing import Optional, Dict, Any, List, Tuple
import json
import logging
from src.domain.repositories.config_repository import ConfigRepository
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.command.command_schema_repository import load_preset_metadata

logger = logging.getLogger(__name__)


class ConfigRepositoryImpl:
    """Реализация репозитория конфигурации."""
    
    def __init__(self, config_loader: ConfigLoader):
        """Инициализация репозитория.
        
        Args:
            config_loader: Загрузчик конфигурации.
        """
        self._config_loader = config_loader
        self._config: Dict[str, Any] = {}
        self._load_config()
    
    def _load_config(self) -> None:
        """Загрузить конфигурацию."""
        try:
            self._config = self._config_loader.load()
        except Exception as e:
            logger.error(f"Error loading config: {e}", exc_info=True)
            self._config = self._config_loader._get_default_config()
    
    def get_audio_device(self) -> Optional[int]:
        """Получить индекс выбранного аудио устройства.
        
        Returns:
            Индекс устройства или None для устройства по умолчанию.
        """
        device_index = self._config.get('audio', {}).get('device_index')
        return device_index if device_index is not None else None
    
    def save_audio_device(self, device_index: Optional[int]) -> None:
        """Сохранить индекс аудио устройства.
        
        Args:
            device_index: Индекс устройства или None для устройства по умолчанию.
        """
        if 'audio' not in self._config:
            self._config['audio'] = {}
        
        self._config['audio']['device_index'] = device_index
        
        # Сохраняем только переопределение
        self._config_loader.save_override({'audio': {'device_index': device_index}})
        logger.info(f"Saved audio device index: {device_index}")
    
    def get_stt_model_path(self) -> str:
        """Получить путь к модели STT.
        
        Returns:
            Путь к модели Vosk.
        """
        stt = self._config.get('stt', {})
        vosk = stt.get('vosk') or {}
        return vosk.get('model_path') or stt.get(
            'model_path', './models/vosk-model-ru-0.22'
        )
    
    def save_stt_model_path(self, model_path: str) -> None:
        """Сохранить путь к модели STT.
        
        Args:
            model_path: Путь к модели Vosk.
        """
        if 'stt' not in self._config:
            self._config['stt'] = {}
        if 'vosk' not in self._config['stt']:
            self._config['stt']['vosk'] = {}
        self._config['stt']['vosk']['model_path'] = model_path
        self._config['stt'].pop('model_path', None)

        self._config_loader.save_override(
            {'stt': {'vosk': {'model_path': model_path}}}
        )
        logger.info(f"Saved STT model path: {model_path}")
    
    def scan_vosk_models(self, models_dir: str = "./models") -> List[str]:
        """Сканировать директорию на наличие моделей Vosk.
        
        Ищет папки, начинающиеся с 'vosk-model-' и содержащие необходимые файлы.
        
        Args:
            models_dir: Путь к директории с моделями.
            
        Returns:
            Список путей к найденным моделям.
        """
        models_path = Path(models_dir)
        found_models: List[str] = []
        
        if not models_path.exists():
            logger.warning(f"Models directory not found: {models_dir}")
            return found_models
        
        try:
            for item in models_path.iterdir():
                if item.is_dir() and item.name.startswith('vosk-model-'):
                    # Проверяем наличие ключевых файлов/папок модели
                    if self._is_valid_vosk_model(item):
                        model_path = f"./{models_dir}/{item.name}" if not models_dir.startswith('./') else f"{models_dir}/{item.name}"
                        # Нормализуем путь
                        model_path = str(Path(model_path)).replace('\\', '/')
                        if not model_path.startswith('./'):
                            model_path = './' + model_path
                        found_models.append(model_path)
                        logger.debug(f"Found Vosk model: {item.name}")
            
            found_models.sort()
            logger.info(f"Found {len(found_models)} Vosk models in {models_dir}")
            
        except Exception as e:
            logger.error(f"Error scanning models directory: {e}", exc_info=True)
        
        return found_models
    
    def _is_valid_vosk_model(self, model_path: Path) -> bool:
        """Проверить, является ли директория валидной моделью Vosk.
        
        Args:
            model_path: Путь к директории модели.
            
        Returns:
            True если директория содержит валидную модель Vosk.
        """
        # Проверяем наличие ключевых компонентов модели Vosk
        required_items = ['conf', 'am', 'graph']
        
        for item in required_items:
            if not (model_path / item).exists():
                return False
        
        return True
    
    def get_all_config(self) -> Dict[str, Any]:
        """Получить всю конфигурацию.
        
        Returns:
            Словарь с конфигурацией.
        """
        return self._config.copy()
    
    def save_config(self, config: Dict[str, Any]) -> None:
        """Сохранить конфигурацию.
        
        Args:
            config: Словарь с конфигурацией.
        """
        self._config = config.copy()
        self._config_loader.save(self._config)
        logger.info("Config saved")
    
    def get_commands_default_preset(self) -> str:
        """Получить имя файла активного пресета команд.
        
        Returns:
            Имя файла пресета команд (например, "mw5mercs.default.json").
        """
        analyzer_config = self._config.get('command_analyzer', {})
        preset_name = analyzer_config.get('commands_default_preset', 'mw5mercs.default.json')
        return preset_name
    
    def save_commands_default_preset(self, preset_name: str) -> None:
        """Сохранить имя файла активного пресета команд.
        
        Args:
            preset_name: Имя файла пресета команд (например, "mw5mercs.default.json").
        """
        if 'command_analyzer' not in self._config:
            self._config['command_analyzer'] = {}
        
        self._config['command_analyzer']['commands_default_preset'] = preset_name
        
        # Сохраняем только переопределение
        self._config_loader.save_override({
            'command_analyzer': {
                'commands_default_preset': preset_name
            }
        })
        logger.info(f"Saved commands default preset: {preset_name}")
    
    def scan_command_presets(self) -> List[Tuple[str, str]]:
        """Сканировать директорию на наличие пресетов команд.
        
        Загружает метаданные каждого пресета (title) для отображения в UI.
        Директория presets захардкожена.
            
        Returns:
            Список кортежей (preset_name, preset_title) для доступных пресетов,
            где preset_name - имя файла (например, "mw5mercs.default.json").
        """
        PRESETS_DIR = "./presets"
        presets_path = Path(PRESETS_DIR)
        found_presets: List[Tuple[str, str]] = []
        
        if not presets_path.exists():
            logger.warning(f"Presets directory not found: {PRESETS_DIR}")
            return found_presets
        
        try:
            for preset_file in presets_path.glob("*.json"):
                try:
                    # Загружаем метаданные пресета
                    _, preset_title = load_preset_metadata(str(preset_file))
                    
                    # Используем только имя файла
                    preset_name = preset_file.name
                    
                    found_presets.append((preset_name, preset_title))
                    logger.debug(f"Found preset: {preset_title} ({preset_name})")
                except (FileNotFoundError, json.JSONDecodeError) as e:
                    logger.warning(f"Skipping invalid preset file {preset_file}: {e}")
                    continue
            
            # Сортируем по title для удобства отображения
            found_presets.sort(key=lambda x: x[1])
            logger.info(f"Found {len(found_presets)} command presets in {PRESETS_DIR}")
            
        except Exception as e:
            logger.error(f"Error scanning presets directory: {e}", exc_info=True)
        
        return found_presets
