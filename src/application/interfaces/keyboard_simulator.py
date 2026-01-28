"""Keyboard simulator interface."""
from typing import Protocol


class KeyboardSimulator(Protocol):
    """Протокол для симуляции нажатий клавиш клавиатуры.
    
    Абстракция для движка управления клавиатурой, позволяющая
    заменять реализацию в будущем (например, с pynput на другой движок).
    """
    
    def press_key(self, key: str) -> None:
        """Нажать и отпустить клавишу однократно.
        
        Args:
            key: Название клавиши (например, "a", "space", "shift").
        """
        ...
    
    def hold_key(self, key: str, duration_ms: int) -> None:
        """Удерживать клавишу на указанное время.
        
        Args:
            key: Название клавиши (например, "w", "shift").
            duration_ms: Длительность удержания в миллисекундах.
        """
        ...
    
    def press_key_combination(self, *keys: str) -> None:
        """Нажать комбинацию клавиш одновременно.
        
        Args:
            *keys: Названия клавиш для комбинации (например, "ctrl", "c").
        """
        ...
