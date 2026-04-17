"""faster-whisper STT: буферизация PCM по сегментам VAD, транскрипция в фоновом потоке."""
from __future__ import annotations

import logging
import queue
import threading
from datetime import datetime
from typing import Callable, List, Optional

import numpy as np

try:
    import faster_whisper
except ImportError:
    faster_whisper = None

from src.domain.entities.recognition_result import RecognitionResult

logger = logging.getLogger(__name__)

# Минимум ~0.1 c при 16 kHz int16 mono
_MIN_PCM_BYTES = 3200


class FasterWhisperSTTEngine:
    """STT на faster-whisper: накопление аудио между SPEECH_START и SPEECH_END, затем transcribe."""

    def __init__(
        self,
        model: str,
        sample_rate: int = 16000,
        device: str = "cpu",
        compute_type: str = "int8",
        language: Optional[str] = "ru",
        beam_size: int = 5,
        initial_prompt: Optional[str] = None,
        vad_filter: bool = False,
        word_timestamps: bool = False,
        max_pending_segments: int = 2,
    ) -> None:
        if faster_whisper is None:
            raise ImportError(
                "faster-whisper is not installed. Install with: pip install faster-whisper"
            )

        resolved_device = self._resolve_device(device)
        logger.info(
            "Loading faster-whisper model=%s device=%s compute_type=%s",
            model,
            resolved_device,
            compute_type,
        )
        self._model = faster_whisper.WhisperModel(
            model,
            device=resolved_device,
            compute_type=compute_type,
        )
        self._sample_rate = sample_rate
        self._language = language
        self._beam_size = beam_size
        self._initial_prompt = initial_prompt
        self._vad_filter = vad_filter
        self._word_timestamps = word_timestamps
        self._max_pending_segments = max(1, int(max_pending_segments))

        self._buffer = bytearray()
        self._buffer_lock = threading.Lock()
        self._callback: Optional[Callable[[RecognitionResult], None]] = None
        self._is_streaming = False
        self._stop_event = threading.Event()
        self._job_queue = queue.Queue()  # Optional[bytes]; None = stop worker
        self._worker_thread: Optional[threading.Thread] = None

    @staticmethod
    def _resolve_device(device: str) -> str:
        if device != "auto":
            return device
        try:
            import ctranslate2

            if ctranslate2.get_cuda_device_count() > 0:
                return "cuda"
        except Exception as e:
            logger.debug("Could not probe CUDA for faster-whisper: %s", e)
        return "cpu"

    def recognize(self, audio_data: bytes) -> RecognitionResult:
        """Одноразовая транскрипция чанка (без буфера). Для команд предпочтителен streaming + finalize."""
        if not audio_data:
            return RecognitionResult(
                text="",
                confidence=0.0,
                timestamp=datetime.now(),
                words=[],
                is_final=True,
            )
        logger.debug("FasterWhisperSTTEngine.recognize: one-shot chunk (%d bytes)", len(audio_data))
        return self._transcribe_pcm_to_result(audio_data)

    def start_streaming(self, callback: Callable[[RecognitionResult], None]) -> None:
        if self._is_streaming:
            logger.warning("Faster-whisper STT is already streaming")
            return
        self._callback = callback
        self._stop_event.clear()
        self._is_streaming = True
        with self._buffer_lock:
            self._buffer.clear()
        self._worker_thread = threading.Thread(target=self._worker_loop, daemon=True)
        self._worker_thread.start()
        logger.info(
            "Started faster-whisper STT streaming (max_pending_segments=%d)",
            self._max_pending_segments,
        )

    def stop_streaming(self) -> None:
        if not self._is_streaming:
            return
        self._is_streaming = False
        self._stop_event.set()
        self._job_queue.put(None)
        if self._worker_thread is not None:
            self._worker_thread.join(timeout=3.0)
            if self._worker_thread.is_alive():
                logger.warning("Faster-whisper worker thread did not stop within timeout")
            self._worker_thread = None
        while True:
            try:
                self._job_queue.get_nowait()
            except queue.Empty:
                break
        with self._buffer_lock:
            self._buffer.clear()
        self._callback = None
        logger.info("Stopped faster-whisper STT streaming")

    def process_audio_chunk(self, audio_data: bytes) -> None:
        if not self._is_streaming or not audio_data:
            return
        with self._buffer_lock:
            self._buffer.extend(audio_data)

    def finalize_utterance(self) -> None:
        if not self._is_streaming:
            return
        pcm_copy: Optional[bytes] = None
        with self._buffer_lock:
            if self._buffer:
                pcm_copy = bytes(self._buffer)
            self._buffer.clear()
        if not pcm_copy:
            return
        if len(pcm_copy) < _MIN_PCM_BYTES:
            logger.debug(
                "Skipping transcribe: utterance too short (%d bytes < %d)",
                len(pcm_copy),
                _MIN_PCM_BYTES,
            )
            return
        dropped = 0
        while self._job_queue.qsize() >= self._max_pending_segments:
            try:
                old_item = self._job_queue.get_nowait()
                if old_item is not None:
                    dropped += 1
            except queue.Empty:
                break
        if dropped:
            logger.warning(
                "Dropped %d pending faster-whisper segment(s) to limit latency",
                dropped,
            )
        self._job_queue.put(pcm_copy)

    def is_streaming(self) -> bool:
        return self._is_streaming

    def _worker_loop(self) -> None:
        while not self._stop_event.is_set():
            try:
                item = self._job_queue.get(timeout=0.25)
            except queue.Empty:
                continue
            if item is None:
                break
            try:
                result = self._transcribe_pcm_to_result(item)
                cb = self._callback
                if result.text.strip() and cb:
                    logger.info(
                        "Faster-whisper (final): '%s' | confidence=%.3f",
                        result.text,
                        result.confidence,
                    )
                    cb(result)
            except Exception as e:
                logger.error("Faster-whisper transcribe error: %s", e, exc_info=True)

    def _transcribe_pcm_to_result(self, pcm_bytes: bytes) -> RecognitionResult:
        samples = np.frombuffer(pcm_bytes, dtype=np.int16)
        if samples.size == 0:
            return RecognitionResult(
                text="",
                confidence=0.0,
                timestamp=datetime.now(),
                words=[],
                is_final=True,
            )
        audio = samples.astype(np.float32) / 32768.0

        segments, _info = self._model.transcribe(
            audio,
            beam_size=self._beam_size,
            language=self._language,
            vad_filter=self._vad_filter,
            initial_prompt=self._initial_prompt or None,
            word_timestamps=self._word_timestamps,
        )

        text_parts: List[str] = []
        logprobs: List[float] = []
        words: List[str] = []

        for seg in segments:
            t = seg.text.strip()
            if t:
                text_parts.append(t)
            if seg.avg_logprob is not None:
                logprobs.append(seg.avg_logprob)
            if self._word_timestamps and seg.words:
                for w in seg.words:
                    if w.word:
                        words.append(w.word.strip())

        text = " ".join(text_parts).strip()
        confidence = 0.0
        if logprobs:
            avg_lp = sum(logprobs) / len(logprobs)
            confidence = max(0.0, min(1.0, 1.0 + avg_lp))

        return RecognitionResult(
            text=text,
            confidence=confidence,
            timestamp=datetime.now(),
            words=words,
            is_final=True,
        )
