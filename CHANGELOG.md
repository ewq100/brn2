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

## Unreleased · 0.7.0-dev

- An email correction stays visible after editing or restoring an article
  and when keeping a Library answer written before the correction arrived.

- **Other draft** brings back an unanswered question if you started
  typing a follow-up while the client was working. Each keeps its quote.

- Edited articles flag missing citations and references outside their saved
  evidence, even if a reviewer misses the problem. Open **Sources** to see
  the affected references.

- A task can no longer cite a summary of itself as proof of delivery.
  An independent receipt that links to the task still works.
- Find an old conversation using separate clues from a question and its
  answer. Click **All words** in **Resume** or **Recall**.
- Chat search uses a small date index to avoid sorting entire transcripts.
  Large search results and histories use less memory in the CLI. Closing
  a pipe early no longer ends with a panic.
- Inbox scans compare file contents to the last import without loading
  the whole note and its evidence. Edits and restored versions stay put.
- **Recheck** still flags a changed original if the answer cites a stale
  summary and skips the correction. When an answer quotes an old version
  in a comparison, later changes to that note stay visible.
- New chat messages remember where a pasted-in quote from **Recall**
  starts, so **Save my words** leaves it out after you reopen the chat.
  Adding a quote replaces the previous intact quote.
- Fact checks report unread PDF text pages and missed scans. Writing
  details distinguish text read from page images inspected.
- **Find in notes** searches the chat’s scope locally. Click a preview
  to open the passage without sending, marking evidence or changing scope.
  **Quote passage** puts the selected excerpt and version into the draft.
- Type or paste straight into an empty library. **Create note** opens a
  local review. Once saved, click a note name to read it and return to
  the question with your draft intact.
- **Save & pin** keeps a preference within reach for Library questions.
  **Browse** opens the notes, and **Library ▾** changes the question's scope.
  Selected-note answers now flag citations to unopened revisions just
  like conversations do.

- Edit at the selected search result and keep your place after saving.
  Windows line endings survive edits. Accents and combined characters
  work in long documents without scanning the entire file per keystroke.

- **Replies** follows email headers between saved messages, even after
  a subject change. Agents can check replies within the selected notes.
  Existing libraries index their saved email headers once on upgrade.
  New whole-library answers flag later replies to their evidence, even
  through summaries and chains of replies. You choose whether to recheck.
  Articles show later replies outside the original fact check. Inspect
  them and choose which ones to include in a proposed update.

- **Actions** stays visible in the library at 42 columns. Open it by
  mouse to reach writing, imports, settings and the conversation.

- Find a passage in History and follow it across versions. Scrolling
  through a long history entry or article proposal reuses the layout.

- Replace an article's sources from **Update article → Choose sources**.
  Review the evidence list, preview the article and apply the change.
  Undo restores the previous citations and dependencies together.

- Open **Setup** from your question. Check which clients and PDF tools
  BRN found, switch clients and pick an effort without sending your draft.
  Back up the library, recover to a separate folder and open the copy
  without leaving the session.

- Editing a passage preserves cited historical evidence for later reading
  and fact-checking. Applied suggestions also record the original BRN
  version and instruction ID when available.

- **Keep wording** lets you review a changed source and approve a citation
  update offline. The earlier wording and writing history remain available.
  Update and fact-check screens now show errors even after scrolling.

- **Edit** opens a note inside BRN. Keep your work with **Save copy**
  if a later change prevents saving. Press **E** for an external editor.
- **Save my words** keeps your own message as a note. **Save draft as
  a note** works before you send anything. Both work offline.
- Accented names work across Mac filenames, searches and clients that
  encode the same letters differently. Citations keep the saved name.
- **By date** finds the newest or oldest matching note, or the ones
  you saved on a particular day. A whole-library chat can do this too.
- **Past versions** finds old wording even when the current note no longer
  matches. Jump to the passage and compare with today. The search stays
  local and leaves the current note and agent access unchanged.

- Search by several clues at once. Try **All words** in the Library
  or pass several phrases to `brn2 search`. Agents can combine clues
  too, even when each clue alone matches hundreds of records.

- Database setup and upgrade now finish in one transaction. If indexing
  fails, reopen the unchanged library to retry. Long conversations load
  without keeping a second copy of their full JSON text.

- Click long citations across line breaks. When two quotes cite the same
  record, the clicked one can take you to its own passage.

- Detect circular evidence before spending a writing turn or saving a
  manual change. Ordinary links and earlier revisions stay available.

- **Review updates** lists notes with changed evidence in the order you
  can work on them. See which source needs review first, compare changes
  and reopen the list after each save. The CLI shows the same priority.

- Reload keeps the open note even if newer arrivals fill Recent or an
  edit removes a search match. Long results draw just the visible rows.

- **Include originals** in Check facts follows summaries to the exact
  records and pages they used. Inspect the longer list before sending.
  The command line offers the same check with `fact-check … --trace`.

- Compare versions directly from a citation, note or History. An intact
  comparison quoted in a question gives the agent the changed lines on
  read. Both endpoints open from the answer, even after a restart. Keep
  saves cited comparisons for article checks and future revisions.

- Corrections in a large library follow shared evidence once when building
  the attention list or starting a Library question. The CLI avoids extra
  copies of long notes and change lists.

- Long pasted drafts wrap only the lines near the cursor while typing.
  Filters and the Keep editor share the same line editing shortcuts.

- **Used by** follows a source through summaries to current articles and
  work. Find it in Catch up, press L on the source, or ask a Library question.
  **Links** also lists the recorded sources of a note, including those
  missing from its text.

- The first question opens without reading the full brief or newest note.
  Follow-ups keep the beginning and conclusion of an oversized reply.
  The full text stays available in saved conversations.

- Agents can jump to matching parts of long notes and emails. Writing
  details show the parts read. Skipped text parts flag a partial answer
  and prevent an article check from reporting a complete review.

- Long notes reuse their line positions when scrolling and searching.
  Next and Previous highlight the visible matches as you move.

- Selected questions and article work load the original text on demand.
  Larger chats start with a short index. A correction inside a project
  now points the agent to the updated record, even through a summary.

- Save a list of notes as a project from **Library ▾**. Resuming a chat
  keeps its original list even after you edit or forget a project.
  Small windows now get full-screen lists with clickable Back.

- Fact checks flag a historical result if the article or its evidence
  changed, including during review. Instruction IDs for kept answers stay
  the same across dates when the instructions are unchanged.

- Follow a citation to a matching quotation, search inside the source and
  compare its latest version. Back restores your reading position and draft.

- Keep a cited answer as a new article without a second agent call.
  Edit the wording first. The article tracks the sources you kept,
  who wrote the answer and the BRN version that produced it.

- Update an article from its own sources. The terminal shows the proposed
  changes and rechecks the article and its evidence on Apply. Existing
  article names in Write also get this preview. The CLI still saves directly.

- Resume finds words inside saved questions and answers. Open a match
  to check its sources or ask a follow-up. With a draft, Recall quotes
  a passage from the same scope without switching conversations. Long
  conversations reuse their on-screen layout while you type.
- Chat watches for corrections behind the selected or latest answer.
  Inspect its sources or draft a recheck, even after a restart.

- Sources compares corrections behind a summary. Browse evidence opens
  the recorded or newer version. Library questions can follow these
  corrections even after the owner has marked Catch up reviewed.
- Catch up keeps updates above new notes. Click a group count to jump
  there or use Find to look through names, titles and change previews.
- Search puts exact names first. Agents can continue past 40 results.
  Library questions keep a list of revisions in memory and load text
  when needed. A correction during a question cannot change its sources.
- The first open builds a local SQLite index for search and backlinks.
  It adds some disk space to the library and backups. Open existing
  libraries normally. All earlier revisions remain available.

## 0.6.0 · 24 December 2026

- **Catch up** opens beside the question prompt. Click it or press **F3**
  to see new saves, due follow-ups, changed evidence and affected notes.
  Inspect the exact change, read an intermediate save or ask about it.
  **Today** and **Yesterday** use the Mac’s local calendar.
- **Mark reviewed** records the list you opened. Newer changes remain
  for next time. **Undo review** restores the previous point. Opening
  a record, asking a question or quitting never marks the list.
- Library questions give Codex and Kiro a count and up to ten entries
  from the review list. Clients still read only current text. **Quote
  change** puts the old and new lines into an editable question for you
  to send. Selected-note chats have no library-wide review context.
- `brn2 changes` supports scripts. `sources` now returns `recorded_at`
  in UTC. History and Sources show local save times. Back up your
  library and open it normally. BRN starts a revision log and keeps
  review points in the same SQLite backup. It preserves earlier task
  timestamps and leaves unknown save times unknown.

## 0.5.0 · 24 December 2026

- **My work** shows what you owe, who owes the next step, follow-up
  dates and evidence to review. Click **Tasks** on a document to see
  related work. **F2** opens and closes the list over your draft.
- Ask Codex or Kiro to propose a task. Review the person, wording, date
  and document before saving. A suggestion can be accepted once.
  `apply ID TURN` now accepts a task as well as a passage edit.
- Record a completion with your own account, a receipt or both. Pin the
  version delivered. Changed evidence brings the task back for review.
  Compare versions, correct the record, reopen it or cancel the task.
- The Mac package includes double-click launchers for your personal
  library and a separate demo. Run `brn2 work` to list tasks from the CLI.
- Back up and reopen an existing library normally. BRN adds a
  `work_records` table and keeps earlier notes unchanged. Use 0.5.0 or
  later to edit tracked tasks. Older builds only understand their text.
  Library-scope chat now includes an outstanding count and up to 30 task
  keys and statuses. Restricted chats keep their selected scope.

## 0.4.0 · 24 December 2026

- Edit a passage without leaving the conversation. Start with **Ctrl+E**
  or **e** on an opened source. In the editor **Ctrl+R** prepares a rewrite
  request for you to send. Use **End** to reach the end of a chat line.
- Codex and Kiro can suggest one exact replacement. **Ctrl+Q** opens
  review. Refine the text or reason, then press **a** to apply. BRN checks
  the target and evidence again. **Ctrl+Z** previews a safe undo.
- Reopen the applied revision, inspect its writing details or resume a
  pending suggestion. The CLI adds `apply ID TURN`. Existing libraries
  gain a `document_edits` table automatically. Older builds can read the
  text but do not display the new edit history.
- Temporary conversations stay in memory. An explicit Apply in either
  mode saves a document revision. A temporary edit omits the chat,
  reasoning and list of opened sources from its record.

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
