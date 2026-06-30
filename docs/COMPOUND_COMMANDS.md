# Compound Commands

## Overview

Compound commands allow you to create hierarchical command structures that execute multiple actions in sequence. This is particularly useful for games like MechWarrior 5 where you need to issue commands like "команда всему копью атакуй цель" (command all lance attack target).

## Command Types

### 1. Simple Command (type: "command")

The traditional flat command with phrase variations and a single action.

```json
{
  "name": "night_vision",
  "type": "command",
  "phrase_variations": [
    "переключить ночное видение",
    "ночное видение"
  ],
  "priority": 0,
  "action": {
    "type": "key_press",
    "key": "n"
  }
}
```

**Note:** The `type` field is optional for simple commands. If omitted, `"command"` is assumed for backward compatibility.

## Command Reference Metadata

Every command node, subject, and directive may include optional display metadata
used by the desktop Command Reference:

```json
{
  "name": "night_vision",
  "title": "Ночное видение",
  "description": "Включить или выключить ночное видение.",
  "category": "Системы меха",
  "phrase_variations": ["переключить ночное видение"],
  "action": { "type": "key_press", "key": "n" }
}
```

- `name` remains the stable technical command ID.
- `title` is the human-readable command label.
- `description` explains the effect of the command.
- `category` groups root commands in the reference. Children inherit the nearest
  parent category when their own value is omitted.
- Missing metadata never changes matching or execution. The UI derives a title
  from `name`, hides an absent description, and uses `PROFILE COMMANDS` as the
  fallback category.

### 2. Sequence Command (type: "sequence")

A sequence of commands that must all match in order. If any child command fails to match, the entire sequence fails.

```json
{
  "name": "order",
  "type": "sequence",
  "commands": [
    {
      "name": "subject",
      "phrase_variations": ["команда всем"],
      "action": {"type": "key_press", "key": "f1"}
    },
    {
      "name": "directive",
      "phrase_variations": ["атакуй"],
      "action": {"type": "key_press", "key": "f1"}
    }
  ]
}
```

**Example input:** "команда всем атакуй"
**Actions executed:** F1, then F1 (with 50ms delay between)

### 3. OneOf Command (type: "oneOf")

A choice between alternative commands. The first matching child command is selected.

```json
{
  "name": "target_selection",
  "type": "oneOf",
  "commands": [
    {
      "name": "all_lance",
      "phrase_variations": ["всем"],
      "action": {"type": "key_press", "key": "f1"}
    },
    {
      "name": "first_lancemate",
      "phrase_variations": ["первому"],
      "action": {"type": "key_press", "key": "f2"}
    }
  ]
}
```

**Example input:** "всем" → Executes F1
**Example input:** "первому" → Executes F2

## Nested Structures

You can nest `sequence` and `oneOf` commands to create complex command trees:

```json
{
  "name": "order",
  "type": "sequence",
  "commands": [
    {
      "name": "subject",
      "type": "oneOf",
      "commands": [
        {
          "name": "all",
          "phrase_variations": ["команда всем", "всем"],
          "action": {"type": "key_press", "key": "f1"}
        },
        {
          "name": "first",
          "phrase_variations": ["первому", "боец один"],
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
          "phrase_variations": ["атакуй", "атаковать"],
          "action": {"type": "key_press", "key": "1"}
        },
        {
          "name": "defend",
          "phrase_variations": ["защищайся", "оборона"],
          "action": {"type": "key_press", "key": "2"}
        }
      ]
    }
  ]
}
```

This structure allows combinations like:

- "команда всем атакуй" → F1 + 1
- "первому защищайся" → F2 + 2
- "всем оборона" → F1 + 2

## Matching Algorithm

The compound command matching algorithm works recursively:

1. **Sequence Matching**: For a sequence to match, all child commands must match consecutively in the input text. The algorithm tries to match each child starting from the current position. If any child fails, the entire sequence fails.
2. **OneOf Matching**: For a oneOf to match, at least one child command must match. The algorithm tries children in order and returns the first successful match.
3. **Leaf Matching**: Simple commands use phonetic and Levenshtein distance matching with n-grams, just like in the original implementation.
4. **Position Tracking**: Successfully matched commands consume tokens from the input, preventing overlapping matches.

## Action Execution

When a compound command is recognized:

1. All leaf actions are collected in order
2. Each action is executed sequentially
3. A 50ms delay is added between actions for game input reliability
4. If an action fails, the error is logged but subsequent actions continue

## Example Configuration

See `profiles/mw5mercs.default.json` for a complete example combining simple commands and compound structures.

## Backward Compatibility

- Existing profile files without `type` fields continue to work
- Commands default to `type: "command"` if not specified
- The old `get_schemas()` method still works for simple commands
- Mixed configurations with both simple and compound commands are supported
- Profiles without `title`, `description`, or `category` remain valid

## Testing

To test compound commands:

1. Load a profile with compound structures (e.g., `mw5mercs.default.json`)
2. Try speaking complete sequences:
  - "команда всему копью атакуй цель"
  - "боец один следуй за мной"
  - "весь отряд занять позицию"
3. Watch the log output to see which commands are recognized and executed

## Troubleshooting

**Problem:** Sequence command not matching even though all parts are present

**Solution:** Check that the input words match exactly (or phonetically) with the phrase_variations. Ensure there are no extra words between the sequence parts.

**Problem:** Only the first action executes

**Solution:** Check the logs. If both commands are recognized but only one action executes, check that mechcomm is enabled (voice input toggle).

**Problem:** Commands from inside a sequence match individually

**Solution:** This should not happen - leaf commands inside sequences/oneOf only match as part of the compound structure. Check your configuration for proper nesting.
