# Release history

BRN 2 is the product name. The app uses three numbers, MAJOR.MINOR.PATCH.
While the product is experimental, use 0.MINOR.0 for a feature release and
increment PATCH for fixes. Call out any incompatible changes and give
upgrade steps. Reserve 1.0.0 for the first stable interface.

Set the version in [Cargo.toml](Cargo.toml) and update Cargo.lock with it.
The CLI, doctor, article writing records and packages use that version.
Run the release checks, record the changes here and tag the tested commit
as `vMAJOR.MINOR.PATCH`. Keep published tags fixed. During development
include the build revision from **Setup** or `brn2 doctor` in bug reports.

## Unreleased · 0.7.0-dev

Try **Save & pin** for something you want BRN to remember and **Keep**
for an answer worth turning into an article. Both work offline.
[Getting started](GETTING_STARTED.md) walks through the Mac package.

### Upgrade

Back up your library, quit BRN and open it with the new build. The first
open builds local indexes for search, backlinks and email headers. Allow
extra time and disk space on that first run. The indexes also increase
backup size. Existing notes and their earlier versions stay in place.
If indexing fails, BRN rolls back the upgrade so you can retry.

### Terminal

- Watch the client open notes and draft an answer. Codex can also show
  a public summary. BRN saves only the finished answer in chat history.
- Use **Tab** to move between **Title** and **Body**. Saving a new note
  or keeping an answer opens it in Library. Click **Ask** to resume your draft.
- **Ask**, **Catch up**, **My work** and **Library** share a navigation
  row. **More** (Ctrl+P) searches the commands for the current view.
- **Tab** and **Shift+Tab** move between composer controls. Choose an
  agent by name. In Library prompts, **F1** opens the same picker.
- At 120 columns, open a citation, comparison or edit suggestion beside
  its answer. Use **Sources** and **Copy** on an individual reply.
- **F4** now finds a change in Catch up. Click **Mark reviewed** or
  press **F11** on the New list to advance the review point.

### Personal memory

- The optional [linked evidence experiment](tests/eval/EXPLORE.md) opens a
  subject, connecting records and possible corrections in one bounded call.
  It stays off by default pending a live comparison.
- Saved Library chats can remember one short statement in your own
  words during the answer. Open **Remembered** to inspect the revision.
  Use **More → Memories** or `brn2 memory` to review and withdraw facts.
  A temporary or restricted chat creates no automatic memories.
- Forget keeps the history on your Mac and excludes withdrawn revisions,
  dependent summaries and their originating turns from future agent context.
- Chat and Ask can open short, relevant notes directly from SQLite before
  the client starts. Follow-ups recheck current sources and linked replies.
  [Automatic context](README.md#evidence-access) uses the selected scope,
  appears in Sources and adds at most 2 KiB without another model call.
- The [six-month evaluation](tests/eval/months/README.md) now schedules
  250 turns per client. It checks memory across 200 questions, grades 30
  article tasks and adds 20 reads to test whether the guides help.
  See the [Astra results](tests/eval/months/README.md#astra-baseline).
- Paste into an empty library and click **Create note** to review and save
  locally. In a conversation, use **Save as note** before sending or
  **Save my words** afterward. BRN leaves an intact attached quote out
  of your own words, even after reopening the chat.
- Pin up to 12 notes, such as travel preferences. Library questions get
  their names. Manage the list through **More → Pinned notes**.
- **Library** opens your notes. **All notes ▾** changes scope or creates
  a project. Older chats keep their original note list when you edit
  or forget the project. **Find in notes** searches within the current
  scope without sending your question. **Quote passage** brings a line
  or excerpt and its version into your draft.
- Use **Chats** to search previous exchanges. **All words** can combine
  clues from the question and answer. With a draft, **Chats** inserts a
  quote from the same scope. You can remove it or replace it.
- If a request fails or stops while you're typing a follow-up, click
  **Other draft** to switch between the two without sending.

### Finding a correction

- Search ranks exact names first. Try **All words**, **By date** or
  **Past versions**. Accented names match across Mac text encodings.
  Search within History, then follow a passage through earlier versions.
- **Catch up** puts updates ahead of new captures. Click group counts
  to jump there or **Find** to filter titles, names and previews.
  **Used by** follows evidence through summaries to current articles and
  tasks. **Links** includes saved sources even without a link in the text.
- **Replies** follows saved email headers across subject changes and
  acknowledgements. Articles and new Library chats flag later replies
  to their evidence, including evidence behind a summary. A wording
  edit, a restore or keeping an older Library answer preserves that notice.
- Click a citation to open the recorded version. BRN can highlight a
  matching quotation, including when several quotes cite the same note.
  Compare versions and quote the changed lines in a question. Back
  restores the reading position and draft.
- **Recheck** prepares a follow-up when evidence behind the current
  answer changes. **Review updates** lists affected notes in the order
  you can work through them. Marking Catch up reviewed leaves those
  warnings in place.

### Writing and checking articles

- Codex defaults to Astra 6.3 Low. Saved choices stay in effect.
- An agent must open every selected source before reporting an article
  unchanged. Returning the same article after checking an extra source
  keeps the original revision and its evidence.
- **Writing details** includes the Git revision when available, so
  you can distinguish development builds with the same version.

- **Keep** saves a cited answer as an editable article without another
  agent call. It records the sources you kept, inspected pages, any
  cited comparison, the model, BRN version and instruction ID when known.
- **Update article** starts with the saved sources. **Choose sources**
  lets you add a correction or replace a source. The terminal previews
  the change and rechecks revisions on **Apply**. **Undo** restores the
  earlier wording and evidence. The CLI still saves directly.
- After comparing a changed text source, **Keep wording** can update
  citations offline. **Check citations** flags references an edit broke.
  **Sources** explains the problem and shows changes behind summaries.
- **Check facts → Include originals** follows summaries to the records
  behind them. Missing text parts, PDF pages or required scans prevent
  a complete review. Newer evidence marks the result as historical.
  A completed check can still miss a factual mistake.
- BRN rejects circular evidence, including a task citing its own summary
  as proof of delivery. Ordinary links remain available.

### Everyday use

- **Edit** opens at a selected search match. **Save copy** preserves
  your work after a conflicting edit. **E** opens an external editor.
  Accents and Windows line endings survive edits.
- **More** stays visible in narrow windows. **Setup** checks clients
  and PDF tools, changes models and effort, and lets you back up, recover
  to a separate folder and open the copy without leaving BRN.
- Launching, browsing long chats, editing large notes and reviewing busy
  task lists do less work. Inbox scans skip unchanged captures without
  loading the whole note. Reloading or editing keeps the selected record
  in view even after a burst of new arrivals.
- Agent questions freeze the available revisions and read text on demand.
  Agents can combine search clues, go past 40 results and jump to matching
  parts of long notes and emails. Follow-ups include the beginning and
  conclusion of very long answers. Saved conversations retain the full text.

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
