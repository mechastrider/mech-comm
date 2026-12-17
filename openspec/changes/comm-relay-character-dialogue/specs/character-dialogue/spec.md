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

### Requirement: Configurable name matching
The client SHALL match only complete leading alias words, prefer the longest eligible alias and prefer exact matches at equal length. Strict mode SHALL require case-insensitive exact tokens. Balanced (default) and soft SHALL allow unique phonetic equivalents, including paired Russian final consonants. The activation phrase MUST remain exact.
#### Scenario: Final devoicing
- **WHEN** the catalogue contains Фахад and the final is «Связь, Фахат, Как дела?» in balanced mode
- **THEN** route to Фахад, show the recognized name locally and send only «Как дела?» as text
### Requirement: Conservative approximate matching
Balanced and soft SHALL require at least 90% / 80% similarity, lengths of at least five / four letters per approximate word and a margin of at least ten / eight percentage points over a different character at the same prefix length.
#### Scenario: Similar candidates
- **WHEN** phonetic or approximate matches cannot distinguish two characters
- **THEN** reject locally without delivery or keyboard fallback
#### Scenario: Exact name
- **WHEN** Денис and Дениз are separate characters and the final starts with Денис
- **THEN** choose Денис despite phonetic equivalence
