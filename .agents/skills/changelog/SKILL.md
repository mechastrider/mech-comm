---
name: changelog
description: Maintain the Russian Mech-Comm CHANGELOG.md for player-visible changes, release preparation, and GitHub release notes.
---

# Mech-Comm changelog

Update `## [Unreleased]` in the same PR as a change a player or OBS operator will notice. Describe what they can say, see, configure, or do after updating. Include migration steps when needed. Skip refactors, CI, tests, and marketing-only edits.

Group concise Russian bullets under `### Добавлено`, `### Изменено`, `### Исправлено`, or another applicable Keep a Changelog category. Use only populated headings. Fold refinements to an unreleased feature into its existing bullet. Preserve dated version sections, including prerelease suffixes.

For a release, review the entries at the commit being packaged and check version and installation instructions. The Release workflow promotes those entries into a dated section on main after the Windows smoke checks and uses the same text for the draft. Follow `docs/PUBLIC_PREVIEW_RELEASE_CHECKLIST.md` before publication. Use `release-announce` for the separate social post.
