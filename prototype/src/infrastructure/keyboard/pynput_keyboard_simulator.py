"""Pynput keyboard simulator implementation."""
import time
import logging
from typing import Union
from pynput.keyboard import Key, Controller

from src.application.interfaces.keyboard_simulator import KeyboardSimulator

logger = logging.getLogger(__name__)


# Маппинг строковых названий клавиш на объекты pynput.keyboard.Key
KEY_MAPPING: dict[str, Union[str, Key]] = {
    # Специальные клавиши
    "space": Key.space,
    "shift": Key.shift,
    "ctrl": Key.ctrl,
    "alt": Key.alt,
    "enter": Key.enter,
    "tab": Key.tab,
    "esc": Key.esc,
    "backspace": Key.backspace,
    "delete": Key.delete,
    "up": Key.up,
    "down": Key.down,
    "left": Key.left,
    "right": Key.right,
    "home": Key.home,
    "end": Key.end,
    "page_up": Key.page_up,
    "page_down": Key.page_down,
    "insert": Key.insert,
    "f1": Key.f1,
    "f2": Key.f2,
    "f3": Key.f3,
    "f4": Key.f4,
    "f5": Key.f5,
    "f6": Key.f6,
    "f7": Key.f7,
    "f8": Key.f8,
    "f9": Key.f9,
    "f10": Key.f10,
    "f11": Key.f11,
    "f12": Key.f12,
    # Модификаторы (могут быть левые/правые, но используем общие)
    "shift_l": Key.shift_l,
    "shift_r": Key.shift_r,
    "ctrl_l": Key.ctrl_l,
    "ctrl_r": Key.ctrl_r,
    "alt_l": Key.alt_l,
    "alt_r": Key.alt_r,
}


class PynputKeyboardSimulator:
    """Реализация KeyboardSimulator на основе pynput.
    
    Использует pynput.keyboard.Controller для симуляции нажатий клавиш.
    Поддерживает обычные клавиши (буквы, цифры) и специальные клавиши.
    """
    
    def __init__(self):
        """Инициализация симулятора клавиатуры."""
        self._controller = Controller()
        logger.info("PynputKeyboardSimulator initialized")
    
    def press_key(self, key: str) -> None:
        """Нажать и отпустить клавишу однократно.
        
        Args:
            key: Название клавиши (например, "a", "space", "shift").
        
        Raises:
            ValueError: Если клавиша неизвестна или некорректна.
        """
        try:
            key_obj = self._normalize_key(key)
            logger.debug(f"Pressing key: {key} (normalized: {key_obj})")
            
            self._controller.press(key_obj)
            time.sleep(0.05)  # Небольшая задержка для надежности
            self._controller.release(key_obj)
            
            logger.debug(f"Key {key} pressed and released")
        except Exception as e:
            logger.error(f"Error pressing key '{key}': {e}", exc_info=True)
            raise ValueError(f"Failed to press key '{key}': {e}") from e
    
    def hold_key(self, key: str, duration_ms: int) -> None:
        """Удерживать клавишу на указанное время.
        
        Args:
            key: Название клавиши (например, "w", "shift").
            duration_ms: Длительность удержания в миллисекундах.
        
        Raises:
            ValueError: Если клавиша неизвестна или некорректна.
        """
        try:
            key_obj = self._normalize_key(key)
            duration_sec = duration_ms / 1000.0
            
            logger.debug(f"Holding key: {key} for {duration_ms}ms ({duration_sec:.3f}s)")
            
            self._controller.press(key_obj)
            time.sleep(duration_sec)
            self._controller.release(key_obj)
            
            logger.debug(f"Key {key} held and released")
        except Exception as e:
            logger.error(f"Error holding key '{key}' for {duration_ms}ms: {e}", exc_info=True)
            raise ValueError(f"Failed to hold key '{key}': {e}") from e
    
    def press_key_combination(self, *keys: str) -> None:
        """Нажать комбинацию клавиш одновременно.
        
        Args:
            *keys: Названия клавиш для комбинации (например, "ctrl", "c").
        
        Raises:
            ValueError: Если какая-либо клавиша неизвестна или некорректна.
        """
        if not keys:
            logger.warning("No keys provided for combination")
            return
        
        try:
            # Преобразуем все ключи в объекты Key
            key_objects = [self._normalize_key(key) for key in keys]
            
            logger.debug(f"Pressing key combination: {keys}")
            
            # Нажимаем все клавиши последовательно
            for key_obj in key_objects:
                self._controller.press(key_obj)
            
            # Небольшая задержка для надежности
            time.sleep(0.05)
            
            # Отпускаем все клавиши в обратном порядке
            for key_obj in reversed(key_objects):
                self._controller.release(key_obj)
            
            logger.debug(f"Key combination {keys} pressed and released")
        except Exception as e:
            logger.error(f"Error pressing key combination {keys}: {e}", exc_info=True)
            raise ValueError(f"Failed to press key combination {keys}: {e}") from e
    
    def _normalize_key(self, key: str) -> Union[str, Key]:
        """Нормализовать строковое название клавиши в объект Key или строку.
        
        Args:
            key: Строковое название клавиши.
        
        Returns:
            Объект Key для специальных клавиш или строка для обычных.
        
        Raises:
            ValueError: Если клавиша пустая или некорректна.
        """
        if not key or not isinstance(key, str):
            raise ValueError(f"Invalid key: {key}")
        
        key_lower = key.lower().strip()
        
        # Проверяем маппинг специальных клавиш
        if key_lower in KEY_MAPPING:
            return KEY_MAPPING[key_lower]
        
        # Для обычных клавиш (буквы, цифры) возвращаем как есть
        # pynput принимает строки для обычных клавиш
        if len(key_lower) == 1:
            return key_lower
        
        # Если клавиша не найдена и не является одиночным символом
        raise ValueError(f"Unknown key: {key}. Supported keys: single characters or keys from KEY_MAPPING")
