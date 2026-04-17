"""Config repository protocol."""
from typing import Protocol, Optional, Dict, Any


class ConfigRepository(Protocol):
    """Протокол для работы с конфигурацией."""
    
    def get_audio_device(self) -> Optional[int]:
        """Получить индекс выбранного аудио устройства.
        
        Returns:
            Индекс устройства или None для устройства по умолчанию.
        """
        ...
    
    def save_audio_device(self, device_index: Optional[int]) -> None:
        """Сохранить индекс аудио устройства.
        
        Args:
            device_index: Индекс устройства или None для устройства по умолчанию.
        """
        ...
    
    def get_all_config(self) -> Dict[str, Any]:
        """Получить всю конфигурацию.
        
        Returns:
            Словарь с конфигурацией.
        """
        ...
    
    def save_config(self, config: Dict[str, Any]) -> None:
        """Сохранить конфигурацию.
        
        Args:
            config: Словарь с конфигурацией.
        """
        ...
