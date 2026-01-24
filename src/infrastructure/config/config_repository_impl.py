"""Config repository implementation."""
from typing import Optional, Dict, Any
from src.domain.repositories.config_repository import ConfigRepository
from src.infrastructure.config.config_loader import ConfigLoader
import logging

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
        self._config_loader.save(self._config)
        logger.info(f"Saved audio device index: {device_index}")
    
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
