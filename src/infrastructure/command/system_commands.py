"""System commands declared in code with highest priority (no keyboard handling)."""
from typing import List

from src.domain.entities.command import CommandSchema, SystemAction

SYSTEM_COMMAND_PRIORITY = 10000


def get_system_schemas() -> List[CommandSchema]:
    """Return system command schemas: disable/enable mechcomm, disable microphone."""
    return [
        CommandSchema(
            name="disable mechcomm",
            phrase_variations=[
                "отключить голосовое управление",
                "отключить голосовой ввод",
                "отключить мехком",
                "выключить голосовое управление",
                "выключить голосовой ввод",
                "выключить мехком",
            ],
            action=SystemAction("disable_mechcomm"),
            priority=SYSTEM_COMMAND_PRIORITY,
        ),
        CommandSchema(
            name="enable mechcomm",
            phrase_variations=[
                "включить голосовое управление",
                "включить голосовой ввод",
                "включить мехком",
            ],
            action=SystemAction("enable_mechcomm"),
            priority=SYSTEM_COMMAND_PRIORITY,
        ),
        CommandSchema(
            name="disable microphone",
            phrase_variations=[
                "выключить микрофон",
                "отключить микрофон",
            ],
            action=SystemAction("disable_microphone"),
            priority=SYSTEM_COMMAND_PRIORITY,
        ),
    ]
