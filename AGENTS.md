# Project instructions

- Keep `core` independent from the Windows API. Put event and permission handling in the listener. Keep render code free of card queue and settings state.
- Never persist notification content or invoke the original toast's undocumented activation payload. Use synthetic notifications in examples, screenshots and test artifacts.
- Keep all card windows non-activating. Release render resources and close the settings window when they no longer have work.
- Validate changes with `scripts/check.ps1`. Use `docs/verification.md` for Windows-specific interactions and permission checks.
- Commit each completed, verified change locally. Push only when explicitly requested.
