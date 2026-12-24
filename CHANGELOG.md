# Release history

BRN 2 is the product name. The app uses three numbers, MAJOR.MINOR.PATCH.
While the product is experimental, use 0.MINOR.0 for a feature release and
increment PATCH for fixes. Call out any incompatible changes and give
upgrade steps. Reserve 1.0.0 for the first stable interface.

Set the version in [Cargo.toml](Cargo.toml) and update Cargo.lock with it.
The CLI, doctor, article writing records and packages use that version.
Run the release checks, record the changes here and tag the tested commit
as `vMAJOR.MINOR.PATCH`. Keep published tags fixed. During development
include the commit from `git rev-parse --short HEAD` in bug reports.

## 0.2.0 · 24 December 2026

First numbered release after 0.2.0-rc.5. Existing libraries open in place.

- Drag to copy, right-click to paste in a field, position the cursor by
  clicking, or copy a complete answer as Markdown on macOS.
- See elapsed time and counts of opened notes and PDF pages. Stop, edit and
  retry a request without losing the text. Switch themes and use clickable
  prompt controls.
- Includes email and PDF capture, revision history, backups, scoped Codex
  and Kiro investigations, model settings, cited articles, writing details
  and independent fact checks from the earlier candidates.
