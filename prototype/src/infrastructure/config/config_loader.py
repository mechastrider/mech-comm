"""Config loader for YAML configuration with layered override support."""
import yaml
from pathlib import Path
from typing import Dict, Any, Optional
import logging

logger = logging.getLogger(__name__)


class ConfigLoader:
    """Загрузчик конфигурации из YAML файлов с поддержкой переопределений.
    
    Поддерживает двухуровневую конфигурацию:
    - base_config_path: базовые настройки по умолчанию (в git)
    - override_config_path: пользовательские переопределения (не в git)
    """
    
    def __init__(self, base_config_path: str, override_config_path: Optional[str] = None):
        """Инициализация загрузчика.
        
        Args:
            base_config_path: Путь к базовому файлу конфигурации.
            override_config_path: Путь к файлу переопределений (опционально).
        """
        self._base_config_path = Path(base_config_path)
        self._override_config_path = Path(override_config_path) if override_config_path else None
    
    def _load_file(self, path: Path) -> Optional[Dict[str, Any]]:
        """Загрузить конфигурацию из файла.
        
        Args:
            path: Путь к файлу.
            
        Returns:
            Словарь с конфигурацией или None если файл не существует.
        """
        if not path.exists():
            return None
        
        try:
            with open(path, 'r', encoding='utf-8') as f:
                config = yaml.safe_load(f)
                return config if config is not None else {}
        except yaml.YAMLError as e:
            logger.error(f"Error parsing YAML config {path}: {e}", exc_info=True)
            return None
        except Exception as e:
            logger.error(f"Error loading config {path}: {e}", exc_info=True)
            return None
    
    def _deep_merge(self, base: Dict[str, Any], override: Dict[str, Any]) -> Dict[str, Any]:
        """Рекурсивно объединить два словаря.
        
        Значения из override перезаписывают значения из base.
        Для вложенных словарей выполняется рекурсивное слияние.
        
        Args:
            base: Базовый словарь.
            override: Словарь с переопределениями.
            
        Returns:
            Объединенный словарь.
        """
        result = base.copy()
        
        for key, value in override.items():
            if key in result and isinstance(result[key], dict) and isinstance(value, dict):
                result[key] = self._deep_merge(result[key], value)
            else:
                result[key] = value
        
        return result
    
    def load(self) -> Dict[str, Any]:
        """Загрузить конфигурацию с учетом переопределений.
        
        Загружает базовую конфигурацию и объединяет её с переопределениями.
        
        Returns:
            Словарь с объединенной конфигурацией.
        """
        # Загружаем базовую конфигурацию
        base_config = self._load_file(self._base_config_path)
        if base_config is None:
            logger.warning(f"Base config file not found: {self._base_config_path}, using defaults")
            base_config = self._get_default_config()
        
        # Загружаем переопределения если путь указан
        if self._override_config_path:
            override_config = self._load_file(self._override_config_path)
            if override_config:
                logger.info(f"Loaded config overrides from {self._override_config_path}")
                return self._deep_merge(base_config, override_config)
        
        return base_config
    
    def save(self, config: Dict[str, Any]) -> None:
        """Сохранить конфигурацию в файл переопределений.
        
        Сохраняет только в файл переопределений, не изменяя базовую конфигурацию.
        
        Args:
            config: Словарь с конфигурацией для сохранения.
            
        Raises:
            ValueError: Если путь к файлу переопределений не указан.
        """
        if not self._override_config_path:
            raise ValueError("Override config path not specified, cannot save")
        
        try:
            # Создаем директорию если не существует
            self._override_config_path.parent.mkdir(parents=True, exist_ok=True)
            
            with open(self._override_config_path, 'w', encoding='utf-8') as f:
                yaml.dump(config, f, default_flow_style=False, allow_unicode=True, sort_keys=False)
            
            logger.info(f"Config saved to {self._override_config_path}")
        except Exception as e:
            logger.error(f"Error saving config: {e}", exc_info=True)
            raise
    
    def save_override(self, override_values: Dict[str, Any]) -> None:
        """Сохранить только переопределенные значения.
        
        Загружает текущие переопределения, объединяет с новыми и сохраняет.
        
        Args:
            override_values: Словарь с новыми переопределениями.
        """
        if not self._override_config_path:
            raise ValueError("Override config path not specified, cannot save")
        
        # Загружаем текущие переопределения
        current_overrides = self._load_file(self._override_config_path) or {}
        
        # Объединяем с новыми
        merged = self._deep_merge(current_overrides, override_values)
        
        # Сохраняем
        self.save(merged)
    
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
                'engine': 'vosk',
                'language': 'ru',
                'vosk': {
                    'model_path': './models/vosk-model-ru-0.22',
                },
            },
            'gui': {
                'theme': 'dark',
                'window_size': [900, 700],
                'recognition_log_max_entries': 100
            }
        }
