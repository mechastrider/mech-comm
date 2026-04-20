"""Generate expected.json for parity tests using Python prototype analyzer."""
import sys
import os
import json

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(REPO_ROOT, "prototype"))

from src.domain.entities.command import (  # noqa: E402
    CommandSchema,
    KeyPressAction,
    KeyHoldAction,
)
from src.infrastructure.command.phonetic_command_analyzer import (  # noqa: E402
    PhoneticCommandAnalyzer,
    _to_phonemes,
    _levenshtein_similarity,
)

schemas = [
    CommandSchema(
        name="fire",
        phrase_variations=["огонь", "стрелять", "открыть огонь"],
        action=KeyPressAction(key="f"),
        priority=10,
    ),
    CommandSchema(
        name="reload",
        phrase_variations=["перезарядка", "перезарядить"],
        action=KeyPressAction(key="r"),
        priority=10,
    ),
    CommandSchema(
        name="attack",
        phrase_variations=["атакуй", "атака"],
        action=KeyPressAction(key="a"),
        priority=10,
    ),
    CommandSchema(
        name="brake",
        phrase_variations=["тормоз", "стоп"],
        action=KeyHoldAction(key="b", duration_ms=200),
        priority=5,
    ),
    CommandSchema(
        name="jump",
        phrase_variations=["прыжок", "прыгай"],
        action=KeyPressAction(key="space"),
        priority=8,
    ),
    CommandSchema(
        name="cancel",
        phrase_variations=["отмена", "отбой"],
        action=KeyPressAction(key="escape"),
        priority=15,
    ),
]

test_cases = [
    {"input": ["огонь"], "label": "exact_single"},
    {"input": ["стрелять"], "label": "exact_alternative"},
    {"input": ["агонь"], "label": "phoneme_vowel_swap"},
    {"input": ["открыть", "огонь"], "label": "multi_word_exact"},
    {"input": ["огонь", "перезарядка"], "label": "two_commands"},
    {"input": ["атакуй"], "label": "attack_exact"},
    {"input": ["атака"], "label": "attack_phoneme"},
    {"input": ["тормоз"], "label": "brake_exact"},
    {"input": ["прыжок"], "label": "jump_exact"},
    {"input": ["отмена"], "label": "cancel_exact"},
    {"input": ["отбой"], "label": "cancel_alternative"},
    {"input": ["огонь", "атакуй", "перезарядка"], "label": "three_commands"},
    {"input": ["привет", "мир"], "label": "no_match"},
    {"input": ["ОГОНЬ"], "label": "uppercase"},
    {"input": ["огонь!"], "label": "punctuation"},
    {"input": ["перизарядка"], "label": "fuzzy_reload"},
    {"input": ["атакуй", "огонь"], "label": "attack_then_fire"},
    {"input": ["прыгай", "тормоз", "отмена"], "label": "three_different"},
    {"input": ["стрелять", "отбой"], "label": "fire_cancel"},
    {"input": ["огонь", "огонь"], "label": "duplicate_fire"},
]

analyzer = PhoneticCommandAnalyzer(schemas=schemas)

results = {
    "description": "Expected results from Python PhoneticCommandAnalyzer (leaf commands only). "
                   "Used by Rust parity tests in mech-comm-rs/tests/parity/",
    "phoneme_encoding": [],
    "levenshtein_pairs": [],
    "test_cases": [],
}

encoding_tests = [
    {"input": "огонь", "expected": "agan"},
    {"input": "атакуй", "expected": "atakuj"},
    {"input": "перезарядка", "expected": "perezaradka"},
    {"input": "стрелять", "expected": "strelat"},
    {"input": "тормоз", "expected": "tarmaz"},
    {"input": "прыжок", "expected": "prizhak"},
    {"input": "отмена", "expected": "atmana"},
    {"input": "отбой", "expected": "atbaj"},
    {"input": "прыгай", "expected": "prigaj"},
    {"input": "стоп", "expected": "stap"},
]

for t in encoding_tests:
    actual = _to_phonemes(t["input"])
    results["phoneme_encoding"].append({
        "input": t["input"],
        "expected_phonemes": t["expected"],
        "actual_phonemes": actual,
        "match": actual == t["expected"],
    })

lev_tests = [
    {"s1": "agan", "s2": "agan", "desc": "identical"},
    {"s1": "agan", "s2": "agany", "desc": "one_insert"},
    {"s1": "atakuj", "s2": "atakoj", "desc": "one_sub"},
    {"s1": "strelat", "s2": "strelat", "desc": "identical"},
    {"s1": "perezaradka", "s2": "perizaradka", "desc": "vowel_swap"},
]

for t in lev_tests:
    sim = _levenshtein_similarity(t["s1"], t["s2"])
    results["levenshtein_pairs"].append({
        "s1": t["s1"],
        "s2": t["s2"],
        "desc": t["desc"],
        "similarity": round(sim, 6),
    })

for tc in test_cases:
    cmds = analyzer.analyze(tc["input"])
    recognized = []
    for cmd in cmds:
        recognized.append({
            "schema_id": cmd.schema.name,
            "confidence": round(cmd.confidence, 6),
            "source_text": " ".join(cmd.matched_words) if cmd.matched_words else tc["input"][0],
        })
    results["test_cases"].append({
        "label": tc["label"],
        "input": tc["input"],
        "expected_commands": recognized,
    })

output_file = os.path.join(
    REPO_ROOT, "mech-comm-rs", "tests", "parity", "expected.json"
)
os.makedirs(os.path.dirname(output_file), exist_ok=True)
with open(output_file, "w", encoding="utf-8") as f:
    json.dump(results, f, ensure_ascii=False, indent=2)

print(f"Generated {output_file} with {len(test_cases)} test cases")
