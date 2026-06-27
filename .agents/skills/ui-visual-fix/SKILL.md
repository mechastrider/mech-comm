---
name: ui-visual-fix
description: Iteratively fix the React/CSS desktop UI to match the cockpit mockup using screenshot diffs
trigger: when the rendered Tauri/React UI drifts from the reference mockup or a visual diff artifact appears
---

# UI Visual Fix Skill (React + CSS)

## Purpose
Use this skill to iteratively reduce visual mismatch between the rendered
desktop UI (Tauri v2 + React/Vite in `crates/presentation_tauri/ui/`) and the
reference design. The reference is the static HTML mockup
`docs/ui-mockups/variant1-retro-cockpit.html`; the live styling was ported
1:1 from it into `crates/presentation_tauri/ui/src/cockpit.css` (same palette,
same hex, same Top / Side / Central layout). You converge by editing
`cockpit.css` and the component JSX in
`crates/presentation_tauri/ui/src/components/` — never by redesigning.

## Reference And Source Of Truth
- Reference (what the UI *should* look like):
  `docs/ui-mockups/variant1-retro-cockpit.html` and screenshots derived from it.
- Styling under change: `crates/presentation_tauri/ui/src/cockpit.css`.
- Components (markup / class wiring): `crates/presentation_tauri/ui/src/components/`
  (e.g. `EventLog.tsx`, `SidePanel.tsx`, `TopControls.tsx`, `Section.tsx`,
  `Gauge.tsx`, `StatusBar.tsx`, `Lamp.tsx`).

## Screenshot Artifacts Directory
Store all transient visual artifacts in:

`docs/ui-mockups/screenshots/`

This directory holds comparison assets only (app captures, mockup captures,
side-by-side files). It is created on first capture.

## Expected Inputs
1. The reference mockup (`variant1-retro-cockpit.html`) or a render of it.
2. A fresh screenshot of the running app (see capture workflow below).
3. Optional diff metadata, e.g.:

```json
{
  "diff_percent": 3.14,
  "regions": [
    { "x": 120, "y": 40, "w": 180, "h": 28, "type": "alignment" }
  ]
}
```

4. Optional diff image (mismatch-highlighted).

## Hard Constraints
1. Do not redesign the UI; match the mockup, do not reinvent it.
2. Do not touch unrelated code or app/state logic.
3. Do not introduce new components or classes unless diff evidence requires it.
4. Change only the elements the diff points at.
5. Keep fixes minimal, local, and reversible.
6. Preserve the mockup palette: prefer the existing CSS variables in `:root`
   (`--amber`, `--surface`, `--border-color`, ...) over new hardcoded colors.

## Where To Make Changes
Most parity fixes are CSS in `cockpit.css`. Common knobs by area:

- Bezel / frame: `.bezel` (border, margin, corner screws via `::before/::after`).
- Physical buttons: `.btn-physical` (and `.btn-start`, `.btn-stop`, `.btn-amber`,
  padding / `min-width` / border bevel colors).
- Indicator lights: `.indicator .light`, `.light-green/.light-yellow/.light-red/.light-off`
  (size, glow `box-shadow`, radial-gradient).
- Top bar / brand: `.top-bar`, `.brand-lockup`, `.channel-gate`.
- Central console: `.console-panel`, `.console-header`, `.console-body`
  (scanline background, line-height, scrollbar) and the log line color classes
  `.log-line`, `.log-error`, `.log-cmd`, `.log-partial`, `.log-event`, `.log-stt`,
  `.log-blocked`.
- Side panel: `.side-panel-shell`, `.collapse-strip`, `.panel-heading`,
  `.section` / `.section-header` / `.section-body`, `.selector`, `.slider-row`.
- Gauges: `.gauge`, `.gauge .g-bar`, `.gauge .g-fill`, `.gauge .g-val`.
- Status bar: `.status-bar`, `.status-bar .tag`.

Edit JSX in `components/` only when the markup or className is wrong (missing
wrapper, wrong class applied), not for pure styling.

## Working Procedure
1. Capture a fresh app screenshot and open the mockup side by side.
2. Map each mismatch to a concrete class in `cockpit.css` (or a component).
3. Classify the issue: spacing, alignment, size, color/contrast, border bevel,
   wrapping, clipping, overlap.
4. Apply one small fix per iteration (one class/variable at a time).
5. Re-capture and re-compare; check that neighboring layout did not shift.
6. Stop when the diff meaningfully decreases or the root cause is unclear.

## Screenshot Capture Workflow

### Windows (preferred)
From the repository root:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1
```

The script builds the frontend (`npm --prefix crates/presentation_tauri/ui run build`),
builds the **release** binary (`cargo build --release --manifest-path crates/bootstrap/Cargo.toml`),
runs it with `--fake` (noop adapters, no models/mic), captures the real window
with DPI-aware bounds, and saves:

`docs/ui-mockups/screenshots/app-real-window-fake-dpi-fixed.png`

Useful options:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1 -SkipBuild
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/capture_ui_screenshot.ps1 -OutputPath docs/ui-mockups/screenshots/app-custom.png
```

If the script fails in sandbox with `CopyFromScreen` / `The handle is invalid`,
rerun the same script with escalated permissions. Do not replace it with an ad
hoc capture unless the script itself is broken.

### Linux (headless)
There is no capture script for Linux; drive it manually under a virtual display.

- Release path (embeds `ui/dist`, no Vite server needed): build the frontend
  then run the release binary under Xvfb and grab the window, e.g.
  `Xvfb :99 & DISPLAY=:99 ...` then `scrot` / `import` (ImageMagick), or use
  Playwright to screenshot the rendered DOM against the mockup.
- Debug path: a debug build does **not** embed `ui/dist`, so first start the
  Vite dev server in parallel:
  `npm --prefix crates/presentation_tauri/ui run dev` (serves localhost:5173),
  then run the debug binary against it.

Save Linux captures into `docs/ui-mockups/screenshots/` with stable names so
manual review and tooling stay consistent.

### Mockup reference capture
Render `docs/ui-mockups/variant1-retro-cockpit.html` (open in a browser or
Playwright) to produce the reference image, and store it alongside the app
capture for side-by-side comparison.

Important:
- Keep file names stable across iterations.
- Match the capture viewport/window size to the mockup before judging the diff.

## Allowed Changes
- CSS spacing/sizing: `padding`, `margin`, `gap`, `min-width`, `height`, `flex`.
- Alignment: `display:flex` direction, `align-items`, `justify-content`.
- Color parity via existing `:root` variables; border bevel colors.
- Text behavior: `white-space`, `word-break`, `letter-spacing`, `font-size`.
- Targeted className fixes in `components/` JSX.

## Forbidden Changes
- App logic, state flow, Tauri commands, or `api` wiring.
- Broad refactors unrelated to the visual issue.
- New hardcoded colors that diverge from the mockup palette.
- Random style edits without diff-based justification.
- Large rewrites chasing pixel perfection in one pass.

## CSS-Specific Notes
- Layout is flexbox; a change to one container can cascade to siblings — prefer
  local container fixes over edits to `body`/`:root`/`.bezel`.
- The console uses a scanline `background-image` and a custom `-webkit-scrollbar`;
  account for these when comparing console contrast.
- Validate that one fix does not introduce a new regression elsewhere.

## Stop Conditions
Stop and ask for guidance if:
- the diff does not improve after 2 focused iterations;
- multiple regions require conflicting layout behavior;
- the reference intent is ambiguous.

## Output Format
Return:
1. The touched CSS / JSX snippets only.
2. A short rationale:
   - what was mismatched,
   - what changed,
   - why this should reduce the diff.

## Success Criteria
- The diff decreases consistently across iterations.
- No new obvious regressions.
- The visual result is close to `variant1-retro-cockpit.html` within project tolerance.
