"""Execute command use case."""
import logging
import time
from typing import Union
from src.domain.entities.command import (
    RecognizedCommand,
    CompoundRecognizedCommand,
    KeyPressAction,
    KeyHoldAction,
    SystemAction,
)
from src.application.interfaces.keyboard_simulator import KeyboardSimulator

logger = logging.getLogger(__name__)


class ExecuteCommandUseCase:
    """Use case для выполнения распознанных команд через KeyboardSimulator."""
    
    def __init__(self, keyboard_simulator: KeyboardSimulator):
        """Инициализация use case.
        
        Args:
            keyboard_simulator: Симулятор клавиатуры для выполнения действий.
        """
        self._keyboard_simulator = keyboard_simulator
        logger.debug("ExecuteCommandUseCase initialized")
    
    def execute(self, command: Union[RecognizedCommand, CompoundRecognizedCommand]) -> None:
        """Выполнить распознанную команду (простую или составную).
        
        Для CompoundRecognizedCommand выполняет все листовые команды в порядке.
        Для RecognizedCommand выполняет одно действие.
        
        Args:
            command: Распознанная команда для выполнения.
        
        Raises:
            ValueError: Если тип действия неизвестен или некорректен.
        """
        if isinstance(command, CompoundRecognizedCommand):
            self.execute_compound(command)
        else:
            self._execute_single(command)
    
    def _execute_single(self, command: RecognizedCommand) -> None:
        """Выполнить одну распознанную команду.
        
        Args:
            command: Распознанная команда для выполнения.
        
        Raises:
            ValueError: Если тип действия неизвестен или некорректен.
        """
        action = command.schema.action
        command_name = command.schema.name

        if isinstance(action, SystemAction):
            return

        try:
            if isinstance(action, KeyPressAction):
                logger.info(
                    f"Executing command '{command_name}': pressing key '{action.key}' "
                    f"(confidence: {command.confidence:.3f})"
                )
                self._keyboard_simulator.press_key(action.key)
                
            elif isinstance(action, KeyHoldAction):
                logger.info(
                    f"Executing command '{command_name}': holding key '{action.key}' "
                    f"for {action.duration_ms}ms (confidence: {command.confidence:.3f})"
                )
                self._keyboard_simulator.hold_key(action.key, action.duration_ms)
                
            else:
                raise ValueError(f"Unknown action type: {type(action)}")
                
        except Exception as e:
            logger.error(
                f"Error executing command '{command_name}': {e}",
                exc_info=True
            )
            # Не пробрасываем исключение дальше, чтобы не прерывать выполнение других команд
            raise
    
    def execute_compound(self, command: CompoundRecognizedCommand) -> None:
        """Выполнить составную команду со всеми действиями из листовых команд в порядке.
        
        Args:
            command: Составная распознанная команда для выполнения.
        """
        logger.info(
            f"Executing compound command '{command.root.name}' with {len(command.matched_leaves)} actions "
            f"(confidence: {command.total_confidence:.3f})"
        )
        
        for idx, leaf_cmd in enumerate(command.matched_leaves):
            try:
                self._execute_single(leaf_cmd)
                
                # Небольшая задержка между действиями для надежности игрового ввода
                # (особенно важно для быстрых последовательностей клавиш)
                if idx < len(command.matched_leaves) - 1:
                    time.sleep(0.05)  # 50ms задержка между действиями
                    
            except Exception as e:
                logger.error(
                    f"Error executing leaf command {idx + 1}/{len(command.matched_leaves)} "
                    f"in compound command '{command.root.name}': {e}",
                    exc_info=True
                )
                # Продолжаем выполнение остальных команд даже если одна упала
