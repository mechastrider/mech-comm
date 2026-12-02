# Design

## Context

Existing subjectDirective profiles already map aliases to fixed keys. RU/EN files share command IDs; bootstrap lists bundled resources explicitly.

## Goals / Non-Goals

Goals: implement the approved alias table using existing profile mechanisms, document roster assumptions and validate gated execution.
Non-goals: campaign detection, analyzer scoring changes, new UI, dependencies, STT models or real game automation.

## Decisions

- Extend phrase_variations, retaining IDs and old aliases instead of migrating user settings.
- Clone the generic Clans command set for Ghost Bear before adding campaign-specific names; do not inherit Smoke Jaguar names.
- Smoke Jaguar slots: Mia/Amelia/Samantha, Ezra/Lance, Liam/Yuichi, Naomi/Nasir. Alexander is omitted rather than ambiguously assigned.
- Use recorded keyboard taps through ExecuteCommandUseCase and the production execution gate; microphone/model tests are separate.
- The user authorized implementation and PR creation after reviewing the alias table; planning does not introduce a second approval gate.

- Stream index expansion and intern repeated phrase fragments and action layouts. Retain all candidates, traversal order, tie breakers and gate behavior; materialize full phrases only for shortlisted candidates. The user approved this necessary optimization after profile loading exceeded 3.7 GiB peak RSS.

## Risks / Trade-offs

- Short names can collide phonetically → test every added alias and representative multi-subject commands.
- Fixed slots cannot track player rearrangement or Alexander → document universal-address fallback.
- Coyote keys are user-supplied and not verified in-game → document mappings and keep actions editable. The user confirmed Numpad3 for both Interceptor calls and fleet-wide recall and Ghost Bear F2–F5 order Samuel/Tara/Rik/Jonathan, with in-game testing before release.

## Migration Plan

Ship updated defaults and both new resource files. No JSON schema migration. Existing user overrides remain governed by the repository's normal merge behavior. Roll back the profile/resource commit if necessary.
