"""Audio device manager."""
import sounddevice as sd
from typing import List, Optional
from src.application.interfaces.audio_capture import AudioDevice
import logging

logger = logging.getLogger(__name__)


class AudioDeviceManager:
    """Менеджер для работы с аудио устройствами."""
    
    @staticmethod
    def get_devices() -> List[AudioDevice]:
        """Получить список доступных аудио устройств.
        
        Returns:
            Список доступных устройств.
        """
        try:
            devices = sd.query_devices()
            result = []
            
            for i, device in enumerate(devices):
                if device['max_input_channels'] > 0:
                    result.append(AudioDevice(
                        index=i,
                        name=device['name'],
                        channels=device['max_input_channels'],
                        sample_rate=device['default_samplerate']
                    ))
            
            return result
        except Exception as e:
            logger.error(f"Error getting audio devices: {e}", exc_info=True)
            return []
    
    @staticmethod
    def get_default_device() -> Optional[int]:
        """Получить индекс устройства по умолчанию.
        
        Returns:
            Индекс устройства по умолчанию или None.
        """
        try:
            return sd.default.device[0]  # [input, output]
        except Exception as e:
            logger.error(f"Error getting default device: {e}", exc_info=True)
            return None
