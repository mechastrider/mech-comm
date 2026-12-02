# game-profile-aliases Specification

## Purpose

Provide short localized voice commands for MW5 campaign companions and Coyote aircraft while retaining universal slot addressing.

## Requirements

### Requirement: Campaign aliases supplement universal addresses
Clans profiles SHALL retain first through fourth and alpha through delta addresses in RU/EN and add the agreed short campaign names. Smoke Jaguar SHALL omit Alexander because his slot changes. Ghost Bear SHALL be bundled in both languages.

#### Scenario: Short name executes an order
- **WHEN** recognized text addresses a configured companion by name and requests attack
- **THEN** analysis and execution gating SHALL produce the same selection and attack keys as the corresponding universal address

#### Scenario: Names are scoped to the selected campaign
- **WHEN** a name from another campaign is not recognized as an address
- **THEN** no companion selection key SHALL be executed for that name

### Requirement: Coyote aircraft calls
The modded profiles SHALL support calls to Interceptor, Multi-Role and Striker on Numpad3, Numpad2 and Numpad1 respectively. RU SHALL include истребитель/перехватчик, универсал/мульти/многоцелевой and штурмовик/страйкер/бомбардировщик/бомбер. Existing commands SHALL remain compatible.

#### Scenario: Aircraft recall
- **WHEN** recognized text requests recall of all aircraft or uses an existing aircraft-specific recall phrase
- **THEN** the profile SHALL tap Numpad3 once using the shared aircraft recall command

#### Scenario: Multi-Role call
- **WHEN** recognized text is «вызвать универсал» in the RU modded profile
- **THEN** analysis and execution gating SHALL result in exactly one Numpad2 tap

#### Scenario: Striker call
- **WHEN** recognized text is «вызвать штурмовик» in the RU modded profile
- **THEN** analysis and execution gating SHALL result in exactly one Numpad1 tap

### Requirement: Bounded duplication in the command index
The analyzer SHALL share repeated phrase fragments and action layouts and stream expanded candidates into its index. This optimization SHALL preserve candidate ordering, scoring, universal addresses, aliases, and the supported number of subjects.

#### Scenario: Expanded campaign roster
- **WHEN** a campaign profile contains multiple names per slot
- **THEN** all previously supported combinations SHALL remain available without retaining a second complete expansion list
- **AND** gated text-to-key regression tests SHALL preserve command results
