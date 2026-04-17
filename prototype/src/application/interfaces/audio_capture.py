"""Audio capture interface."""
from typing import Protocol, Callable, List, Optional
from dataclasses import dataclass


@dataclass
class AudioDevice:
    """Информация об аудио устройстве."""
    index: int
    name: str
    channels: int
    sample_rate: float


class AudioCapture(Protocol):
    """Протокол для захвата аудио с микрофона."""
    
    def start(self, callback: Callable[[bytes], None]) -> None:
        """Начать захват аудио.
        
        Args:
            callback: Функция обратного вызова, вызываемая при получении аудио данных.
        """
        ...
    
    def stop(self) -> None:
        """Остановить захват аудио."""
        ...
    
    def get_devices(self) -> List[AudioDevice]:
        """Получить список доступных аудио устройств.
        
        Returns:
            Список доступных устройств.
        """
        ...
    
    def set_device(self, device_index: Optional[int]) -> None:
        """Установить устройство для захвата.
        
        Args:
            device_index: Индекс устройства или None для устройства по умолчанию.
        """
        ...
    
    def is_listening(self) -> bool:
        """Проверить, идет ли захват аудио.
        
        Returns:
            True если захват активен, False иначе.
        """
        ...
