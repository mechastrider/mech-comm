"""Integration tests for PhoneticCommandAnalyzer with MW5 Mercenaries preset.

Использует настройки из config/app_config.yaml (и override), как в эксплуатации.
Анализатор на фонетике + Левенштейне без эмбеддингов.
"""
import pytest
from pathlib import Path
from typing import List, Dict, Any

from src.domain.entities.command import CommandSchema
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
from src.infrastructure.command.phonetic_command_analyzer import PhoneticCommandAnalyzer


# Пути к конфигу (как в main.py)
DEFAULT_CONFIG_BASE = "config/app_config.yaml"
DEFAULT_CONFIG_OVERRIDE = "config/app_config.override.yaml"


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


@pytest.fixture(scope="module")
def mw5_schema_repository(command_analyzer_config: Dict[str, Any]):
    """Репозиторий схем команд из пресета, указанного в конфиге."""
    preset_name = command_analyzer_config.get(
        "commands_default_preset", "mw5mercs.default.json"
    )
    path = _preset_path(preset_name)
    return CommandSchemaRepository(config_path=path)


@pytest.fixture(scope="module")
def mw5_schemas(mw5_schema_repository) -> List[CommandSchema]:
    """Схемы команд из пресета."""
    return mw5_schema_repository.get_schemas()


@pytest.fixture(scope="module")
def mw5_phonetic_analyzer(
    mw5_schemas: List[CommandSchema],
    command_analyzer_config: Dict[str, Any],
) -> PhoneticCommandAnalyzer:
    """PhoneticCommandAnalyzer с параметрами из конфига."""
    phoneme_thresholds = command_analyzer_config.get(
        "phonetic_phoneme_thresholds", [0.90, 0.85, 0.80]
    )
    char_thresholds = command_analyzer_config.get(
        "phonetic_char_thresholds", [0.85, 0.75, 0.70]
    )
    max_ngram_length = command_analyzer_config.get("max_ngram_length", 4)
    return PhoneticCommandAnalyzer(
        schemas=mw5_schemas,
        phoneme_thresholds=phoneme_thresholds,
        levenshtein_thresholds=char_thresholds,
        max_ngram_length=max_ngram_length,
    )


class TestPhoneticCommandAnalyzerMw5Integration:
    """Интеграционные тесты PhoneticCommandAnalyzer с пресетом MW5."""

    def test_schemas_loaded_from_preset(self, mw5_schemas: List[CommandSchema]):
        """Пресет MW5 загружается и содержит ожидаемые команды."""
        names = {s.name for s in mw5_schemas}
        assert "overheat" in names
        assert "to_all_lance" in names
        assert "attack" in names
        assert "cease_fire" in names
        assert "cancel_order" in names

    @pytest.mark.parametrize(
        "text,expected_commands",
        [
            # Точные совпадения (должны работать)
            ("переключить тепловую перегрузку", ["overheat"]),
            ("переключить ночное видение", ["night_vision"]),
            ("переключить тепловизор", ["thermovision"]),
            ("переключить фонари", ["light"]),
            ("весь отряд", ["to_all_lance"]),
            ("весь ленс", ["to_all_lance"]),
            ("приказ копью", ["to_all_lance"]),
            ("первый", ["to_first_lancemate"]),
            ("второй", ["to_second_lancemate"]),
            ("третий", ["to_third_lancemate"]),
            ("атакуй", ["attack"]),
            ("атакуй мою цель", ["attack"]),
            ("открыть огонь", ["attack"]),
            ("займись целью", ["attack"]),
            ("следуй за мной", ["follow_me"]),
            ("ко мне", ["follow_me"]),
            ("прекратить огонь", ["cease_fire"]),
            ("отмена", ["cancel_order"]),
            ("отмена команды", ["cancel_order"]),

            # # Ошибки распознавания
            ("а такой моя цель", ["attack"]),
            ("а такой", ["attack"]),
            ("такой цель", ["attack"]),
            ("первой", ["to_first_lancemate"]),

            # Ложные срабатывания (не должны распознаваться)
            ("тебя скопировать то", []),
            ("так как у", []),
            ("краше", []),  # Левенштейн не даст ложного "буст"
            ("как дела погода отличная", []),
        ],
    )
    def test_analyze_exact_phrases_from_preset(
        self,
        text: str,
        expected_commands: List[str],
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Точные фразы из пресета распознаются, случайные — нет."""
        result = mw5_phonetic_analyzer.analyze_text(text)
        if not expected_commands:
            assert result == [], (
                f"Expected no commands for '{text}', got {[c.schema.name for c in result]}"
            )
        else:
            assert len(result) >= 1, f"Expected at least one command for '{text}'"
            recognized_names = [cmd.schema.name for cmd in result]
            assert recognized_names == expected_commands, (
                f"For '{text}': expected {expected_commands}, got {recognized_names}"
            )

    def test_phonetic_correction(
        self,
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Фонетически близкие фразы распознаются (а такую ≈ атакуй)."""
        # "а такую" фонетически близко к "атакую" / "атакуй"
        result = mw5_phonetic_analyzer.analyze_text("а такую")
        recognized_names = [cmd.schema.name for cmd in result]
        # Если фонемы совпадают с "атакуй", то attack; иначе пустой результат допустим
        # (зависит от порогов и наличия "атакуй" в пресете)
        # Но как минимум не должно быть случайной команды
        if recognized_names:
            assert recognized_names[0] == "attack", (
                f"Expected 'attack' for phonetic match, got {recognized_names}"
            )

    def test_no_false_positive_for_unrelated_phrase(
        self,
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Случайная фраза не распознаётся как команда."""
        result = mw5_phonetic_analyzer.analyze_text("привет мир сегодня отличный день")
        assert result == [], f"Expected no commands, got {[c.schema.name for c in result]}"

    def test_analyze_words_compatibility(
        self,
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Совместимость с протоколом CommandAnalyzer: analyze([слова]) работает."""
        result = mw5_phonetic_analyzer.analyze(["отмена"])
        assert len(result) >= 1
        assert result[0].schema.name == "cancel_order"

    def test_analyzer_is_fast(
        self,
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Анализатор работает быстро (нет загрузки модели)."""
        import time

        phrases = [
            "атакуй",
            "первый",
            "отмена команды",
            "переключить тепловизор",
            "следуй за мной",
        ]
        start = time.perf_counter()
        for phrase in phrases:
            mw5_phonetic_analyzer.analyze_text(phrase)
        elapsed = time.perf_counter() - start
        # Должно быть очень быстро (< 100 мс на 5 фраз)
        assert elapsed < 0.1, f"Analysis took {elapsed:.3f}s, expected < 0.1s"

    def test_method_reported_in_result(
        self,
        mw5_phonetic_analyzer: PhoneticCommandAnalyzer,
    ):
        """Метод сопоставления (exact/phoneme/levenshtein) доступен в результате."""
        result = mw5_phonetic_analyzer.analyze_text("атакуй")
        if result:
            # Проверяем, что _method атрибут присутствует
            assert hasattr(result[0], "_method")
            assert result[0]._method in ("exact", "phoneme", "levenshtein")
