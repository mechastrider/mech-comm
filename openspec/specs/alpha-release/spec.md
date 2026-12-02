# alpha-release Specification

## Purpose

Provide safe voice-command previews during setup, preserve working speech models when downloads fail, and identify the tested Windows preview package.

## Requirements

### Requirement: Preview recognized commands during setup
The application SHALL report recognized commands in the first-run wizard while suppressing keyboard and system actions.

#### Scenario: Microphone and voice checks
- **WHEN** a tester speaks a recognized command during either check
- **THEN** the wizard can display the match and neither keyboard nor system actions execute

#### Scenario: Wizard closes
- **WHEN** the tester finishes or dismisses the wizard
- **THEN** pending wizard speech is discarded and subsequent listening respects the user's mute setting

### Requirement: Preserve working models
The application SHALL preserve the installed model when a replacement fails or extraction is cancelled.

#### Scenario: Interrupted installation
- **WHEN** a reinstall is cancelled during unpacking or activation fails
- **THEN** the previous model remains available at its original path

### Requirement: Link the release candidate
Windows CI SHALL link the production Sherpa executable for desktop pull requests using the SDK version corresponding to the locked dependency.

#### Scenario: Candidate assembly
- **WHEN** a maintainer builds the alpha.2 portable archive
- **THEN** its executable, runtime DLLs and versioned instructions ship together
