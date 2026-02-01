"""Execute command use case."""
import logging
from src.domain.entities.command import (
    RecognizedCommand,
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
    
    def execute(self, command: RecognizedCommand) -> None:
        """Выполнить распознанную команду.
        
        Извлекает действие из схемы команды и выполняет его через KeyboardSimulator.
        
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
