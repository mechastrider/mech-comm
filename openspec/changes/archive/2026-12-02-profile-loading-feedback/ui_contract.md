## States and transitions
Rust snapshot exposes idle/loading/preparing/ready/error, request identity, target title and error. Inline amber card in profile section appears after 200 ms, with named indeterminate progress; long-wait hint after eight seconds. Ready becomes green briefly. Error persists with retry and native details. Top Start control shows preparation; Stop remains usable for cancelling auto-resume. Voice mute remains user-controlled. Wizard completion requires actual profile readiness.
## Accessibility and localization
RU/EN strings, role=status, named progress, keyboard retry/details, reduced-motion CSS, no focus stealing. No percentages or countdown. Existing cockpit tokens.
