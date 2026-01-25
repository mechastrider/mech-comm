"""Vosk STT engine implementation for streaming speech recognition."""
import json
import threading
from pathlib import Path
from typing import Callable, Optional, List
from datetime import datetime

try:
    import vosk
except ImportError:
    vosk = None

from src.application.interfaces.stt_engine import STTEngine
from src.domain.entities.recognition_result import RecognitionResult
import logging

logger = logging.getLogger(__name__)


class VoskSTTEngine:
    """Реализация STT движка на основе Vosk для потокового распознавания речи."""
    
    def __init__(
        self, 
        model_path: str, 
        sample_rate: int = 16000,
        processing_delay: float = 0.1,
        partial_words: bool = False,
        max_queue_size: int = 100
    ):
        """Инициализация Vosk STT движка.
        
        Args:
            model_path: Путь к модели Vosk.
            sample_rate: Частота дискретизации аудио (по умолчанию 16000 Hz).
            processing_delay: Задержка в цикле обработки в секундах (по умолчанию 0.1).
                             Меньше значение = меньше задержка, но больше нагрузка на CPU.
            partial_words: Включить частичные слова в промежуточных результатах (по умолчанию False).
                          Позволяет получать более частые обновления.
            max_queue_size: Максимальный размер очереди аудио чанков (по умолчанию 100).
                           При переполнении старые чанки отбрасываются для предотвращения накопления задержки.
        
        Raises:
            ImportError: Если библиотека vosk не установлена.
            FileNotFoundError: Если модель не найдена.
        """
        if vosk is None:
            raise ImportError(
                "Vosk library is not installed. Install it with: pip install vosk"
            )
        
        model_path_obj = Path(model_path)
        if not model_path_obj.exists():
            raise FileNotFoundError(f"Vosk model not found at: {model_path}")
        
        logger.info(f"Loading Vosk model from: {model_path}")
        self._model = vosk.Model(str(model_path_obj))
        self._sample_rate = sample_rate
        self._recognizer: Optional[vosk.KaldiRecognizer] = None
        
        self._processing_delay = processing_delay
        self._partial_words = partial_words
        self._max_queue_size = max_queue_size
        
        self._is_streaming = False
        self._callback: Optional[Callable[[RecognitionResult], None]] = None
        self._thread: Optional[threading.Thread] = None
        self._stop_event = threading.Event()
        self._audio_queue: List[bytes] = []
        self._queue_lock = threading.Lock()
        
        logger.info(f"Vosk STT engine initialized successfully (processing_delay={processing_delay}, partial_words={partial_words}, max_queue_size={max_queue_size})")
    
    def recognize(self, audio_data: bytes) -> RecognitionResult:
        """Распознать речь из аудио данных.
        
        Args:
            audio_data: Аудио данные в формате bytes (16-bit PCM).
        
        Returns:
            Результат распознавания.
        """
        if not self._recognizer:
            self._recognizer = vosk.KaldiRecognizer(self._model, self._sample_rate)
            self._recognizer.SetWords(True)  # Включаем извлечение слов
        
        if self._recognizer.AcceptWaveform(audio_data):
            # Финальный результат
            result_json = json.loads(self._recognizer.Result())
            return self._parse_result(result_json, is_final=True)
        else:
            # Промежуточный результат
            result_json = json.loads(self._recognizer.PartialResult())
            return self._parse_result(result_json, is_final=False)
    
    def start_streaming(self, callback: Callable[[RecognitionResult], None]) -> None:
        """Начать потоковое распознавание.
        
        Args:
            callback: Функция обратного вызова для результатов распознавания.
        """
        if self._is_streaming:
            logger.warning("STT engine is already streaming")
            return
        
        self._callback = callback
        self._stop_event.clear()
        self._is_streaming = True
        
        # Создаем новый распознаватель для потокового режима
        self._recognizer = vosk.KaldiRecognizer(self._model, self._sample_rate)
        self._recognizer.SetWords(True)  # Включаем извлечение слов
        
        # Включаем частичные слова для более частых промежуточных результатов
        if self._partial_words:
            self._recognizer.SetPartialWords(True)
        
        # Очищаем очередь
        with self._queue_lock:
            self._audio_queue.clear()
        
        # Запускаем поток для обработки аудио
        self._thread = threading.Thread(target=self._streaming_loop, daemon=True)
        self._thread.start()
        
        logger.info("Started Vosk STT streaming")
    
    def stop_streaming(self) -> None:
        """Остановить потоковое распознавание."""
        if not self._is_streaming:
            return
        
        self._is_streaming = False
        self._stop_event.set()
        
        if self._thread is not None:
            self._thread.join(timeout=2.0)
            self._thread = None
        
        # Получаем финальный результат перед остановкой
        if self._recognizer:
            try:
                final_result_json = json.loads(self._recognizer.FinalResult())
                result = self._parse_result(final_result_json, is_final=True)
                if result.text and self._callback:
                    logger.info(f"Распознано (финально): '{result.text}' | Слова: {result.words}")
                    self._callback(result)
            except Exception as e:
                logger.debug(f"Error getting final result: {e}")
        
        self._recognizer = None
        logger.info("Stopped Vosk STT streaming")
    
    def process_audio_chunk(self, audio_data: bytes) -> None:
        """Обработать чанк аудио данных в потоковом режиме.
        
        Args:
            audio_data: Аудио данные в формате bytes (16-bit PCM).
        """
        if not self._is_streaming:
            return
        
        with self._queue_lock:
            # Ограничиваем размер очереди для предотвращения накопления задержки
            if len(self._audio_queue) >= self._max_queue_size:
                # Удаляем старые чанки при переполнении
                self._audio_queue.pop(0)
            self._audio_queue.append(audio_data)
    
    def finalize_utterance(self) -> None:
        """Принудительно завершить текущую фразу и получить финальный результат.
        
        Используется когда VAD определил конец речи, но Vosk ещё не вернул
        финальный результат. Вызывает FinalResult() и сбрасывает распознаватель.
        """
        if not self._is_streaming or not self._recognizer:
            return
        
        try:
            # Получаем финальный результат для накопленного аудио
            final_result_json = json.loads(self._recognizer.FinalResult())
            result = self._parse_result(final_result_json, is_final=True)
            
            if result.text and self._callback:
                logger.info(f"Распознано (VAD finalize): '{result.text}' | Слова: {result.words}")
                self._callback(result)
            
            # Создаём новый распознаватель для следующей фразы
            self._recognizer = vosk.KaldiRecognizer(self._model, self._sample_rate)
            self._recognizer.SetWords(True)
            if self._partial_words:
                self._recognizer.SetPartialWords(True)
            
            logger.debug("Utterance finalized, recognizer reset")
        except Exception as e:
            logger.error(f"Error finalizing utterance: {e}", exc_info=True)
    
    def _streaming_loop(self) -> None:
        """Основной цикл потокового распознавания."""
        while not self._stop_event.is_set():
            # Обрабатываем аудио из очереди
            audio_data = None
            with self._queue_lock:
                if self._audio_queue:
                    audio_data = self._audio_queue.pop(0)
            
            if audio_data is None:
                self._stop_event.wait(self._processing_delay)
                continue
            
            try:
                if not self._recognizer:
                    continue
                
                # Передаем аудио в распознаватель
                if self._recognizer.AcceptWaveform(audio_data):
                    # Финальный результат (завершенная фраза)
                    result_json = json.loads(self._recognizer.Result())
                    result = self._parse_result(result_json, is_final=True)
                    
                    if result.text and self._callback:
                        logger.info(f"Распознано (финально): '{result.text}' | Слова: {result.words}")
                        self._callback(result)
                else:
                    # Промежуточный результат (частичное распознавание)
                    result_json = json.loads(self._recognizer.PartialResult())
                    result = self._parse_result(result_json, is_final=False)
                    
                    if result.text and self._callback:
                        logger.debug(f"Распознано (частично): '{result.text}' | Слова: {result.words}")
                        self._callback(result)
            
            except Exception as e:
                # "Failed to process waveform" - известная проблема Vosk
                # при некорректных аудио-данных, пропускаем без критической ошибки
                if "Failed to process waveform" in str(e):
                    logger.debug(f"Vosk waveform processing skipped: {e}")
                else:
                    logger.error(f"Error in streaming loop: {e}", exc_info=True)
    
    def _parse_result(self, result_json: dict, is_final: bool = False) -> RecognitionResult:
        """Парсить результат распознавания из JSON.
        
        Args:
            result_json: JSON результат от Vosk.
            is_final: Является ли результат финальным.
        
        Returns:
            Результат распознавания.
        """
        text = result_json.get("text", "").strip()
        
        # Извлекаем список слов
        words: List[str] = []
        if "result" in result_json:
            words = [word_info.get("word", "") for word_info in result_json["result"]]
        
        # Вычисляем среднюю уверенность
        confidence = 0.0
        if "result" in result_json and result_json["result"]:
            confidences = [
                word_info.get("conf", 0.0) 
                for word_info in result_json["result"]
            ]
            confidence = sum(confidences) / len(confidences) if confidences else 0.0
        
        return RecognitionResult(
            text=text,
            confidence=confidence,
            timestamp=datetime.now(),
            words=words,
            is_final=is_final
        )
    
    def is_streaming(self) -> bool:
        """Проверить, активно ли потоковое распознавание.
        
        Returns:
            True если распознавание активно, False иначе.
        """
        return self._is_streaming
