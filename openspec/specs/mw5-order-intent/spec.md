# mw5-order-intent Specification

## Purpose
Preserve the intended recipient and action of Russian MW5 orders when phonetic matching returns a partial command.

## Requirements

### Requirement: Preserve Russian MW5 order intent
The analyzer SHALL reject substitutions of the reinforcement address or the engage-at-will directive and distinguish recall from call.

#### Scenario: Unsupported reinforcement order
- **WHEN** the player says «второй ленс вступай в бой»
- **THEN** no keys are sent

#### Scenario: Limited search window
- **WHEN** «альфа браво атакуй по готовности» exceeds the search window
- **THEN** ordinary attack keys are never sent

#### Scenario: Recall
- **WHEN** the player says «отзываю истребитель»
- **THEN** recall_aircraft is selected

#### Scenario: Conversational speech
- **WHEN** the text is «а у меня получилось» or «это это такой»
- **THEN** no order is executed
