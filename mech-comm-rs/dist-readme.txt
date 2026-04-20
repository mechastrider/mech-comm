Mech-Comm — Voice-Controlled Game Input
========================================

QUICK START
-----------

1. Copy config.example.yaml to config.yaml and edit paths.
2. Download a Vosk model (e.g. vosk-model-small-ru-0.22) and extract to ./models/.
3. Download silero_vad.onnx and place at ./models/silero_vad.onnx.
4. Run:  mech-comm.exe
5. (Optional) Use --fake flag to test UI without audio/STT:  mech-comm.exe --fake

COMMAND-LINE OPTIONS
---------------------
  --config <PATH>    Path to config file (default: config.yaml)
  --log-level <LVL>  Log level: trace, debug, info, warn, error
  --fake             Use fake adapters (no audio/VAD/STT/keyboard)

PRESETS
-------
The workspace ships example presets under mech-comm-rs/presets/ (copied from the Python prototype).
At runtime the app reads ./presets/ relative to the process current directory — run mech-comm from
inside the mech-comm-rs folder, or copy that presets folder next to the executable.
You can add your own *.json files there; see those examples for the expected format.

MODELS
------
- Vosk STT model:  https://alphacephei.com/vosk/models
- Silero VAD:      https://github.com/snakers4/silero-vad

LICENSE
-------
MIT License. See LICENSE file.
