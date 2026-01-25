"""Silero VAD implementation for voice activity detection."""
import numpy as np
from collections import deque
from typing import Callable, Optional, List
import logging

try:
    import torch
except ImportError:
    torch = None

from src.application.interfaces.voice_activity_detector import (
    VoiceActivityDetector,
    VADResult,
    SpeechState
)

logger = logging.getLogger(__name__)


class SileroVoiceActivityDetector:
    """Реализация детектора голосовой активности на основе Silero VAD.
    
    Silero VAD - это нейросетевой детектор голосовой активности,
    обученный на большом корпусе многоязычных данных.
    
    Использует pre-buffer для захвата начала речи, которое может быть
    пропущено из-за задержки детекции.
    """
    
    def __init__(
        self,
        threshold: float = 0.5,
        sample_rate: int = 16000,
        min_speech_duration_ms: int = 250,
        min_silence_duration_ms: int = 300,
        speech_pad_ms: int = 30,
        pre_buffer_duration_ms: int = 300
    ):
        """Инициализация Silero VAD.
        
        Args:
            threshold: Порог вероятности для определения речи (0.0-1.0).
                      Выше = меньше ложных срабатываний, но можно пропустить тихую речь.
            sample_rate: Частота дискретизации аудио (поддерживается 8000 или 16000).
            min_speech_duration_ms: Минимальная длительность речи в мс для фильтрации шумов.
            min_silence_duration_ms: Минимальная длительность тишины в мс для определения конца речи.
            speech_pad_ms: Padding вокруг сегментов речи в мс.
            pre_buffer_duration_ms: Размер pre-buffer в мс для захвата начала речи.
        
        Raises:
            ImportError: Если PyTorch не установлен.
            ValueError: Если sample_rate не 8000 или 16000.
        """
        if torch is None:
            raise ImportError(
                "PyTorch is not installed. Install it with: pip install torch torchaudio"
            )
        
        if sample_rate not in (8000, 16000):
            raise ValueError(f"Silero VAD supports only 8000 or 16000 Hz, got {sample_rate}")
        
        self._threshold = threshold
        self._sample_rate = sample_rate
        self._min_speech_duration_ms = min_speech_duration_ms
        self._min_silence_duration_ms = min_silence_duration_ms
        self._speech_pad_ms = speech_pad_ms
        self._pre_buffer_duration_ms = pre_buffer_duration_ms
        
        # Конвертируем ms в количество сэмплов
        self._min_speech_samples = int(sample_rate * min_speech_duration_ms / 1000)
        self._min_silence_samples = int(sample_rate * min_silence_duration_ms / 1000)
        
        # Размер чанка, требуемый Silero VAD (512 для 16kHz, 256 для 8kHz)
        self._vad_chunk_size = 512 if sample_rate == 16000 else 256
        
        # Pre-buffer: храним последние N чанков аудио (в bytes) до детекции речи
        # Это позволяет не потерять начало слова
        pre_buffer_samples = int(sample_rate * pre_buffer_duration_ms / 1000)
        self._pre_buffer_max_chunks = max(1, pre_buffer_samples // self._vad_chunk_size)
        self._pre_buffer: deque = deque(maxlen=self._pre_buffer_max_chunks)
        
        # Буфер для накопления входных bytes во время речи
        self._speech_audio_buffer: List[bytes] = []
        
        # Внутренний буфер для накопления сэмплов (для VAD модели)
        self._vad_buffer = np.array([], dtype=np.float32)
        
        # Буфер входных bytes, ожидающих обработки VAD
        self._pending_audio: List[bytes] = []
        
        # Состояние детектора
        self._is_speaking = False
        self._speech_samples_count = 0
        self._silence_samples_count = 0
        self._current_state = SpeechState.SILENCE
        self._previous_state = SpeechState.SILENCE
        
        # Callback для уведомления об изменении состояния
        self._state_callback: Optional[Callable[[SpeechState], None]] = None
        
        # Загрузка модели Silero VAD
        logger.info("Loading Silero VAD model...")
        try:
            self._model, _ = torch.hub.load(
                repo_or_dir='snakers4/silero-vad',
                model='silero_vad',
                force_reload=False,
                onnx=False
            )
            self._model.eval()
            logger.info(
                f"Silero VAD loaded successfully (threshold={threshold}, "
                f"sample_rate={sample_rate}, chunk_size={self._vad_chunk_size}, "
                f"pre_buffer={pre_buffer_duration_ms}ms/{self._pre_buffer_max_chunks} chunks)"
            )
        except Exception as e:
            logger.error(f"Failed to load Silero VAD: {e}")
            raise
    
    def process(self, audio_data: bytes) -> VADResult:
        """Обработать аудио чанк и определить наличие речи.
        
        Внутренне буферизирует аудио и обрабатывает чанками по 512 сэмплов
        (для 16kHz) или 256 сэмплов (для 8kHz), как требует Silero VAD.
        
        При детекции начала речи возвращает pre-buffer + текущие данные,
        чтобы не потерять начало слова.
        
        Args:
            audio_data: Аудио данные в формате bytes (16-bit PCM).
        
        Returns:
            Результат детекции голосовой активности с audio_to_process.
        """
        # Сохраняем входные данные
        self._pending_audio.append(audio_data)
        
        # Конвертируем bytes в numpy array (16-bit PCM -> float32)
        audio_int16 = np.frombuffer(audio_data, dtype=np.int16)
        audio_float = audio_int16.astype(np.float32) / 32768.0
        
        # Добавляем в VAD буфер
        self._vad_buffer = np.concatenate([self._vad_buffer, audio_float])
        
        # Обрабатываем все полные чанки в буфере
        speech_probs = []
        processed_chunks = 0
        
        while len(self._vad_buffer) >= self._vad_chunk_size:
            # Извлекаем чанк нужного размера
            chunk = self._vad_buffer[:self._vad_chunk_size]
            self._vad_buffer = self._vad_buffer[self._vad_chunk_size:]
            
            # Конвертируем в PyTorch tensor и получаем вероятность речи
            audio_tensor = torch.from_numpy(chunk)
            with torch.no_grad():
                speech_prob = self._model(audio_tensor, self._sample_rate).item()
            
            speech_probs.append(speech_prob)
            processed_chunks += 1
        
        # Если не было обработано ни одного чанка, возвращаем текущее состояние
        if not speech_probs:
            return VADResult(
                state=self._current_state,
                audio_data=audio_data,
                audio_to_process=b'',
                probability=0.0
            )
        
        # Усредняем вероятности всех обработанных чанков
        avg_speech_prob = sum(speech_probs) / len(speech_probs)
        
        # Определяем, является ли это речью
        is_speech = avg_speech_prob >= self._threshold
        processed_samples = processed_chunks * self._vad_chunk_size
        
        # Сохраняем предыдущее состояние
        was_speaking = self._is_speaking
        prev_state = self._current_state
        
        # Обновляем состояние на основе детекции
        self._update_state(is_speech, processed_samples)
        
        # Определяем audio_to_process в зависимости от перехода состояния
        audio_to_process = self._get_audio_to_process(was_speaking, prev_state)
        
        # Обновляем pre-buffer (только когда НЕ говорим)
        if not self._is_speaking and self._current_state == SpeechState.SILENCE:
            # Добавляем текущие данные в pre-buffer
            for pending in self._pending_audio:
                self._pre_buffer.append(pending)
        
        # Очищаем pending audio
        self._pending_audio.clear()
        
        # Уведомляем callback при изменении состояния
        if self._current_state != self._previous_state:
            if self._state_callback:
                try:
                    self._state_callback(self._current_state)
                except Exception as e:
                    logger.error(f"Error in VAD state callback: {e}")
            self._previous_state = self._current_state
        
        return VADResult(
            state=self._current_state,
            audio_data=audio_data,
            audio_to_process=audio_to_process,
            probability=avg_speech_prob
        )
    
    def _get_audio_to_process(self, was_speaking: bool, prev_state: SpeechState) -> bytes:
        """Определить аудио данные для передачи в STT.
        
        Args:
            was_speaking: Было ли состояние "речь" до обновления.
            prev_state: Предыдущее состояние.
        
        Returns:
            Аудио данные для STT.
        """
        if self._current_state == SpeechState.SPEECH_START:
            # Начало речи - возвращаем pre-buffer + текущие данные
            pre_buffer_data = b''.join(self._pre_buffer)
            current_data = b''.join(self._pending_audio)
            
            # Очищаем pre-buffer, начинаем накапливать речь
            self._pre_buffer.clear()
            self._speech_audio_buffer.clear()
            
            logger.debug(f"Speech start: pre-buffer={len(pre_buffer_data)} bytes, current={len(current_data)} bytes")
            return pre_buffer_data + current_data
        
        elif self._current_state == SpeechState.SPEECH:
            # Продолжение речи - возвращаем текущие данные
            return b''.join(self._pending_audio)
        
        elif self._current_state == SpeechState.SPEECH_END:
            # Конец речи - возвращаем последние данные
            return b''.join(self._pending_audio)
        
        else:  # SILENCE
            # Тишина - не возвращаем данные для STT
            return b''
    
    def _update_state(self, is_speech: bool, num_samples: int) -> None:
        """Обновить внутреннее состояние детектора.
        
        Реализует логику с гистерезисом для предотвращения
        частых переключений между состояниями.
        
        Args:
            is_speech: Результат детекции речи для текущего чанка.
            num_samples: Количество сэмплов в чанке.
        """
        if not self._is_speaking:
            # Сейчас тишина - проверяем начало речи
            if is_speech:
                self._speech_samples_count += num_samples
                self._silence_samples_count = 0
                
                if self._speech_samples_count >= self._min_speech_samples:
                    # Достаточно сэмплов речи - переходим в состояние речи
                    self._is_speaking = True
                    self._current_state = SpeechState.SPEECH_START
                    logger.debug(f"Speech started (samples={self._speech_samples_count})")
            else:
                # Сбрасываем счетчик речи при тишине
                self._speech_samples_count = 0
                self._current_state = SpeechState.SILENCE
        else:
            # Сейчас речь - проверяем конец речи
            if is_speech:
                self._silence_samples_count = 0
                # Уже в режиме речи, продолжаем
                if self._current_state == SpeechState.SPEECH_START:
                    self._current_state = SpeechState.SPEECH
            else:
                self._silence_samples_count += num_samples
                
                if self._silence_samples_count >= self._min_silence_samples:
                    # Достаточно тишины - речь закончилась
                    self._is_speaking = False
                    self._speech_samples_count = 0
                    self._current_state = SpeechState.SPEECH_END
                    logger.debug(f"Speech ended (silence_samples={self._silence_samples_count})")
                else:
                    # Короткая пауза - продолжаем считать речью
                    if self._current_state == SpeechState.SPEECH_START:
                        self._current_state = SpeechState.SPEECH
    
    def reset(self) -> None:
        """Сбросить внутреннее состояние детектора."""
        self._is_speaking = False
        self._speech_samples_count = 0
        self._silence_samples_count = 0
        self._current_state = SpeechState.SILENCE
        self._previous_state = SpeechState.SILENCE
        
        # Очищаем буферы
        self._vad_buffer = np.array([], dtype=np.float32)
        self._pre_buffer.clear()
        self._speech_audio_buffer.clear()
        self._pending_audio.clear()
        
        # Сбрасываем состояние модели Silero
        if hasattr(self._model, 'reset_states'):
            self._model.reset_states()
        
        logger.debug("VAD state reset")
    
    def set_state_callback(self, callback: Optional[Callable[[SpeechState], None]]) -> None:
        """Установить callback для уведомления об изменении состояния.
        
        Args:
            callback: Функция обратного вызова, вызываемая при изменении состояния.
                     None для отключения уведомлений.
        """
        self._state_callback = callback
    
    def is_speech_active(self) -> bool:
        """Проверить, активна ли речь в данный момент.
        
        Returns:
            True если детектирована речь, False иначе.
        """
        return self._is_speaking
    
    @property
    def threshold(self) -> float:
        """Получить текущий порог детекции."""
        return self._threshold
    
    @threshold.setter
    def threshold(self, value: float) -> None:
        """Установить порог детекции.
        
        Args:
            value: Новое значение порога (0.0-1.0).
        """
        if not 0.0 <= value <= 1.0:
            raise ValueError(f"Threshold must be between 0.0 and 1.0, got {value}")
        self._threshold = value
        logger.info(f"VAD threshold set to {value}")
