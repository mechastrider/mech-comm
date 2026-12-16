## ADDED Requirements
### Requirement: Exclusive routing
The client SHALL default off, reserve explicit keyword finals while enabled even offline and otherwise match only in name mode using longest unique case-insensitive whole-word voice aliases. It SHALL preserve the remaining question and reject empty or ambiguous addresses.
#### Scenario: Explicit order
- **WHEN** a final starts with Связь followed by a game order
- **THEN** no keys fire, even with no recipient or server
#### Scenario: Name conflict
- **WHEN** a name-prefixed utterance matches the gated active profile
- **THEN** game wins only if recognized spans cover all words including the name or all words after it, with every command at or above both 0.85 and the profile threshold
#### Scenario: Unsafe delivery
- **WHEN** preview, pause, duplicate utterance, stale session or profile switch applies
- **THEN** no new request is sent
### Requirement: Local admission
The client MUST authenticate loopback HTTP without redirects, verify v1 comm-relay character_dialogue and refresh aliases on revision inequality and character_unavailable.
#### Scenario: Uncertain timeout
- **WHEN** admission times out
- **THEN** retry the same UUID and payload at most once while current
#### Scenario: Offline or rejected
- **WHEN** the server rejects an address or goes offline
- **THEN** display the reason and available wait without replay on recovery
### Requirement: Operator control
The UI SHALL separate server reachability, AI readiness and admission in RU and EN, keep secrets out of reports and exports, and support keyboard operation.
#### Scenario: Operator mutes dialogue
- **WHEN** the dock pauses delivery
- **THEN** game control continues and public overlays receive no questions
#### Scenario: Accepted
- **WHEN** HTTP 202 confirms admission
- **THEN** report queued without inferring playback
