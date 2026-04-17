"""Recognition log component."""
from datetime import datetime
from typing import List, Union
import customtkinter as ctk
from src.domain.entities.recognition_result import RecognitionResult
from src.domain.entities.command import (
    RecognizedCommand,
    CompoundRecognizedCommand,
    SystemAction,
    get_command_display_info
)


class RecognitionLog(ctk.CTkScrollableFrame):
    """Журнал распознанных текстов."""
    
    # Цвет для отображения распознанных команд
    COMMAND_COLOR = "#00CC00"  # Зеленый
    COMMAND_DISABLED_COLOR = "#CCCC00"  # Желтый (голосовой ввод выключен)
    
    def __init__(self, parent, max_entries: int = 100, **kwargs):
        """Инициализация журнала.
        
        Args:
            parent: Родительский виджет.
            max_entries: Максимальное количество записей.
            **kwargs: Дополнительные параметры для CTkScrollableFrame.
        """
        super().__init__(parent, **kwargs)
        
        self._max_entries = max_entries
        self._entries: list[ctk.CTkLabel] = []
        
        # Заголовок
        header = ctk.CTkLabel(
            self,
            text="Журнал распознанных команд:",
            font=ctk.CTkFont(size=14, weight="bold")
        )
        header.pack(pady=(10, 5), padx=10, anchor="w")
    
    def add_entry(self, result: RecognitionResult) -> None:
        """Добавить запись в журнал.
        
        Args:
            result: Результат распознавания.
        """
        if not result.text.strip():
            return
        
        # Форматируем время
        time_str = result.timestamp.strftime("%H:%M:%S")
        
        # Форматируем текст записи
        entry_text = f"[{time_str}] {result.text}"
        if result.confidence > 0:
            entry_text += f" (уверенность: {result.confidence:.2f})"
        
        # Добавляем список слов, если они есть
        if result.words:
            words_str = ", ".join(result.words)
            entry_text += f"\n  Слова: [{words_str}]"
        
        # Создаем метку для записи
        entry_label = ctk.CTkLabel(
            self,
            text=entry_text,
            font=ctk.CTkFont(size=11),
            anchor="w",
            justify="left"
        )
        entry_label.pack(pady=2, padx=10, anchor="w", fill="x")
        
        self._entries.append(entry_label)
        
        # Ограничиваем количество записей
        if len(self._entries) > self._max_entries:
            old_entry = self._entries.pop(0)
            old_entry.destroy()
        
        # Прокручиваем к последней записи
        self.after(10, self._scroll_to_bottom)
    
    def _scroll_to_bottom(self) -> None:
        """Прокрутить журнал вниз."""
        self._parent_canvas.update_idletasks()
        self._parent_canvas.yview_moveto(1.0)
    
    def add_command_entry(
        self, command: Union[RecognizedCommand, CompoundRecognizedCommand], is_voice_active: bool = True
    ) -> None:
        """Добавить запись о распознанной команде (зеленый или желтый цвет).
        
        Зеленый: голосовой ввод включен ИЛИ системная команда (она всегда сработала).
        Желтый: обычная команда при выключенном голосовом вводе.
        
        Args:
            command: Распознанная команда (простая или составная).
            is_voice_active: Включен ли голосовой ввод (состояние после обработки команд).
        """
        time_str = datetime.now().strftime("%H:%M:%S")
        
        # Получаем информацию для отображения через helper функцию
        name, matched_words_list, confidence, is_system_action = get_command_display_info(command)
        
        # Формируем текст записи
        matched_words = ", ".join(matched_words_list)
        entry_text = (
            f"[{time_str}] [CMD] {name}\n"
            f"  Слова: [{matched_words}] "
            f"(уверенность: {confidence:.2f})"
        )
        
        # Системные команды всегда срабатывают — показываем зеленым
        is_effective = is_voice_active or is_system_action
        color = self.COMMAND_COLOR if is_effective else self.COMMAND_DISABLED_COLOR
        entry_label = ctk.CTkLabel(
            self,
            text=entry_text,
            font=ctk.CTkFont(size=11, weight="bold"),
            text_color=color,
            anchor="w",
            justify="left"
        )
        entry_label.pack(pady=2, padx=10, anchor="w", fill="x")
        
        self._entries.append(entry_label)
        
        # Ограничиваем количество записей
        if len(self._entries) > self._max_entries:
            old_entry = self._entries.pop(0)
            old_entry.destroy()
        
        # Прокручиваем к последней записи
        self.after(10, self._scroll_to_bottom)
    
    def add_commands(
        self, commands: List[Union[RecognizedCommand, CompoundRecognizedCommand]], is_voice_active: bool = True
    ) -> None:
        """Добавить несколько распознанных команд.
        
        Args:
            commands: Список распознанных команд (простых или составных).
            is_voice_active: True — зеленый цвет, False — желтый.
        """
        for command in commands:
            self.add_command_entry(command, is_voice_active=is_voice_active)
    
    def clear(self) -> None:
        """Очистить журнал."""
        for entry in self._entries:
            entry.destroy()
        self._entries.clear()
    
