"""File config repository."""
from pathlib import Path
from typing import Dict, Any
import json
import logging

logger = logging.getLogger(__name__)


class FileConfigRepository:
    """Репозиторий для сохранения конфигурации в файл."""
    
    def __init__(self, file_path: str):
        """Инициализация репозитория.
        
        Args:
            file_path: Путь к файлу конфигурации.
        """
        self._file_path = Path(file_path)
    
    def save(self, data: Dict[str, Any]) -> None:
        """Сохранить данные в файл.
        
        Args:
            data: Данные для сохранения.
        """
        try:
            self._file_path.parent.mkdir(parents=True, exist_ok=True)
            
            with open(self._file_path, 'w', encoding='utf-8') as f:
                json.dump(data, f, indent=2, ensure_ascii=False)
            
            logger.info(f"Data saved to {self._file_path}")
        except Exception as e:
            logger.error(f"Error saving data: {e}", exc_info=True)
            raise
    
    def load(self) -> Dict[str, Any]:
        """Загрузить данные из файла.
        
        Returns:
            Загруженные данные или пустой словарь если файл не существует.
        """
        if not self._file_path.exists():
            logger.warning(f"Config file not found: {self._file_path}, returning empty dict")
            return {}
        
        try:
            with open(self._file_path, 'r', encoding='utf-8') as f:
                return json.load(f)
        except json.JSONDecodeError as e:
            logger.error(f"Error parsing JSON config: {e}", exc_info=True)
            return {}
        except Exception as e:
            logger.error(f"Error loading config: {e}", exc_info=True)
            return {}
