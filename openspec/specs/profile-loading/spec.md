# profile-loading Specification

## Purpose

Let players switch command profiles with clear readiness feedback while preventing pending speech from executing against the wrong profile.

## Requirements
### Requirement: Ready means prepared
The app SHALL prepare profile data and analyzer index in a worker before activating the new profile. Snapshot polling SHALL remain responsive.
#### Scenario: Slow profile
- **WHEN** a profile is selected or reloaded
- **THEN** loading/preparing state SHALL be visible until activation completes
- **AND** another load or conflicting settings apply SHALL be rejected while preparation is pending
### Requirement: Safe command handover
The app SHALL suspend execution during preparation and SHALL discard queued and late speech results from the old session. The previous runtime SHALL remain available on failure.
#### Scenario: Delayed speech
- **WHEN** speech captured before or during preparation finishes after activation
- **THEN** no keyboard action SHALL execute from that speech
#### Scenario: Successful load
- **WHEN** all preparation succeeds
- **THEN** actions and index SHALL activate together and prior listening intent SHALL resume unless the user stopped it
#### Scenario: Failure
- **WHEN** loading or preparation fails
- **THEN** an error with retry/details SHALL appear and the previous profile SHALL remain selected
### Requirement: Consistent feedback
Startup, reload, profile selection and command-language changes SHALL use the same lifecycle. RU/EN feedback SHALL have indeterminate progress, accessible status, reduced motion and no forced focus move.
#### Scenario: Quick load
- **WHEN** loading completes within 200 milliseconds
- **THEN** the inline progress card SHOULD avoid flashing while controls still prevent duplicate operations immediately
