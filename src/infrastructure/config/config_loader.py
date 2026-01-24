"""Config loader for YAML configuration."""
import yaml
from pathlib import Path
from typing import Dict, Any, Optional
import logging

logger = logging.getLogger(__name__)


class ConfigLoader:
    """Загрузчик конфигурации из YAML файла."""
    
    def __init__(self, config_path: str):
        """Инициализация загрузчика.
        
        Args:
            config_path: Путь к файлу конфигурации.
        """
        self._config_path = Path(config_path)
    
    def load(self) -> Dict[str, Any]:
        """Загрузить конфигурацию из файла.
        
        Returns:
            Словарь с конфигурацией.
        
        Raises:
            FileNotFoundError: Если файл конфигурации не найден.
            yaml.YAMLError: Если файл содержит невалидный YAML.
        """
        if not self._config_path.exists():
            logger.warning(f"Config file not found: {self._config_path}, using defaults")
            return self._get_default_config()
        
        try:
            with open(self._config_path, 'r', encoding='utf-8') as f:
                config = yaml.safe_load(f)
                if config is None:
                    return self._get_default_config()
                return config
        except yaml.YAMLError as e:
            logger.error(f"Error parsing YAML config: {e}", exc_info=True)
            raise
        except Exception as e:
            logger.error(f"Error loading config: {e}", exc_info=True)
            raise
    
    def save(self, config: Dict[str, Any]) -> None:
        """Сохранить конфигурацию в файл.
        
        Args:
            config: Словарь с конфигурацией.
        """
        try:
            # Создаем директорию если не существует
            self._config_path.parent.mkdir(parents=True, exist_ok=True)
            
            with open(self._config_path, 'w', encoding='utf-8') as f:
                yaml.dump(config, f, default_flow_style=False, allow_unicode=True, sort_keys=False)
            
            logger.info(f"Config saved to {self._config_path}")
        except Exception as e:
            logger.error(f"Error saving config: {e}", exc_info=True)
            raise
    
    @staticmethod
    def _get_default_config() -> Dict[str, Any]:
        """Получить конфигурацию по умолчанию.
        
        Returns:
            Словарь с конфигурацией по умолчанию.
        """
        return {
            'audio': {
                'sample_rate': 16000,
                'channels': 1,
                'device_index': None,
                'chunk_size': 4096
            },
            'stt': {
                'model_path': './models/vosk-model-ru-0.22',
                'language': 'ru'
            },
            'gui': {
                'theme': 'dark',
                'window_size': [900, 700],
                'recognition_log_max_entries': 100
            }
        }
