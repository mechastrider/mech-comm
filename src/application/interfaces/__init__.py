"""Application interfaces (Protocols)."""
from src.application.interfaces.audio_capture import AudioCapture, AudioDevice
from src.application.interfaces.stt_engine import STTEngine
from src.application.interfaces.voice_activity_detector import (
    VoiceActivityDetector,
    VADResult,
    SpeechState
)
from src.application.interfaces.keyboard_simulator import KeyboardSimulator
