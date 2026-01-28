"""Small command popup overlay (topmost)."""

from __future__ import annotations

import logging
from dataclasses import dataclass
from typing import Optional

import customtkinter as ctk

logger = logging.getLogger(__name__)


@dataclass(frozen=True)
class CommandPopupConfig:
    """Configuration for command popup overlay."""

    enabled: bool = True
    display_ms: int = 2000
    fade_ms: int = 250
    alpha: float = 0.9
    offset_x: int = 20
    offset_y: int = 20


class CommandPopup(ctk.CTkToplevel):
    """A small, semi-transparent topmost popup showing last recognized command."""

    def __init__(self, parent: ctk.CTk, config: CommandPopupConfig):
        # Используем сам CTkToplevel как фон таблички
        super().__init__(parent, fg_color=("#111111", "#111111"))

        self._config = config
        self._hide_job: Optional[str] = None
        self._fade_job: Optional[str] = None
        self._fade_steps_total: int = 20
        self._fade_step: int = 0

        # Window setup (overlay)
        self.withdraw()
        self.overrideredirect(True)
        self.attributes("-topmost", True)
        self.attributes("-alpha", float(self._config.alpha))

        # Try to make it a toolwindow on Windows (no taskbar icon)
        try:
            self.attributes("-toolwindow", True)
        except Exception:
            pass

        # Один тонкий прямоугольник = само окно + лейбл
        self._label = ctk.CTkLabel(
            self,
            text="",
            font=ctk.CTkFont(size=14, weight="bold"),
            text_color=("#FFFFFF", "#FFFFFF"),
            padx=8,
            pady=2,
        )
        self._label.pack()

    def show_command(self, command_name: str) -> None:
        """Show popup with given command name, resetting timers if already visible."""
        if not self._config.enabled:
            return

        if not command_name:
            return

        self._cancel_jobs()
        self._fade_step = 0

        # Reset alpha and text
        try:
            self.attributes("-alpha", float(self._config.alpha))
        except Exception:
            pass

        self._label.configure(text=command_name)
        self.update_idletasks()

        self._position_top_right()
        self.deiconify()

        # Schedule fade after display_ms
        self._hide_job = self.after(int(self._config.display_ms), self._start_fade)

    def _position_top_right(self) -> None:
        self.update_idletasks()
        w = self.winfo_reqwidth()
        h = self.winfo_reqheight()
        screen_w = self.winfo_screenwidth()
        x = max(0, screen_w - w - int(self._config.offset_x))
        y = max(0, int(self._config.offset_y))
        self.geometry(f"{w}x{h}+{x}+{y}")

    def _start_fade(self) -> None:
        self._fade_step = 0
        self._fade_tick()

    def _fade_tick(self) -> None:
        # If fade_ms is disabled/zero, just hide immediately
        if int(self._config.fade_ms) <= 0:
            self.withdraw()
            return

        self._fade_step += 1
        t = self._fade_step / float(self._fade_steps_total)
        new_alpha = max(0.0, float(self._config.alpha) * (1.0 - t))

        try:
            self.attributes("-alpha", new_alpha)
        except Exception:
            # If alpha unsupported, just hide at end
            if self._fade_step >= self._fade_steps_total:
                self.withdraw()
            return

        if self._fade_step >= self._fade_steps_total:
            self.withdraw()
            return

        interval = max(10, int(self._config.fade_ms) // self._fade_steps_total)
        self._fade_job = self.after(interval, self._fade_tick)

    def _cancel_jobs(self) -> None:
        if self._hide_job is not None:
            try:
                self.after_cancel(self._hide_job)
            except Exception:
                pass
            self._hide_job = None

        if self._fade_job is not None:
            try:
                self.after_cancel(self._fade_job)
            except Exception:
                pass
            self._fade_job = None

