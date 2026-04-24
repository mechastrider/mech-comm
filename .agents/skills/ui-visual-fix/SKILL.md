---
name: ui-visual-fix
description: Iteratively fix egui visuals using screenshot diff data
trigger: when UI snapshot tests fail or visual diff artifacts appear
---

# UI Visual Fix Skill (egui)

## Purpose
Use this skill to iteratively reduce visual mismatch between egui output and a reference image (usually from an HTML mockup).

## Screenshot Artifacts Directory
Store all local visual artifacts in:

`docs/ui-mockups/screenshots/`

This directory is for transient comparison assets (app captures, mockup captures, side-by-side files).

## Expected Inputs
1. Relevant Rust egui UI code.
2. Diff JSON:

```json
{
  "diff_percent": 3.14,
  "regions": [
    { "x": 120, "y": 40, "w": 180, "h": 28, "type": "alignment" }
  ]
}
```

3. Diff image (mismatch-highlighted).
4. Reference screenshot (optional but recommended).
5. Fresh app screenshot captured from the real window (not from synthetic snapshot test UI).

## Hard Constraints
1. Do not redesign the UI.
2. Do not touch unrelated code.
3. Do not introduce new widgets unless explicitly required by diff evidence.
4. Change only elements covered by diff regions.
5. Keep fixes minimal, local, and reversible.

## Working Procedure
1. Map each diff region to concrete egui code.
2. Classify the issue: spacing, alignment, size, wrapping, clipping, overlap.
3. Apply one small fix per iteration.
4. Re-check expected impact on neighboring layout.
5. Stop when diff meaningfully decreases or root cause is no longer clear.

## Screenshot Capture Workflow (Windows)
Use the repo script from the repository root before visual comparison:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1
```

The script builds `mech-comm-bootstrap`, runs `mech-comm-rs/target/debug/mech-comm.exe --fake`,
captures the real app window using DPI-aware bounds, and saves:

`docs/ui-mockups/screenshots/app-real-window-fake-dpi-fixed.png`

Useful options:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1 -SkipBuild
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1 -OutputPath docs/ui-mockups/screenshots/app-custom.png
```

If the script fails in sandbox with `CopyFromScreen` / `The handle is invalid`, rerun the same
script with escalated permissions. Do not replace it with an ad hoc capture implementation unless
the script itself is broken.

Optional side-by-side helper image:

`docs/ui-mockups/screenshots/compare-mockup-vs-real-app-dpi-fixed.png`

Important:
- Do not use `mech-comm-rs/tests/ui_snapshot.rs` output as the app screenshot for UI parity.
- If first-run wizard appears in fake mode, rerun the capture script without `-SkipBuild`.
- Keep file names stable across iterations so tooling and manual review stay consistent.

## Allowed Changes
- `ui.add_space`, `item_spacing`, margins, padding.
- `ui.horizontal`/`ui.vertical`/layout alignment tweaks.
- Widget sizing (`min_size`, `max_size`, fixed width/height).
- Text wrapping and truncation behavior.

## Forbidden Changes
- Business logic or state-flow changes.
- Broad refactors unrelated to the visual issue.
- Random style edits without diff-based justification.
- Large rewrites to chase pixel perfection in one pass.

## Egui-Specific Notes
- egui is immediate-mode; small layout changes can cascade.
- Prefer local container fixes over global style shifts.
- Validate that one fix does not create new regressions.

## Stop Conditions
Stop and ask for guidance if:
- diff does not improve after 2 focused iterations;
- multiple regions require conflicting layout behavior;
- the reference intent is ambiguous.

## Output Format
Return:
1. Updated Rust snippets (only touched areas).
2. Short rationale:
   - what was mismatched,
   - what changed,
   - why this should reduce diff.

## Success Criteria
- Diff decreases consistently across iterations.
- No new obvious regressions are introduced.
- Visual result is close to reference within project tolerance.
