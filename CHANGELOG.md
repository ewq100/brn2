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

## 0.3.0 · 24 December 2026

- Launch at a question. Conversations stream through Codex or Kiro, can
  continue with the other client and reopen from local history. Use Ctrl+T
  for a fresh temporary conversation.
- **Access change.** Sending from the opening prompt lets the chosen
  client search and read the library, including PDF pages. Ctrl+O limits
  the scope before sending. The selected-note Ask and CLI `ask` retain
  their original limits.
- Inspect the source revisions an answer used. A chat never revises a
  note. Storage adds a conversations table on opening an existing library.
  Backups include saved chats. Older versions do not display them.
- **Keyboard change.** Letters now type in the prompt. Press Esc for the
  existing library and its shortcuts, then Q to return. Ctrl+C quits.
- Try `./demo` for the North Pier story or `./demo supplier` for the older
  supplier example. Both examples work from a checkout or a Mac package.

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
