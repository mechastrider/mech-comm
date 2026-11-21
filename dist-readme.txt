Mech-Comm 0.1.0-alpha.2 — Public Preview
==========================================

SUPPORTED PREVIEW CONFIGURATION
-------------------------------

- Windows 11 x64
- Portable ZIP (no installer or updater)
- Sherpa STT with Silero VAD
- English and Russian UI/command profiles

This build is not code-signed. Windows SmartScreen may show a warning. Verify
the ZIP against SHA256SUMS on the release page before running it.

QUICK START
-----------

1. Extract the entire ZIP to a writable folder. Paths with spaces and Unicode
   characters are supported.
2. Run mech-comm.exe.
3. Complete the setup wizard: language, Sherpa and VAD downloads, game profile,
   microphone, and voice check.
4. Keep the profiles/ and models/ folders next to mech-comm.exe.

The app uses its executable folder for portable data when profiles/ is present.
config.yaml is created there on first save. In-app model downloads are verified
against pinned SHA-256 checksums before installation.

COMMAND-LINE OPTIONS
--------------------

  --config <PATH>    Config file. A relative explicit path is resolved from the
                     directory where the app was launched.
  --log-level <LVL>  trace, debug, info, warn, or error
  --fake             UI with fake audio/VAD/STT/keyboard adapters
  --help             Show complete CLI help
  --version          Show the application version

KNOWN LIMITATIONS
-----------------

- Windows 10 is not part of the tested preview matrix.
- Vosk and Whisper are experimental developer features, not supported preview
  backends.
- There is no automatic updater, installer, or code signing yet.
- Real keyboard output is Windows-only and should first be tested in a safe
  target window.

- In Wolves of Tukayyid, an unfamiliar pilot name can match a whole-star order.
  Check commands in a safe window before playing.

PROFILES AND LANGUAGE
---------------------

Profiles ship under profiles/ in English and Russian. The EN | RU switch controls
the UI language, command profile variant, and suggested Sherpa model.

Voice commands "mute comms" / "заглушить связь" stop execution of game commands.

LOGS, DIAGNOSTICS, AND PRIVACY
------------------------------

Runtime logs are written under var/log/. The app sends no telemetry.

Developer diagnostics are local and opt-in through config.yaml. They can include
recognized text and, when enabled, WAV voice segments. Review and redact these
files before attaching them to a public GitHub issue.

REPORTING A BUG
---------------

Use the Preview bug report template in the public source repository. Include:

- output of mech-comm.exe --version;
- Windows build, CPU, and microphone;
- ZIP SHA-256 and reproduction steps;
- redacted logs or diagnostics when useful.

SOURCE AND LICENSE
------------------

SOURCE.txt identifies the immutable public source tag and commit corresponding
to this binary.

Mech-Comm is free software licensed under GNU GPL-3.0-or-later. See LICENSE for
the complete license text. The program is provided WITHOUT ANY WARRANTY.
