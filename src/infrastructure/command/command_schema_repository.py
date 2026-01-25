"""Command schema repository for loading commands from JSON."""
import json
import logging
from pathlib import Path
from typing import List, Dict, Any, Optional

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
    CommandAction
)

logger = logging.getLogger(__name__)


class CommandSchemaValidationError(Exception):
    """Исключение при ошибке валидации схемы команд."""
    pass


class CommandSchemaRepository:
    """Репозиторий для загрузки и управления схемами команд.
    
    Загружает команды из JSON-файла и преобразует их в доменные сущности.
    """
    
    def __init__(self, config_path: str = "config/commands.json"):
        """Инициализация репозитория.
        
        Args:
            config_path: Путь к JSON-файлу с командами.
        """
        self._config_path = Path(config_path)
        self._schemas: Optional[List[CommandSchema]] = None
        
        logger.info(f"CommandSchemaRepository initialized with config: {config_path}")
    
    def get_schemas(self) -> List[CommandSchema]:
        """Получить список схем команд.
        
        При первом вызове загружает схемы из файла.
        
        Returns:
            Список схем команд.
        
        Raises:
            FileNotFoundError: Если файл конфигурации не найден.
            CommandSchemaValidationError: Если структура файла некорректна.
        """
        if self._schemas is None:
            self._schemas = self._load_schemas()
        return self._schemas
    
    def reload(self) -> List[CommandSchema]:
        """Перезагрузить схемы из файла.
        
        Returns:
            Список схем команд.
        """
        self._schemas = None
        return self.get_schemas()
    
    def _load_schemas(self) -> List[CommandSchema]:
        """Загрузить схемы из JSON-файла.
        
        Returns:
            Список схем команд.
        """
        if not self._config_path.exists():
            logger.error(f"Commands config file not found: {self._config_path}")
            raise FileNotFoundError(f"Commands config file not found: {self._config_path}")
        
        try:
            with open(self._config_path, 'r', encoding='utf-8') as f:
                data = json.load(f)
        except json.JSONDecodeError as e:
            logger.error(f"Invalid JSON in commands config: {e}")
            raise CommandSchemaValidationError(f"Invalid JSON: {e}") from e
        
        return self._parse_schemas(data)
    
    def _parse_schemas(self, data: Dict[str, Any]) -> List[CommandSchema]:
        """Парсить данные JSON в список схем.
        
        Args:
            data: Данные из JSON-файла.
        
        Returns:
            Список схем команд.
        
        Raises:
            CommandSchemaValidationError: При ошибке валидации.
        """
        if "commands" not in data:
            raise CommandSchemaValidationError("Missing 'commands' key in config")
        
        commands_data = data["commands"]
        if not isinstance(commands_data, list):
            raise CommandSchemaValidationError("'commands' must be a list")
        
        schemas: List[CommandSchema] = []
        
        for idx, cmd_data in enumerate(commands_data):
            try:
                schema = self._parse_command(cmd_data)
                schemas.append(schema)
                logger.debug(f"Loaded command schema: {schema.name}")
            except (KeyError, ValueError, TypeError) as e:
                raise CommandSchemaValidationError(
                    f"Error parsing command at index {idx}: {e}"
                ) from e
        
        logger.info(f"Loaded {len(schemas)} command schemas from {self._config_path}")
        return schemas
    
    def _parse_command(self, data: Dict[str, Any]) -> CommandSchema:
        """Парсить одну команду из данных.
        
        Args:
            data: Данные команды.
        
        Returns:
            Схема команды.
        
        Raises:
            KeyError: При отсутствии обязательного поля.
            ValueError: При некорректном значении.
        """
        name = data["name"]
        if not name or not isinstance(name, str):
            raise ValueError("Command name must be a non-empty string")
        
        keyword_variations = data["keyword_variations"]
        if not isinstance(keyword_variations, list) or not keyword_variations:
            raise ValueError("keyword_variations must be a non-empty list")
        
        # Валидация вариаций
        validated_variations: List[List[str]] = []
        for variation in keyword_variations:
            if not isinstance(variation, list) or not variation:
                raise ValueError("Each keyword variation must be a non-empty list")
            validated_variations.append([str(w).lower() for w in variation])
        
        action = self._parse_action(data["action"])
        
        return CommandSchema(
            name=name,
            keyword_variations=validated_variations,
            action=action
        )
    
    def _parse_action(self, data: Dict[str, Any]) -> CommandAction:
        """Парсить действие команды.
        
        Args:
            data: Данные действия.
        
        Returns:
            Объект действия.
        
        Raises:
            ValueError: При некорректном типе действия.
        """
        action_type = data.get("type")
        key = data.get("key")
        
        if not key or not isinstance(key, str):
            raise ValueError("Action key must be a non-empty string")
        
        if action_type == "key_press":
            return KeyPressAction(key=key)
        elif action_type == "key_hold":
            duration_ms = data.get("duration_ms")
            if not isinstance(duration_ms, int) or duration_ms <= 0:
                raise ValueError("key_hold action requires positive duration_ms")
            return KeyHoldAction(key=key, duration_ms=duration_ms)
        else:
            raise ValueError(f"Unknown action type: {action_type}")
    
    def get_all_keywords(self) -> List[str]:
        """Получить все уникальные ключевые слова из всех команд.
        
        Полезно для предварительного вычисления эмбеддингов.
        
        Returns:
            Список уникальных ключевых слов.
        """
        schemas = self.get_schemas()
        keywords: set = set()
        
        for schema in schemas:
            for variation in schema.keyword_variations:
                keywords.update(variation)
        
        return list(keywords)
