"""Command schema repository for loading commands from JSON."""
import json
import logging
from pathlib import Path
from typing import List, Dict, Any, Optional, Tuple

from src.domain.entities.command import (
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
    CommandAction,
    CommandNode,
    LeafCommand,
    SequenceCommand,
    OneOfCommand
)

logger = logging.getLogger(__name__)


class CommandSchemaValidationError(Exception):
    """Исключение при ошибке валидации схемы команд."""
    pass


def load_preset_metadata(preset_path: str) -> Tuple[str, str]:
    """Загрузить метаданные пресета (путь и заголовок).
    
    Args:
        preset_path: Относительный путь к файлу пресета (например, "presets/mw5mercs.default.json").
    
    Returns:
        Кортеж (preset_path, preset_title), где preset_title извлекается из поля "title" JSON,
        или имя файла без расширения как fallback.
    
    Raises:
        FileNotFoundError: Если файл пресета не найден.
        json.JSONDecodeError: Если файл содержит некорректный JSON.
    """
    preset_file = Path(preset_path)
    
    if not preset_file.exists():
        logger.error(f"Preset file not found: {preset_path}")
        raise FileNotFoundError(f"Preset file not found: {preset_path}")
    
    try:
        with open(preset_file, 'r', encoding='utf-8') as f:
            data = json.load(f)
        
        # Извлекаем title, если есть, иначе используем имя файла без расширения
        preset_title = data.get('title')
        if not preset_title or not isinstance(preset_title, str):
            # Fallback: имя файла без расширения
            preset_title = preset_file.stem
        
        # Возвращаем путь как есть (может быть абсолютным или относительным)
        # Нормализация пути будет выполнена в месте использования
        return (str(preset_file), preset_title)
    
    except json.JSONDecodeError as e:
        logger.error(f"Invalid JSON in preset file {preset_path}: {e}")
        raise


class CommandSchemaRepository:
    """Репозиторий для загрузки и управления схемами команд.
    
    Загружает команды из JSON-файла и преобразует их в доменные сущности.
    """
    
    def __init__(self, config_path: str = "presets/mw5mercs.default.json"):
        """Инициализация репозитория.
        
        Args:
            config_path: Путь к JSON-файлу пресета с командами.
        """
        self._config_path = Path(config_path)
        self._schemas: Optional[List[CommandSchema]] = None
        self._command_nodes: Optional[List[CommandNode]] = None
        
        logger.info(f"CommandSchemaRepository initialized with preset: {config_path}")
    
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
        self._command_nodes = None
        return self.get_schemas()
    
    def get_command_nodes(self) -> List[CommandNode]:
        """Получить список узлов команд (поддерживает compound commands).
        
        При первом вызове загружает узлы из файла.
        
        Returns:
            Список узлов команд (может включать LeafCommand, SequenceCommand, OneOfCommand).
        
        Raises:
            FileNotFoundError: Если файл конфигурации не найден.
            CommandSchemaValidationError: Если структура файла некорректна.
        """
        if self._command_nodes is None:
            self._command_nodes = self._load_command_nodes()
        return self._command_nodes
    
    def _load_command_nodes(self) -> List[CommandNode]:
        """Загрузить узлы команд из JSON-файла.
        
        Returns:
            Список узлов команд.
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
        
        return self._parse_command_nodes(data)
    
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
        
        Поддерживает формат пресета с полем "title" на верхнем уровне.
        Поле "title" игнорируется при парсинге (используется только для UI).
        
        Args:
            data: Данные из JSON-файла пресета.
        
        Returns:
            Список схем команд.
        
        Raises:
            CommandSchemaValidationError: При ошибке валидации.
        """
        # Игнорируем поле "title" если оно есть (используется только для метаданных)
        if "commands" not in data:
            raise CommandSchemaValidationError("Missing 'commands' key in preset")
        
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
        
        Ожидает формат с phrase_variations.
        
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
        
        raw_phrases = data["phrase_variations"]
        if not isinstance(raw_phrases, list) or not raw_phrases:
            raise ValueError("phrase_variations must be a non-empty list")
        
        phrase_variations: List[str] = []
        for phrase in raw_phrases:
            if not isinstance(phrase, str) or not phrase.strip():
                raise ValueError("Each phrase variation must be a non-empty string")
            phrase_variations.append(phrase.lower().strip())
        
        priority = data.get("priority", 0)
        if not isinstance(priority, int) or priority < 0:
            raise ValueError("Priority must be a non-negative integer")
        
        action = self._parse_action(data["action"])
        
        return CommandSchema(
            name=name,
            phrase_variations=phrase_variations,
            action=action,
            priority=priority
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
    
    def get_all_phrases(self) -> List[str]:
        """Получить все уникальные фразовые вариации из всех команд.
        
        Полезно для предварительного вычисления эмбеддингов.
        
        Returns:
            Список уникальных фраз.
        """
        schemas = self.get_schemas()
        phrases: set = set()
        
        for schema in schemas:
            phrases.update(schema.phrase_variations)
        
        return list(phrases)
    
    def _parse_command_nodes(self, data: Dict[str, Any]) -> List[CommandNode]:
        """Парсить данные JSON в список узлов команд (поддерживает compound commands).
        
        Args:
            data: Данные из JSON-файла пресета.
        
        Returns:
            Список узлов команд.
        
        Raises:
            CommandSchemaValidationError: При ошибке валидации.
        """
        if "commands" not in data:
            raise CommandSchemaValidationError("Missing 'commands' key in preset")
        
        commands_data = data["commands"]
        if not isinstance(commands_data, list):
            raise CommandSchemaValidationError("'commands' must be a list")
        
        nodes: List[CommandNode] = []
        
        for idx, cmd_data in enumerate(commands_data):
            try:
                node = self._parse_command_node(cmd_data)
                nodes.append(node)
                logger.debug(f"Loaded command node: {node.name} (type: {node.type})")
            except (KeyError, ValueError, TypeError) as e:
                raise CommandSchemaValidationError(
                    f"Error parsing command at index {idx}: {e}"
                ) from e
        
        logger.info(f"Loaded {len(nodes)} command nodes from {self._config_path}")
        return nodes
    
    def _parse_command_node(self, data: Dict[str, Any]) -> CommandNode:
        """Парсить один узел команды (рекурсивно для compound commands).
        
        Args:
            data: Данные узла команды.
        
        Returns:
            Узел команды (LeafCommand, SequenceCommand или OneOfCommand).
        
        Raises:
            KeyError: При отсутствии обязательного поля.
            ValueError: При некорректном значении.
        """
        name = data.get("name")
        if not name or not isinstance(name, str):
            raise ValueError("Command name must be a non-empty string")
        
        # Определяем тип команды (по умолчанию "command" для обратной совместимости)
        cmd_type = data.get("type", "command")
        
        if cmd_type == "command":
            # Листовая команда с phrase_variations и action
            return self._parse_leaf_command(data)
        elif cmd_type == "sequence":
            # Последовательность команд
            return self._parse_sequence_command(data)
        elif cmd_type == "oneOf":
            # Альтернативные команды
            return self._parse_oneof_command(data)
        else:
            raise ValueError(f"Unknown command type: {cmd_type}")
    
    def _parse_leaf_command(self, data: Dict[str, Any]) -> LeafCommand:
        """Парсить листовую команду.
        
        Args:
            data: Данные команды.
        
        Returns:
            LeafCommand.
        """
        name = data["name"]
        
        raw_phrases = data.get("phrase_variations")
        if not isinstance(raw_phrases, list) or not raw_phrases:
            raise ValueError("phrase_variations must be a non-empty list for leaf commands")
        
        phrase_variations: List[str] = []
        for phrase in raw_phrases:
            if not isinstance(phrase, str) or not phrase.strip():
                raise ValueError("Each phrase variation must be a non-empty string")
            phrase_variations.append(phrase.lower().strip())
        
        priority = data.get("priority", 0)
        if not isinstance(priority, int) or priority < 0:
            raise ValueError("Priority must be a non-negative integer")
        
        action = self._parse_action(data["action"])
        
        return LeafCommand(
            name=name,
            type="command",
            phrase_variations=phrase_variations,
            action=action,
            priority=priority
        )
    
    def _parse_sequence_command(self, data: Dict[str, Any]) -> SequenceCommand:
        """Парсить последовательную команду.
        
        Args:
            data: Данные команды.
        
        Returns:
            SequenceCommand.
        """
        name = data["name"]
        
        commands_data = data.get("commands")
        if not isinstance(commands_data, list) or not commands_data:
            raise ValueError("commands must be a non-empty list for sequence commands")
        
        children: List[CommandNode] = []
        for idx, child_data in enumerate(commands_data):
            try:
                child_node = self._parse_command_node(child_data)
                children.append(child_node)
            except (KeyError, ValueError, TypeError) as e:
                raise ValueError(
                    f"Error parsing child command at index {idx} in sequence '{name}': {e}"
                ) from e
        
        return SequenceCommand(
            name=name,
            type="sequence",
            children=children
        )
    
    def _parse_oneof_command(self, data: Dict[str, Any]) -> OneOfCommand:
        """Парсить команду с альтернативами.
        
        Args:
            data: Данные команды.
        
        Returns:
            OneOfCommand.
        """
        name = data["name"]
        
        commands_data = data.get("commands")
        if not isinstance(commands_data, list) or not commands_data:
            raise ValueError("commands must be a non-empty list for oneOf commands")
        
        children: List[CommandNode] = []
        for idx, child_data in enumerate(commands_data):
            try:
                child_node = self._parse_command_node(child_data)
                children.append(child_node)
            except (KeyError, ValueError, TypeError) as e:
                raise ValueError(
                    f"Error parsing child command at index {idx} in oneOf '{name}': {e}"
                ) from e
        
        return OneOfCommand(
            name=name,
            type="oneOf",
            children=children
        )
