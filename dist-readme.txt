Mech-Comm — Voice-Controlled Game Input
========================================

QUICK START
-----------

1. Copy config.example.yaml to config.yaml and edit model paths.
2. Download a Vosk model (e.g. vosk-model-small-ru-0.22) and extract to ./models/.
3. Download silero_vad.onnx and place at ./models/silero_vad.onnx.
4. Run:  mech-comm.exe
5. (Optional) UI without audio/STT/keyboard:  mech-comm.exe --fake

STT engines (stt.engine in config.yaml):
  vosk   — default; https://alphacephei.com/vosk/models
  sherpa — streaming ONNX; see project docs/SHERPA_ONNX.md in the repository

COMMAND-LINE OPTIONS
--------------------
  --config <PATH>    Path to config file (default: config.yaml)
  --log-level <LVL>  Log level: trace, debug, info, warn, error
  --fake             Use fake adapters (no audio/VAD/STT/keyboard)

PROFILES
-------
Example profiles ship under profiles/ (MW5 and others).
At runtime the app reads ./profiles/ relative to the process working directory —
run mech-comm from the folder that contains profiles/, or copy profiles/ next to the executable.

MODELS
------
- Vosk STT:   https://alphacephei.com/vosk/models
- Silero VAD: https://github.com/snakers4/silero-vad

DEV DIAGNOSTICS
---------------
Enable in config.yaml (see config.example.yaml):

  dev:
    enabled: true
    diagnostics:
      dir: ./var/diag
      max_sessions: 20
      log_jsonl: true
      write_audio_segments: true
      include_prebuffer_in_audio: true

Creates session-*/ under var/diag/ with session_meta.json, events.jsonl, and optional
utt-*.wav audio segments. Old sessions are rotated by max_sessions.

DEVELOPMENT / TESTS
-------------------
From the repository root (contributors):

  cargo test --workspace
  cargo test --test mw5_integration_v3

Heavy STT tests need models and Cargo features, e.g.:
  cargo test --test vosk_stt_integration --features vosk -- --ignored

Full documentation: docs/README.md in the repository.

LICENSE
-------
MIT License. See LICENSE file.
