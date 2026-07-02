Mech-Comm — Voice-Controlled Game Input
========================================

QUICK START
-----------

1. Run:  mech-comm.exe
2. The first-run wizard walks you through language (English/Russian),
   microphone, STT model (with an in-app Download button), game profile,
   and a voice check. No manual model downloads are needed for the
   default Vosk models or Silero VAD.
3. (Optional) UI without audio/STT/keyboard:  mech-comm.exe --fake

Manual setup (optional):
  Copy config.example.yaml to config.yaml and edit model paths, or use
  the in-app Advanced Settings. Models live under ./models/.

STT engines (stt.engine in config.yaml):
  vosk   — default; https://alphacephei.com/vosk/models
  sherpa — streaming ONNX (manual download); see docs/SHERPA_ONNX.md in the repository

LANGUAGES
---------
The app language switch (EN | RU in the side panel) controls the UI
texts, the spoken command language (profiles/*.en.json / *.ru.json),
and the suggested STT model. Voice commands: say "mute comms" /
"заглушить связь" to stop executing game commands.

COMMAND-LINE OPTIONS
--------------------
  --config <PATH>    Path to config file (default: config.yaml)
  --log-level <LVL>  Log level: trace, debug, info, warn, error
  --fake             Use fake adapters (no audio/VAD/STT/keyboard)

PROFILES
-------
Profiles ship under profiles/ in both languages (*.en.json / *.ru.json);
the app picks the variant matching the app language. At runtime the app
reads ./profiles/ relative to the process working directory — run
mech-comm from the folder that contains profiles/, or copy profiles/
next to the executable.

MODELS
------
Downloaded in-app to ./models/ (wizard or Advanced Settings), or manually:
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
