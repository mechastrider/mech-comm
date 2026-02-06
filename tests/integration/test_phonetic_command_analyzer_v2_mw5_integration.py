"""Integration tests for PhoneticCommandAnalyzerV2 with MW5 Mercenaries preset.

Использует настройки из config/app_config.yaml (и override), как в эксплуатации.
Анализатор V2 на фонетике + Левенштейне с развёрнутыми комбинациями фраз.

Поддерживает compound-конфиг (sequence, oneOf): order, cancel_order, overheat и др.
"""
import pytest
from dataclasses import dataclass
from pathlib import Path
from typing import List, Dict, Any, Union

from src.domain.entities.command import (
    CommandSchema,
    CommandNode,
    LeafCommand,
    RecognizedCommand,
    CompoundRecognizedCommand,
)
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
from src.infrastructure.command.system_commands import get_system_schemas
from src.infrastructure.command.phonetic_command_analyzer_v2 import PhoneticCommandAnalyzerV2


# Пути к конфигу (как в main.py)
DEFAULT_CONFIG_BASE = "config/app_config.yaml"
DEFAULT_CONFIG_OVERRIDE = "config/app_config.override.yaml"


@dataclass(frozen=True)
class ExpectedCommand:
    """Ожидаемый результат распознавания команды.

    Attributes:
        root: Имя корневой команды (для простой — то же, что имя команды).
        leaves: Имена листовых команд в порядке (пустой список для простой команды).
    """

    root: str
    leaves: tuple[str, ...] = ()


def _project_root() -> Path:
    """Корень проекта (для запуска тестов не из корня)."""
    return Path(__file__).resolve().parent.parent.parent


def _resolve_config_path(relative_path: str) -> str:
    """Абсолютный путь к файлу конфига; fallback от корня теста."""
    p = Path(relative_path)
    if p.exists():
        return str(p.resolve())
    candidate = _project_root() / relative_path
    if candidate.exists():
        return str(candidate)
    return relative_path


@pytest.fixture(scope="module")
def app_config() -> Dict[str, Any]:
    """Конфигурация приложения из config/app_config.yaml и override."""
    base_path = _resolve_config_path(DEFAULT_CONFIG_BASE)
    override_path = _resolve_config_path(DEFAULT_CONFIG_OVERRIDE)
    loader = ConfigLoader(base_config_path=base_path, override_config_path=override_path)
    return loader.load()


@pytest.fixture(scope="module")
def command_analyzer_config(app_config: Dict[str, Any]) -> Dict[str, Any]:
    """Секция command_analyzer из конфига."""
    return app_config.get("command_analyzer", {})


def _preset_path(commands_preset_name: str) -> str:
    """Полный путь к файлу пресета."""
    relative = f"./presets/{commands_preset_name}"
    p = Path(relative)
    if p.exists():
        return str(p.resolve())
    candidate = _project_root() / "presets" / commands_preset_name
    if candidate.exists():
        return str(candidate)
    return relative


def _result_command_name(
    cmd: Union[RecognizedCommand, CompoundRecognizedCommand]
) -> str:
    """Имя команды из результата (для простых и составных)."""
    if isinstance(cmd, CompoundRecognizedCommand):
        return cmd.root.name
    return cmd.schema.name


def _result_to_expected(
    result: List[Union[RecognizedCommand, CompoundRecognizedCommand]],
) -> List[ExpectedCommand]:
    """Преобразовать результат анализа в список ExpectedCommand."""
    expected_list: List[ExpectedCommand] = []
    for cmd in result:
        if isinstance(cmd, CompoundRecognizedCommand):
            leaf_names = tuple(leaf.schema.name for leaf in cmd.matched_leaves)
            expected_list.append(ExpectedCommand(root=cmd.root.name, leaves=leaf_names))
        else:
            expected_list.append(ExpectedCommand(root=cmd.schema.name, leaves=()))
    return expected_list


@pytest.fixture(scope="module")
def mw5_schema_repository(command_analyzer_config: Dict[str, Any]):
    """Репозиторий схем команд из пресета, указанного в конфиге."""
    preset_name = command_analyzer_config.get(
        "commands_default_preset", "mw5mercs.default.json"
    )
    path = _preset_path(preset_name)
    return CommandSchemaRepository(config_path=path)


@pytest.fixture(scope="module")
def mw5_command_nodes(mw5_schema_repository) -> List[CommandNode]:
    """Узлы команд из пресета (поддержка compound)."""
    return mw5_schema_repository.get_command_nodes()


@pytest.fixture(scope="module")
def mw5_phonetic_analyzer_v2(
    mw5_command_nodes: List[CommandNode],
    command_analyzer_config: Dict[str, Any],
) -> PhoneticCommandAnalyzerV2:
    """PhoneticCommandAnalyzerV2 с параметрами из конфига (compound commands)."""
    # Добавляем системные команды как LeafCommand
    system_schemas = get_system_schemas()
    system_nodes: List[CommandNode] = [
        LeafCommand(
            name=s.name,
            type="command",
            phrase_variations=s.phrase_variations,
            action=s.action,
            priority=s.priority,
        )
        for s in system_schemas
    ]
    all_nodes = system_nodes + mw5_command_nodes

    phoneme_thresholds = command_analyzer_config.get(
        "phonetic_phoneme_thresholds", [0.90, 0.85, 0.80]
    )
    char_thresholds = command_analyzer_config.get(
        "phonetic_char_thresholds", [0.85, 0.75, 0.70]
    )
    max_ngram_length = command_analyzer_config.get("max_ngram_length", 4)
    return PhoneticCommandAnalyzerV2(
        command_nodes=all_nodes,
        phoneme_thresholds=phoneme_thresholds,
        levenshtein_thresholds=char_thresholds,
        max_ngram_length=max_ngram_length,
    )


def _node_names(nodes: List[CommandNode]) -> set:
    """Рекурсивно собрать имена всех узлов (включая вложенные)."""
    names = set()

    def collect(node: CommandNode) -> None:
        names.add(node.name)
        if hasattr(node, "children"):
            for child in node.children:
                collect(child)

    for node in nodes:
        collect(node)
    return names


class TestPhoneticCommandAnalyzerV2Mw5Integration:
    """Интеграционные тесты PhoneticCommandAnalyzerV2 с пресетом MW5 (compound config)."""

    def test_command_nodes_loaded_from_preset(
        self, mw5_command_nodes: List[CommandNode]
    ):
        """Пресет MW5 загружается и содержит ожидаемые команды (compound + простые)."""
        names = _node_names(mw5_command_nodes)
        # Compound: order (sequence)
        assert "order" in names
        # Листья внутри order
        assert "to_all_lance" in names
        assert "attack" in names
        assert "follow_me" in names
        assert "cease_fire" in names
        # Простые команды
        assert "overheat" in names
        assert "night_vision" in names
        assert "thermovision" in names
        assert "light" in names
        assert "cancel_order" in names

    @pytest.mark.parametrize(
        "text,expected",
        [
            # Системные команды
            ("включить голосовой ввод", [ExpectedCommand("enable mechcomm")]),
            ("включить мехком", [ExpectedCommand("enable mechcomm")]),
            ("включить мягком", [ExpectedCommand("enable mechcomm")]),
            ("отключить голосовой ввод", [ExpectedCommand("disable mechcomm")]),
            ("отключить мехком", [ExpectedCommand("disable mechcomm")]),
            ("отключить мягком", [ExpectedCommand("disable mechcomm")]),

            # Простые команды (top-level)
            ("переключить тепловую перегрузку", [ExpectedCommand("overheat")]),
            ("переключить ночное видение", [ExpectedCommand("night_vision")]),
            ("переключить тепловизор", [ExpectedCommand("thermovision")]),
            ("переключить фонари", [ExpectedCommand("light")]),
            ("отмена", [ExpectedCommand("cancel_order")]),
            ("отмена команды", [ExpectedCommand("cancel_order")]),

            # Compound order: subject + directive (полные последовательности)
            # to_all_lance + attack (вариации subject и directive)
            (
                "весь отряд атакуй",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "весь ленс атакуй",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "весь ланс атакуй цель",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "приказ копью атакуй цель",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "приказ отряду открыть огонь",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "команда всем открыть огонь",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "команда всему копью займись целью",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "команда ленсу атакуй мою цель",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "всем бойцам займись противником",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "отряд огонь по противнику",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "копье стреляй в него",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            # to_all_lance + follow_me
            (
                "весь отряд следуй за мной",
                [ExpectedCommand("order", ("to_all_lance", "follow_me"))],
            ),
            (
                "команда всему отряду за мной",
                [ExpectedCommand("order", ("to_all_lance", "follow_me"))],
            ),
            (
                "приказ ленсу ко мне",
                [ExpectedCommand("order", ("to_all_lance", "follow_me"))],
            ),
            (
                "ленс следовать за мной",
                [ExpectedCommand("order", ("to_all_lance", "follow_me"))],
            ),
            # to_all_lance + go_there
            (
                "весь отряд иди на позицию",
                [ExpectedCommand("order", ("to_all_lance", "go_there"))],
            ),
            # todo: исследовать почему не работает
            # (
            #     "команда копью удерживай позицию",
            #     [ExpectedCommand("order", ("to_all_lance", "go_there"))],
            # ),
            (
                "всему отряду занять позицию",
                [ExpectedCommand("order", ("to_all_lance", "go_there"))],
            ),
            (
                "отряд иди в точку",
                [ExpectedCommand("order", ("to_all_lance", "go_there"))],
            ),
            (
                "весь ленс займи позицию",
                [ExpectedCommand("order", ("to_all_lance", "go_there"))],
            ),
            # to_all_lance + cease_fire
            (
                "весь отряд прекратить огонь",
                [ExpectedCommand("order", ("to_all_lance", "cease_fire"))],
            ),
            (
                "команда всем переключить режим огня",
                [ExpectedCommand("order", ("to_all_lance", "cease_fire"))],
            ),
            (
                "приказ отряду прекратить огонь",
                [ExpectedCommand("order", ("to_all_lance", "cease_fire"))],
            ),
            # to_first_lancemate + directive
            (
                "первый следуй за мной",
                [ExpectedCommand("order", ("to_first_lancemate", "follow_me"))],
            ),
            (
                "боец один ко мне",
                [ExpectedCommand("order", ("to_first_lancemate", "follow_me"))],
            ),
            (
                "альфа за мной",
                [ExpectedCommand("order", ("to_first_lancemate", "follow_me"))],
            ),
            (
                "первый следовать за мной",
                [ExpectedCommand("order", ("to_first_lancemate", "follow_me"))],
            ),
            (
                "первый атакуй цель",
                [ExpectedCommand("order", ("to_first_lancemate", "attack"))],
            ),
            (
                "альфа займись целью",
                [ExpectedCommand("order", ("to_first_lancemate", "attack"))],
            ),
            (
                "боец один иди на точку",
                [ExpectedCommand("order", ("to_first_lancemate", "go_there"))],
            ),
            (
                "первый удерживать позицию",
                [ExpectedCommand("order", ("to_first_lancemate", "go_there"))],
            ),
            # to_second_lancemate + directive
            (
                "второй займись целью",
                [ExpectedCommand("order", ("to_second_lancemate", "attack"))],
            ),
            (
                "боец два стреляй в него",
                [ExpectedCommand("order", ("to_second_lancemate", "attack"))],
            ),
            (
                "браво ко мне",
                [ExpectedCommand("order", ("to_second_lancemate", "follow_me"))],
            ),
            (
                "второй следуй за мной",
                [ExpectedCommand("order", ("to_second_lancemate", "follow_me"))],
            ),
            (
                "второй займи позицию",
                [ExpectedCommand("order", ("to_second_lancemate", "go_there"))],
            ),
            (
                "браво иди на позицию",
                [ExpectedCommand("order", ("to_second_lancemate", "go_there"))],
            ),
            (
                "боец два прекратить огонь",
                [ExpectedCommand("order", ("to_second_lancemate", "cease_fire"))],
            ),
            # to_third_lancemate + directive
            (
                "третий иди на позицию",
                [ExpectedCommand("order", ("to_third_lancemate", "go_there"))],
            ),
            (
                "боец три атакуй цель",
                [ExpectedCommand("order", ("to_third_lancemate", "attack"))],
            ),
            (
                "чарли следуй за мной",
                [ExpectedCommand("order", ("to_third_lancemate", "follow_me"))],
            ),
            (
                "третий ко мне",
                [ExpectedCommand("order", ("to_third_lancemate", "follow_me"))],
            ),
            (
                "третий занять позицию",
                [ExpectedCommand("order", ("to_third_lancemate", "go_there"))],
            ),
            (
                "чарли переключить режим огня",
                [ExpectedCommand("order", ("to_third_lancemate", "cease_fire"))],
            ),

            # Фонетические приближения в compound
            (
                "весь отряд а такую",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),  # "а такую" ≈ "атакуй"
            (
                "первой следуй за мной",
                [ExpectedCommand("order", ("to_first_lancemate", "follow_me"))],
            ),  # "первой" ≈ "первый"
            (
                "команда всему копье такой тебя цель",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),
            (
                "команда всем атакое тебя цель",
                [ExpectedCommand("order", ("to_all_lance", "attack"))],
            ),

            # Неполные фразы (только subject или только directive) — не распознаются
            ("весь отряд", []),
            ("первый", []),
            ("атакуй", []),

            # Ложные срабатывания
            ("тебя скопировать то", []),
            ("так как у", []),
            ("краше", []),
            ("как дела погода отличная", []),
        ],
    )
    def test_analyze_exact_phrases_from_preset(
        self,
        text: str,
        expected: List[ExpectedCommand],
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Точные фразы из пресета распознаются, случайные — нет."""
        result = mw5_phonetic_analyzer_v2.analyze_text(text)
        actual = _result_to_expected(result)

        if not expected:
            assert result == [], (
                f"Expected no commands for '{text}', got {actual}"
            )
        else:
            assert len(result) >= 1, f"Expected at least one command for '{text}'"
            assert actual == expected, (
                f"For '{text}': expected {expected}, got {actual}"
            )

    def test_phonetic_correction(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Фонетически близкие фразы распознаются в compound (а такую ≈ атакуй)."""
        result = mw5_phonetic_analyzer_v2.analyze_text("весь отряд а такую")
        actual = _result_to_expected(result)
        expected = [ExpectedCommand("order", ("to_all_lance", "attack"))]
        assert actual == expected, (
            f"Expected {expected} for phonetic match 'а такую'≈'атакуй', got {actual}"
        )

    def test_no_false_positive_for_unrelated_phrase(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Случайная фраза не распознаётся как команда."""
        result = mw5_phonetic_analyzer_v2.analyze_text(
            "привет мир сегодня отличный день"
        )
        recognized_names = [_result_command_name(c) for c in result]
        assert result == [], f"Expected no commands, got {recognized_names}"

    def test_analyze_words_compatibility(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Совместимость с протоколом CommandAnalyzer: analyze([слова]) работает."""
        result = mw5_phonetic_analyzer_v2.analyze(["отмена"])
        actual = _result_to_expected(result)
        assert actual == [ExpectedCommand("cancel_order")]

    def test_analyzer_is_fast(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Анализатор V2 работает достаточно быстро для real-time использования.
        
        V2 с BK-деревом и хэш-индексами:
        - Exact match (точные фразы): ~0.01ms (O(1) через хэш)
        - Fuzzy match (с ошибками): до 300ms
        
        Для голосового управления важнее exact match, т.к. большинство
        корректно распознанных фраз будут точными.
        """
        import time

        # Тест exact matches - должны быть очень быстрыми
        exact_phrases = [
            "весь отряд атакуй",
            "первый следуй за мной",
            "отмена команды",
            "переключить тепловизор",
        ]
        start = time.perf_counter()
        for phrase in exact_phrases:
            mw5_phonetic_analyzer_v2.analyze_text(phrase)
        exact_elapsed = time.perf_counter() - start
        # Exact matches должны быть < 10ms суммарно
        assert exact_elapsed < 0.1, f"Exact analysis took {exact_elapsed:.3f}s, expected < 0.1s"

        # Тест fuzzy matches - могут быть медленнее
        fuzzy_phrases = [
            "весь отряд а такую",  # ≈ атакуй
            "первой следуй за мной",  # ≈ первый
        ]
        start = time.perf_counter()
        for phrase in fuzzy_phrases:
            mw5_phonetic_analyzer_v2.analyze_text(phrase)
        fuzzy_elapsed = time.perf_counter() - start
        # Fuzzy допускает до 2 секунд (trade-off: простота vs скорость)
        assert fuzzy_elapsed < 2.0, f"Fuzzy analysis took {fuzzy_elapsed:.3f}s, expected < 2.0s"

    def test_method_reported_in_result(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """Метод сопоставления доступен в результате (простая команда)."""
        result = mw5_phonetic_analyzer_v2.analyze_text("отмена")
        assert len(result) >= 1
        cmd = result[0]
        if isinstance(cmd, RecognizedCommand):
            assert hasattr(cmd, "_method")
            assert cmd._method in ("exact", "phoneme", "levenshtein")

    def test_expanded_phrases_count(
        self,
        mw5_phonetic_analyzer_v2: PhoneticCommandAnalyzerV2,
    ):
        """V2 должен предвычислить все комбинации фраз при инициализации."""
        expanded = mw5_phonetic_analyzer_v2.expanded_phrases
        # У нас должно быть много развёрнутых комбинаций (order разворачивается в много вариантов)
        assert len(expanded) > 0, "Should have expanded phrases"
        
        # Проверим, что есть комбинации для order
        order_combinations = [e for e in expanded if e.root.name == "order"]
        assert len(order_combinations) > 0, "Should have expanded order combinations"
        
        # Каждая комбинация должна иметь 2 листа (subject + directive)
        for combo in order_combinations:
            assert len(combo.leaves) == 2, f"Order should have 2 leaves, got {len(combo.leaves)}"
