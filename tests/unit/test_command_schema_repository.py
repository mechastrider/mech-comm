"""Unit tests for CommandSchemaRepository."""
import pytest

from src.domain.entities.command import KeyPressAction, KeyHoldAction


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
