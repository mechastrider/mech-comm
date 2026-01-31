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

# Словарь грамматики для Vosk: фразы из пресета MW5 Mercs + синонимы.
# Ограничивает распознавание заданным набором фраз, снижая ложные срабатывания
# (например, "а такую" вместо "атакую"). Синонимы добавлены для типичных
# произношений и типичных ошибок Vosk.
VOSK_GRAMMAR_PHRASES: List[str] = [
    # overheat, night_vision, thermovision, light
    "переключить тепловую перегрузку",
    "переключить ночное видение",
    "переключить тепловизор",
    "переключить фонари",
    # to_all_lance
    "команда всему копью",
    "приказ копью",
    "приказ отряду",
    "всем бойцам",
    "весь отряд",
    "весь ленс",
    "весь ланс",  # синоним написания
    # to_first_lancemate, to_second_lancemate, to_third_lancemate
    "команда бойцу один",
    "первый",
    "первая",  # синоним
    "команда бойцу два",
    "второй",
    "вторая",  # синоним
    "команда бойцу три",
    "третий",
    "третья",  # синоним
    # attack
    "атакуй",
    "атакую",  # синоним (часто распознаётся как "а такую")
    "атаковать",  # инфинитив
    "атакуй мою цель",
    "приказ атаковать",
    "открыть огонь",
    "займитесь противником",
    # follow_me
    "следуй за мной",
    "ко мне",
    # go_there
    "пойти в указанную точку",
    "занять позицию",
    # cease_fire
    "прекратить огонь",
    "переключить режим огня",
    # cancel_order
    "отмена приказа",
]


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
        self._recognizer_lock = threading.Lock()
        
        self._grammar_json = self._build_grammar_json()
        logger.info(
            f"Vosk STT engine initialized successfully (processing_delay={processing_delay}, "
            f"partial_words={partial_words}, max_queue_size={max_queue_size}, "
            f"grammar_phrases={len(VOSK_GRAMMAR_PHRASES)})"
        )
    
    def _build_grammar_json(self) -> str:
        """Собрать JSON-строку грамматики для KaldiRecognizer."""
        return json.dumps(VOSK_GRAMMAR_PHRASES, ensure_ascii=False)
    
    def _create_recognizer(self) -> "vosk.KaldiRecognizer":
        """Создать распознаватель с грамматикой словаря команд."""
        rec = vosk.KaldiRecognizer(
            self._model,
            self._sample_rate,
            self._grammar_json,
        )
        rec.SetWords(True)
        if self._partial_words:
            rec.SetPartialWords(True)
        return rec
    
    def recognize(self, audio_data: bytes) -> RecognitionResult:
        """Распознать речь из аудио данных.
        
        Args:
            audio_data: Аудио данные в формате bytes (16-bit PCM).
        
        Returns:
            Результат распознавания.
        """
        with self._recognizer_lock:
            if not self._recognizer:
                self._recognizer = self._create_recognizer()
            
            if self._recognizer.AcceptWaveform(audio_data):
                result_json = json.loads(self._recognizer.Result())
                return self._parse_result(result_json, is_final=True)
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
        
        with self._recognizer_lock:
            self._recognizer = self._create_recognizer()
        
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
        
        with self._recognizer_lock:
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
        Потокобезопасно: доступ к _recognizer под _recognizer_lock.
        """
        if not self._is_streaming:
            return
        
        with self._recognizer_lock:
            if not self._recognizer:
                return
            try:
                final_result_json = json.loads(self._recognizer.FinalResult())
                result = self._parse_result(final_result_json, is_final=True)
                if result.text and self._callback:
                    logger.info(f"Распознано (VAD finalize): '{result.text}' | Слова: {result.words}")
                    self._callback(result)
                self._recognizer = self._create_recognizer()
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
                with self._recognizer_lock:
                    if not self._recognizer:
                        continue
                    if self._recognizer.AcceptWaveform(audio_data):
                        result_json = json.loads(self._recognizer.Result())
                        result = self._parse_result(result_json, is_final=True)
                        if result.text and self._callback:
                            logger.info(f"Распознано (финально): '{result.text}' | Слова: {result.words}")
                            self._callback(result)
                    else:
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
