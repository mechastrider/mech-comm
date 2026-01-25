"""VAD (Voice Activity Detection) indicator component."""
import customtkinter as ctk
from typing import Optional
from src.application.interfaces.voice_activity_detector import SpeechState


class VADIndicator(ctk.CTkFrame):
    """Индикатор состояния детектора голосовой активности (VAD)."""
    
    def __init__(self, parent, **kwargs):
        """Инициализация индикатора VAD.
        
        Args:
            parent: Родительский виджет.
            **kwargs: Дополнительные параметры для CTkFrame.
        """
        super().__init__(parent, **kwargs)
        
        # Метка VAD
        self._vad_label = ctk.CTkLabel(
            self,
            text="Речь:",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        self._vad_label.pack(side=ctk.LEFT, padx=10, pady=10)
        
        # Индикатор (круг)
        self._indicator = ctk.CTkLabel(
            self,
            text="●",
            font=ctk.CTkFont(size=24),
            text_color="gray"
        )
        self._indicator.pack(side=ctk.LEFT, padx=5)
        
        # Текст статуса
        self._status_text = ctk.CTkLabel(
            self,
            text="Тишина",
            font=ctk.CTkFont(size=12)
        )
        self._status_text.pack(side=ctk.LEFT, padx=10)
        
        # Текущее состояние
        self._current_state = SpeechState.SILENCE
        
        self.set_state(SpeechState.SILENCE)
    
    def set_state(self, state: SpeechState) -> None:
        """Установить состояние индикатора.
        
        Args:
            state: Состояние голосовой активности.
        """
        self._current_state = state
        
        if state == SpeechState.SILENCE:
            self._set_silence()
        elif state == SpeechState.SPEECH_START:
            self._set_speech_start()
        elif state == SpeechState.SPEECH:
            self._set_speech()
        elif state == SpeechState.SPEECH_END:
            self._set_speech_end()
    
    def _set_silence(self) -> None:
        """Установить состояние "Тишина"."""
        self._indicator.configure(text_color="gray")
        self._status_text.configure(text="Тишина")
    
    def _set_speech_start(self) -> None:
        """Установить состояние "Начало речи"."""
        self._indicator.configure(text_color="#00ff00")  # Ярко-зелёный
        self._status_text.configure(text="Говорите...")
    
    def _set_speech(self) -> None:
        """Установить состояние "Речь"."""
        self._indicator.configure(text_color="green")
        self._status_text.configure(text="Говорите...")
    
    def _set_speech_end(self) -> None:
        """Установить состояние "Конец речи"."""
        self._indicator.configure(text_color="#90EE90")  # Светло-зелёный
        self._status_text.configure(text="Обработка...")
    
    def set_disabled(self) -> None:
        """Установить состояние "Отключено" (когда не слушает)."""
        self._indicator.configure(text_color="gray")
        self._status_text.configure(text="--")
    
    def get_state(self) -> SpeechState:
        """Получить текущее состояние.
        
        Returns:
            Текущее состояние голосовой активности.
        """
        return self._current_state
