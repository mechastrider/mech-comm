"""Microphone capture implementation using sounddevice."""
import sounddevice as sd
import numpy as np
import threading
from typing import Callable, Optional, List
from src.application.interfaces.audio_capture import AudioCapture, AudioDevice
from src.infrastructure.audio.audio_device_manager import AudioDeviceManager
import logging

logger = logging.getLogger(__name__)


class MicrophoneCapture:
    """Реализация захвата аудио с микрофона через sounddevice."""
    
    def __init__(
        self,
        sample_rate: int = 16000,
        channels: int = 1,
        chunk_size: int = 4096,
        device_index: Optional[int] = None
    ):
        """Инициализация захвата микрофона.
        
        Args:
            sample_rate: Частота дискретизации (по умолчанию 16000).
            channels: Количество каналов (по умолчанию 1 - моно).
            chunk_size: Размер чанка аудио данных.
            device_index: Индекс устройства или None для устройства по умолчанию.
        """
        self._sample_rate = sample_rate
        self._channels = channels
        self._chunk_size = chunk_size
        self._device_index = device_index
        self._is_listening = False
        self._stream = None
        self._callback: Optional[Callable[[bytes], None]] = None
        self._level_callback: Optional[Callable[[float], None]] = None
        self._thread: Optional[threading.Thread] = None
        self._stop_event = threading.Event()
    
    def start(self, callback: Callable[[bytes], None]) -> None:
        """Начать захват аудио.
        
        Args:
            callback: Функция обратного вызова для аудио данных.
        """
        if self._is_listening:
            logger.warning("Already listening")
            return
        
        self._callback = callback
        self._stop_event.clear()
        
        try:
            # Создаем поток для захвата аудио
            self._thread = threading.Thread(target=self._audio_loop, daemon=True)
            self._thread.start()
            self._is_listening = True
            logger.info(f"Started audio capture (device: {self._device_index}, rate: {self._sample_rate})")
        except Exception as e:
            logger.error(f"Error starting audio capture: {e}", exc_info=True)
            self._is_listening = False
            raise
    
    def stop(self) -> None:
        """Остановить захват аудио."""
        if not self._is_listening:
            return
        
        self._is_listening = False
        self._stop_event.set()
        
        if self._stream is not None:
            try:
                self._stream.stop()
                self._stream.close()
            except Exception as e:
                logger.error(f"Error stopping stream: {e}", exc_info=True)
            finally:
                self._stream = None
        
        if self._thread is not None:
            self._thread.join(timeout=1.0)
            self._thread = None
        
        logger.info("Stopped audio capture")
    
    def _audio_loop(self) -> None:
        """Основной цикл захвата аудио."""
        try:
            def audio_callback(indata: np.ndarray, frames: int, time_info, status) -> None:
                """Callback для sounddevice."""
                if status:
                    logger.warning(f"Audio callback status: {status}")
                
                if self._stop_event.is_set():
                    return
                
                # Вычисляем уровень громкости (RMS)
                if self._level_callback:
                    try:
                        # RMS (Root Mean Square) для вычисления уровня
                        rms = np.sqrt(np.mean(indata**2))
                        # Нормализуем к диапазону 0-1 (может быть больше 1 при перегрузке)
                        level = float(rms)
                        self._level_callback(level)
                    except Exception as e:
                        logger.error(f"Error in level callback: {e}", exc_info=True)
                
                # Конвертируем numpy array в bytes
                audio_bytes = (indata * 32767).astype(np.int16).tobytes()
                
                if self._callback:
                    try:
                        self._callback(audio_bytes)
                    except Exception as e:
                        logger.error(f"Error in audio callback: {e}", exc_info=True)
            
            # Открываем поток
            self._stream = sd.InputStream(
                device=self._device_index,
                channels=self._channels,
                samplerate=self._sample_rate,
                blocksize=self._chunk_size,
                callback=audio_callback,
                dtype=np.float32
            )
            
            self._stream.start()
            
            # Ждем пока не будет остановлено
            while not self._stop_event.is_set():
                self._stop_event.wait(0.1)
        
        except Exception as e:
            logger.error(f"Error in audio loop: {e}", exc_info=True)
            self._is_listening = False
        finally:
            if self._stream is not None:
                try:
                    self._stream.stop()
                    self._stream.close()
                except Exception:
                    pass
                self._stream = None
    
    def get_devices(self) -> List[AudioDevice]:
        """Получить список доступных аудио устройств.
        
        Returns:
            Список доступных устройств.
        """
        return AudioDeviceManager.get_devices()
    
    def set_device(self, device_index: Optional[int]) -> None:
        """Установить устройство для захвата.
        
        Args:
            device_index: Индекс устройства или None для устройства по умолчанию.
        """
        if self._is_listening:
            raise RuntimeError("Cannot change device while listening")
        
        self._device_index = device_index
        logger.info(f"Set audio device to: {device_index}")
    
    def set_level_callback(self, callback: Optional[Callable[[float], None]]) -> None:
        """Установить callback для уровня громкости.
        
        Args:
            callback: Функция обратного вызова, вызываемая с уровнем громкости (0.0-1.0+).
                     None для отключения.
        """
        self._level_callback = callback
    
    def is_listening(self) -> bool:
        """Проверить, идет ли захват аудио.
        
        Returns:
            True если захват активен, False иначе.
        """
        return self._is_listening
