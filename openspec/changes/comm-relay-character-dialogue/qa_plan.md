# QA Plan
P0 test final routing with gated spans, partial, profile handover, duplicate, preview and mute. Mock loopback tests cover token, status, revision, errors, timeout and no replay. Run workspace, mw5_integration_v3, frontend and excluded desktop builds on Linux. Smoke temporary CommRelay without paid calls.
P1 on Windows 11 x64 test ZIP upgrade, keyboard focus, RU/EN, scaling, vault denial, restart, invalid file, dock mute, offline recovery, headphones and speaker feedback. Verify no public question or playback claims.

## Verification evidence
Linux development host, CommRelay cebbb564d97ab7fa698a1cbf6770aaaf629a560d. Compiled the Go server from an archive of the commit with the local compiled admin assets. Isolated headless data and service credential directories. No changes to the CommRelay checkout.

- Paused fixture on 127.0.0.1:19876 with a temporary rotated key in COMM_RELAY_TEST_TOKEN. Enabled external access to jake with Джейк among its aliases and paused external admissions. The ignored paused_comm_relay_smoke test verified the live status, catalogue revision and rejected address.
- Ready fixture on 127.0.0.1:19877 with three dummy slots (external-dialogue, llm-api-key and tts-api-key) containing the test-only TOKEN constant from the Rust fixture. Point both providers to a loopback stub, save the endpoints and bind both provider slots to those endpoints. Use a valid local overlay asset, jake with voice fake, image test and alias Джейк. Only with this isolated fixture, set COMM_RELAY_LOCAL_FIXTURE=stub-providers and run `cargo test -p mech-comm-infrastructure local_comm_relay_acceptance -- --ignored`. Verified one accepted final, zero game actions, two local chat completion calls (prepared answer and moderation), then a local speech request returning silent WAV data.
- Browser smoke against built React assets with mock Tauri IPC in Chromium at 1080×720. Both locales passed enable, save, clear masked key input, view aliases, mute and Escape.
- Linux workspace tests used a temporary dynamically linked ONNX Runtime 1.24.4 because the bundled static build requires newer glibc symbols. Strict Clippy stops at existing Windows keyboard imports and dead code on Linux. No lint suppression added.
- Windows vault, SendInput, live microphone, speakers, real provider playback, OBS scene and packaged upgrade remain manual. No publishing or paid calls.
