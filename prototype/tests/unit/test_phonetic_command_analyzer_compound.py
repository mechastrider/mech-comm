"""Unit tests for PhoneticCommandAnalyzer with compound commands."""
import pytest

from src.domain.entities.command import (
    LeafCommand,
    SequenceCommand,
    OneOfCommand,
    KeyPressAction,
    CompoundRecognizedCommand,
    RecognizedCommand
)
from src.infrastructure.command.phonetic_command_analyzer import PhoneticCommandAnalyzer


class TestPhoneticCommandAnalyzerCompound:
    """Тесты для PhoneticCommandAnalyzer с compound commands."""

    def test_match_sequence_success(self):
        """Тест успешного сопоставления sequence команды."""
        # Создаем sequence: "команда всем" + "атакуй"
        sequence = SequenceCommand(
            name="order",
            type="sequence",
            children=[
                LeafCommand(
                    name="to_all",
                    type="command",
                    phrase_variations=["команда всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="attack",
                    type="command",
                    phrase_variations=["атакуй"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[sequence])
        
        # Тестируем входной текст, который должен совпасть
        result = analyzer.analyze_text("команда всем атакуй")
        
        assert len(result) == 1
        assert isinstance(result[0], CompoundRecognizedCommand)
        assert result[0].root.name == "order"
        assert len(result[0].matched_leaves) == 2
        assert result[0].matched_leaves[0].schema.name == "to_all"
        assert result[0].matched_leaves[1].schema.name == "attack"

    def test_match_sequence_partial_failure(self):
        """Тест неуспешного сопоставления sequence - не совпала вторая часть."""
        sequence = SequenceCommand(
            name="order",
            type="sequence",
            children=[
                LeafCommand(
                    name="to_all",
                    type="command",
                    phrase_variations=["команда всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="attack",
                    type="command",
                    phrase_variations=["атакуй"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[sequence])
        
        # Тестируем входной текст, где не совпадает вторая часть
        result = analyzer.analyze_text("команда всем защищайся")
        
        # Sequence не должна совпасть, так как "защищайся" != "атакуй"
        assert len(result) == 0

    def test_match_oneof_first_option(self):
        """Тест сопоставления oneOf - совпадает первый вариант."""
        oneof = OneOfCommand(
            name="target",
            type="oneOf",
            children=[
                LeafCommand(
                    name="all",
                    type="command",
                    phrase_variations=["всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="first",
                    type="command",
                    phrase_variations=["первому"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[oneof])
        
        result = analyzer.analyze_text("всем")
        
        assert len(result) == 1
        # oneOf возвращает RecognizedCommand для листа
        assert isinstance(result[0], RecognizedCommand)
        assert result[0].schema.name == "all"

    def test_match_oneof_second_option(self):
        """Тест сопоставления oneOf - совпадает второй вариант."""
        oneof = OneOfCommand(
            name="target",
            type="oneOf",
            children=[
                LeafCommand(
                    name="all",
                    type="command",
                    phrase_variations=["всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="first",
                    type="command",
                    phrase_variations=["первому"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[oneof])
        
        result = analyzer.analyze_text("первому")
        
        assert len(result) == 1
        assert isinstance(result[0], RecognizedCommand)
        assert result[0].schema.name == "first"

    def test_match_oneof_failure(self):
        """Тест неуспешного сопоставления oneOf - ни один вариант не подходит."""
        oneof = OneOfCommand(
            name="target",
            type="oneOf",
            children=[
                LeafCommand(
                    name="all",
                    type="command",
                    phrase_variations=["всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="first",
                    type="command",
                    phrase_variations=["первому"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[oneof])
        
        result = analyzer.analyze_text("никому")
        
        assert len(result) == 0

    def test_match_nested_structure(self):
        """Тест сопоставления вложенной структуры (sequence с oneOf внутри)."""
        # Создаем структуру: sequence(oneOf("всем", "первому") + oneOf("атакуй", "защищайся"))
        sequence = SequenceCommand(
            name="order",
            type="sequence",
            children=[
                OneOfCommand(
                    name="target",
                    type="oneOf",
                    children=[
                        LeafCommand(
                            name="all",
                            type="command",
                            phrase_variations=["всем"],
                            action=KeyPressAction(key="f1"),
                            priority=1
                        ),
                        LeafCommand(
                            name="first",
                            type="command",
                            phrase_variations=["первому"],
                            action=KeyPressAction(key="f2"),
                            priority=1
                        )
                    ]
                ),
                OneOfCommand(
                    name="action",
                    type="oneOf",
                    children=[
                        LeafCommand(
                            name="attack",
                            type="command",
                            phrase_variations=["атакуй"],
                            action=KeyPressAction(key="1"),
                            priority=1
                        ),
                        LeafCommand(
                            name="defend",
                            type="command",
                            phrase_variations=["защищайся"],
                            action=KeyPressAction(key="2"),
                            priority=1
                        )
                    ]
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[sequence])
        
        # Тестируем разные комбинации
        result1 = analyzer.analyze_text("всем атакуй")
        assert len(result1) == 1
        assert isinstance(result1[0], CompoundRecognizedCommand)
        assert len(result1[0].matched_leaves) == 2
        assert result1[0].matched_leaves[0].schema.name == "all"
        assert result1[0].matched_leaves[1].schema.name == "attack"
        
        result2 = analyzer.analyze_text("первому защищайся")
        assert len(result2) == 1
        assert isinstance(result2[0], CompoundRecognizedCommand)
        assert len(result2[0].matched_leaves) == 2
        assert result2[0].matched_leaves[0].schema.name == "first"
        assert result2[0].matched_leaves[1].schema.name == "defend"

    def test_phonetic_matching_in_compound(self):
        """Тест фонетического сопоставления в compound командах."""
        sequence = SequenceCommand(
            name="order",
            type="sequence",
            children=[
                LeafCommand(
                    name="to_all",
                    type="command",
                    phrase_variations=["команда копью"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="attack",
                    type="command",
                    phrase_variations=["атакуй цель"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[sequence])
        
        # Тестируем с небольшими фонетическими отклонениями
        result = analyzer.analyze_text("камонда капью атакуй цел")
        
        # Должна совпасть с достаточной уверенностью
        assert len(result) == 1
        assert isinstance(result[0], CompoundRecognizedCommand)
        assert len(result[0].matched_leaves) == 2

    def test_multiple_compound_commands(self):
        """Тест сопоставления нескольких compound команд в одном тексте."""
        cmd1 = SequenceCommand(
            name="order1",
            type="sequence",
            children=[
                LeafCommand(
                    name="all",
                    type="command",
                    phrase_variations=["всем"],
                    action=KeyPressAction(key="f1"),
                    priority=1
                ),
                LeafCommand(
                    name="attack",
                    type="command",
                    phrase_variations=["атакуй"],
                    action=KeyPressAction(key="f2"),
                    priority=1
                )
            ]
        )
        
        cmd2 = LeafCommand(
            name="cancel",
            type="command",
            phrase_variations=["отмена"],
            action=KeyPressAction(key="f5"),
            priority=2
        )
        
        analyzer = PhoneticCommandAnalyzer(command_nodes=[cmd1, cmd2])
        
        # В тексте "всем атакуй отмена" должны совпасть обе команды
        result = analyzer.analyze_text("всем атакуй отмена")
        
        # Ожидаем 2 команды: compound и простую
        assert len(result) == 2
        assert isinstance(result[0], CompoundRecognizedCommand)
        assert result[0].root.name == "order1"
        assert isinstance(result[1], RecognizedCommand)
        assert result[1].schema.name == "cancel"
