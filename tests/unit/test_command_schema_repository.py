"""Unit tests for CommandSchemaRepository."""
import pytest

from src.domain.entities.command import (
    KeyPressAction,
    KeyHoldAction,
    LeafCommand,
    SequenceCommand,
    OneOfCommand
)


class TestCommandSchemaRepository:
    """Тесты для CommandSchemaRepository."""

    def test_load_from_json(self, tmp_path):
        """Тест загрузки схем из JSON-файла."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "test_fire",
                    "phrase_variations": ["огонь", "атака"],
                    "action": {"type": "key_press", "key": "space"}
                }
            ]
        }
        '''

        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        schemas = repository.get_schemas()

        assert len(schemas) == 1
        assert schemas[0].name == "test_fire"
        assert schemas[0].phrase_variations == ["огонь", "атака"]
        assert isinstance(schemas[0].action, KeyPressAction)
        assert schemas[0].action.key == "space"

    def test_load_key_hold_action(self, tmp_path):
        """Тест загрузки действия key_hold."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "test_boost",
                    "phrase_variations": ["ускорение"],
                    "action": {"type": "key_hold", "key": "shift", "duration_ms": 3000}
                }
            ]
        }
        '''

        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        schemas = repository.get_schemas()

        assert len(schemas) == 1
        assert isinstance(schemas[0].action, KeyHoldAction)
        assert schemas[0].action.key == "shift"
        assert schemas[0].action.duration_ms == 3000

    def test_file_not_found(self, tmp_path):
        """Тест ошибки при отсутствии файла."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        repository = CommandSchemaRepository(config_path=str(tmp_path / "nonexistent.json"))

        with pytest.raises(FileNotFoundError):
            repository.get_schemas()

    def test_invalid_json(self, tmp_path):
        """Тест ошибки при некорректном JSON."""
        from src.infrastructure.command.command_schema_repository import (
            CommandSchemaRepository,
            CommandSchemaValidationError
        )

        config_file = tmp_path / "invalid.json"
        config_file.write_text("not valid json {", encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))

        with pytest.raises(CommandSchemaValidationError):
            repository.get_schemas()

    def test_get_all_phrases(self, tmp_path):
        """Тест получения всех фразовых вариаций."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "cmd1",
                    "phrase_variations": ["слово1 слово2", "слово3"],
                    "action": {"type": "key_press", "key": "a"}
                },
                {
                    "name": "cmd2",
                    "phrase_variations": ["слово4"],
                    "action": {"type": "key_press", "key": "b"}
                }
            ]
        }
        '''

        config_file = tmp_path / "test_commands.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        phrases = repository.get_all_phrases()

        assert set(phrases) == {"слово1 слово2", "слово3", "слово4"}

    def test_load_preset_with_title(self, tmp_path):
        """Тест загрузки пресета с полем title."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "title": "Test Preset",
            "commands": [
                {
                    "name": "test_cmd",
                    "phrase_variations": ["тест"],
                    "action": {"type": "key_press", "key": "t"}
                }
            ]
        }
        '''

        preset_file = tmp_path / "test_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(preset_file))
        schemas = repository.get_schemas()

        assert len(schemas) == 1
        assert schemas[0].name == "test_cmd"

    def test_load_preset_metadata(self, tmp_path):
        """Тест загрузки метаданных пресета."""
        from src.infrastructure.command.command_schema_repository import load_preset_metadata

        json_content = '''
        {
            "title": "Custom Preset Title",
            "commands": []
        }
        '''

        preset_file = tmp_path / "custom_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')

        preset_path, preset_title = load_preset_metadata(str(preset_file))

        assert preset_title == "Custom Preset Title"
        assert str(preset_file) in preset_path or preset_file.name in preset_path

    def test_load_preset_metadata_fallback(self, tmp_path):
        """Тест fallback на имя файла при отсутствии title."""
        from src.infrastructure.command.command_schema_repository import load_preset_metadata

        json_content = '''
        {
            "commands": []
        }
        '''

        preset_file = tmp_path / "no_title_preset.json"
        preset_file.write_text(json_content, encoding='utf-8')

        preset_path, preset_title = load_preset_metadata(str(preset_file))

        assert preset_title == "no_title_preset"
    
    def test_parse_sequence_command(self, tmp_path):
        """Тест парсинга команды типа sequence."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "test_sequence",
                    "type": "sequence",
                    "commands": [
                        {
                            "name": "step1",
                            "phrase_variations": ["шаг один"],
                            "action": {"type": "key_press", "key": "1"}
                        },
                        {
                            "name": "step2",
                            "phrase_variations": ["шаг два"],
                            "action": {"type": "key_press", "key": "2"}
                        }
                    ]
                }
            ]
        }
        '''

        config_file = tmp_path / "test_sequence.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        nodes = repository.get_command_nodes()

        assert len(nodes) == 1
        assert isinstance(nodes[0], SequenceCommand)
        assert nodes[0].name == "test_sequence"
        assert nodes[0].type == "sequence"
        assert len(nodes[0].children) == 2
        
        # Проверяем первый дочерний узел
        assert isinstance(nodes[0].children[0], LeafCommand)
        assert nodes[0].children[0].name == "step1"
        assert nodes[0].children[0].phrase_variations == ["шаг один"]
        
        # Проверяем второй дочерний узел
        assert isinstance(nodes[0].children[1], LeafCommand)
        assert nodes[0].children[1].name == "step2"
        assert nodes[0].children[1].phrase_variations == ["шаг два"]
    
    def test_parse_oneof_command(self, tmp_path):
        """Тест парсинга команды типа oneOf."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "test_oneof",
                    "type": "oneOf",
                    "commands": [
                        {
                            "name": "option1",
                            "phrase_variations": ["вариант один"],
                            "action": {"type": "key_press", "key": "a"}
                        },
                        {
                            "name": "option2",
                            "phrase_variations": ["вариант два"],
                            "action": {"type": "key_press", "key": "b"}
                        }
                    ]
                }
            ]
        }
        '''

        config_file = tmp_path / "test_oneof.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        nodes = repository.get_command_nodes()

        assert len(nodes) == 1
        assert isinstance(nodes[0], OneOfCommand)
        assert nodes[0].name == "test_oneof"
        assert nodes[0].type == "oneOf"
        assert len(nodes[0].children) == 2
        
        # Проверяем дочерние узлы
        assert isinstance(nodes[0].children[0], LeafCommand)
        assert nodes[0].children[0].name == "option1"
        assert isinstance(nodes[0].children[1], LeafCommand)
        assert nodes[0].children[1].name == "option2"
    
    def test_parse_nested_structure(self, tmp_path):
        """Тест парсинга вложенной структуры (sequence с oneOf внутри)."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "order",
                    "type": "sequence",
                    "commands": [
                        {
                            "name": "subject",
                            "type": "oneOf",
                            "commands": [
                                {
                                    "name": "to_all",
                                    "phrase_variations": ["команда всем"],
                                    "action": {"type": "key_press", "key": "f1"}
                                },
                                {
                                    "name": "to_first",
                                    "phrase_variations": ["боец один"],
                                    "action": {"type": "key_press", "key": "f2"}
                                }
                            ]
                        },
                        {
                            "name": "directive",
                            "type": "oneOf",
                            "commands": [
                                {
                                    "name": "attack",
                                    "phrase_variations": ["атакуй"],
                                    "action": {"type": "key_press", "key": "1"}
                                },
                                {
                                    "name": "defend",
                                    "phrase_variations": ["защищайся"],
                                    "action": {"type": "key_press", "key": "2"}
                                }
                            ]
                        }
                    ]
                }
            ]
        }
        '''

        config_file = tmp_path / "test_nested.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        nodes = repository.get_command_nodes()

        assert len(nodes) == 1
        assert isinstance(nodes[0], SequenceCommand)
        assert nodes[0].name == "order"
        assert len(nodes[0].children) == 2
        
        # Проверяем первый дочерний узел (oneOf)
        subject = nodes[0].children[0]
        assert isinstance(subject, OneOfCommand)
        assert subject.name == "subject"
        assert len(subject.children) == 2
        assert isinstance(subject.children[0], LeafCommand)
        assert subject.children[0].name == "to_all"
        
        # Проверяем второй дочерний узел (oneOf)
        directive = nodes[0].children[1]
        assert isinstance(directive, OneOfCommand)
        assert directive.name == "directive"
        assert len(directive.children) == 2
        assert isinstance(directive.children[0], LeafCommand)
        assert directive.children[0].name == "attack"
    
    def test_backward_compatibility(self, tmp_path):
        """Тест обратной совместимости - команды без type работают как раньше."""
        from src.infrastructure.command.command_schema_repository import CommandSchemaRepository

        json_content = '''
        {
            "commands": [
                {
                    "name": "simple_cmd",
                    "phrase_variations": ["простая команда"],
                    "action": {"type": "key_press", "key": "x"}
                }
            ]
        }
        '''

        config_file = tmp_path / "test_compat.json"
        config_file.write_text(json_content, encoding='utf-8')

        repository = CommandSchemaRepository(config_path=str(config_file))
        
        # Старый метод get_schemas() должен работать
        schemas = repository.get_schemas()
        assert len(schemas) == 1
        assert schemas[0].name == "simple_cmd"
        
        # Новый метод get_command_nodes() должен работать
        nodes = repository.get_command_nodes()
        assert len(nodes) == 1
        assert isinstance(nodes[0], LeafCommand)
        assert nodes[0].name == "simple_cmd"
        assert nodes[0].type == "command"
