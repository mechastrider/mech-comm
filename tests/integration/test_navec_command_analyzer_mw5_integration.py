"""Integration tests for NavecCommandAnalyzer with MW5 Mercenaries preset and PhoneticMatcher.

Использует настройки из config/app_config.yaml (и override), как в эксплуатации.
Пресет команд, пороги эмбеддингов и PhoneticMatcher берутся из конфига.
"""
import pytest
from pathlib import Path
from typing import List, Dict, Any

from src.domain.entities.command import CommandSchema
from src.infrastructure.config.config_loader import ConfigLoader
from src.infrastructure.command.command_schema_repository import CommandSchemaRepository
from src.infrastructure.command.navec_command_analyzer import NavecCommandAnalyzer
from src.infrastructure.command.phonetic_matcher import (
    PhoneticMatcher,
    DEFAULT_PHONEME_THRESHOLD,
    DEFAULT_LEVENSHTEIN_THRESHOLD,
)

try:
    from src.infrastructure.embeddings.navec_embedding_service import (
        NavecEmbeddingService,
        HAS_NAVEC,
    )
except ImportError:
    HAS_NAVEC = False
    NavecEmbeddingService = None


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
    """Конфигурация приложения из config/app_config.yaml и override (как в main)."""
    base_path = _resolve_config_path(DEFAULT_CONFIG_BASE)
    override_path = _resolve_config_path(DEFAULT_CONFIG_OVERRIDE)
    loader = ConfigLoader(base_config_path=base_path, override_config_path=override_path)
    return loader.load()


@pytest.fixture(scope="module")
def command_analyzer_config(app_config: Dict[str, Any]) -> Dict[str, Any]:
    """Секция command_analyzer из конфига."""
    return app_config.get("command_analyzer", {})


def _preset_path(commands_preset_name: str) -> str:
    """Полный путь к файлу пресета (как в main.py: ./presets/{name})."""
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
    """Схемы команд из пресета (имя пресета из конфига)."""
    return mw5_schema_repository.get_schemas()


@pytest.fixture(scope="module")
def mw5_phonetic_matcher(
    mw5_schema_repository,
    command_analyzer_config: Dict[str, Any],
) -> PhoneticMatcher:
    """PhoneticMatcher на основе фраз пресета; пороги из конфига (command_analyzer.phonetic_matcher)."""
    phrases = mw5_schema_repository.get_all_phrases()
    phonetic_cfg = command_analyzer_config.get("phonetic_matcher", {})
    phoneme_threshold = phonetic_cfg.get(
        "phoneme_threshold", DEFAULT_PHONEME_THRESHOLD
    )
    levenshtein_threshold = phonetic_cfg.get(
        "levenshtein_threshold", DEFAULT_LEVENSHTEIN_THRESHOLD
    )
    return PhoneticMatcher(
        phrases=phrases,
        phoneme_threshold=phoneme_threshold,
        levenshtein_threshold=levenshtein_threshold,
    )


@pytest.fixture(scope="module")
def navec_embedding_service(command_analyzer_config: Dict[str, Any]):
    """Реальный NavecEmbeddingService; путь к модели из конфига (загрузка ~1–5 сек)."""
    if not HAS_NAVEC:
        pytest.skip("navec not installed. Install with: pip install navec")
    navec_model_path = command_analyzer_config.get("navec_model_path")
    path = Path(navec_model_path) if navec_model_path else None
    return NavecEmbeddingService(
        model_path=path,
        cache_embeddings=True,
        download_if_missing=True,
    )


@pytest.fixture
def mw5_navec_analyzer_with_phonetic(
    navec_embedding_service,
    mw5_schemas: List[CommandSchema],
    mw5_phonetic_matcher: PhoneticMatcher,
    command_analyzer_config: Dict[str, Any],
):
    """NavecCommandAnalyzer с пресетом и PhoneticMatcher; все параметры из конфига."""
    similarity_thresholds = command_analyzer_config.get(
        "similarity_thresholds", [0.85, 0.80, 0.75]
    )
    max_ngram_length = command_analyzer_config.get("max_ngram_length", 4)
    return NavecCommandAnalyzer(
        embedding_service=navec_embedding_service,
        schemas=mw5_schemas,
        similarity_thresholds=similarity_thresholds,
        max_ngram_length=max_ngram_length,
        phonetic_matcher=mw5_phonetic_matcher,
    )


@pytest.mark.skipif(not HAS_NAVEC, reason="navec not installed")
@pytest.mark.slow
class TestNavecCommandAnalyzerMw5Integration:
    """Интеграционные тесты NavecCommandAnalyzer с пресетом MW5 и PhoneticMatcher."""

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
            ("атаковать", ["attack"]),
            ("атакуй мою цель", ["attack"]),
            ("открыть огонь", ["attack"]),
            ("следуй за мной", ["follow_me"]),
            ("ко мне", ["follow_me"]),
            ("прекратить огонь", ["cease_fire"]),
            ("отмена", ["cancel_order"]),
            ("отмена команды", ["cancel_order"]),
            
            # ложные срабатывания
            ("тебя скопировать то", []),
            ("так как у", []),
        ],
    )
    def test_analyze_exact_phrases_from_preset(
        self,
        text: str,
        expected_commands: List[str],
        mw5_navec_analyzer_with_phonetic: NavecCommandAnalyzer,
    ):
        """Точные фразы из пресета MW5 распознаются как нужные команды."""
        result = mw5_navec_analyzer_with_phonetic.analyze_text(text)
        if not expected_commands:
            assert result == [], (
                f"Expected no commands for '{text}', got {[c.schema.name for c in result]}"
            )
        else:
            assert len(result) >= 1, f"Expected at least one command for '{text}'"
            recognized_names = [cmd.schema.name for cmd in result]
            assert recognized_names == expected_commands

    def test_phonetic_correction_applied(
        self,
        mw5_navec_analyzer_with_phonetic: NavecCommandAnalyzer,
    ):
        """Фонетическая коррекция STT-ошибки: «а такую» → «атакуй» распознаётся как attack."""
        result = mw5_navec_analyzer_with_phonetic.analyze_text("а такую")
        recognized_names = [cmd.schema.name for cmd in result]
        assert "attack" in recognized_names, (
            f"Phonetic correction 'а такую' -> 'атакуй' expected to yield attack, got {recognized_names}"
        )

    def test_no_false_positive_for_unrelated_phrase(
        self,
        mw5_navec_analyzer_with_phonetic: NavecCommandAnalyzer,
    ):
        """Случайная фраза не из пресета не распознаётся как команда."""
        result = mw5_navec_analyzer_with_phonetic.analyze_text(
            "как дела погода отличная"
        )
        assert result == []

    def test_analyze_words_compatibility(
        self,
        mw5_navec_analyzer_with_phonetic: NavecCommandAnalyzer,
    ):
        """Совместимость с протоколом CommandAnalyzer: analyze([] слов) работает."""
        result = mw5_navec_analyzer_with_phonetic.analyze(["отмена"])
        assert len(result) >= 1
        assert result[0].schema.name == "cancel_order"
