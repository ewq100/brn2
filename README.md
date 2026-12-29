# BRN 2

A personal terminal workspace. Ask a question, follow up, open the exact
records behind an answer and return to what you were typing. Capture notes,
email and PDFs, [catch up on changes](#catch-up), write cited articles and
[track what you owe or who owes you a reply](#track-work-and-delivery).
Each installation keeps its own [SQLite library](PLAN.md#3-storage-decision).
The separate Mac app remains parked.

Run `brn2 --version` for the version or `brn2 doctor` for the build revision.
See the [release history](CHANGELOG.md)
for changes and the corresponding Git tags.

## Start on macOS

In the Mac package, double-click **Try BRN 2 0.7.0-dev.command** for the
fictional demo, or **Open BRN 2.command** for your library. The package
has an ad hoc signature and macOS may block a downloaded copy.

See the [first-run guide](GETTING_STARTED.md) for a complete example and
backup instructions. From source, install Rustup and the Xcode command line
tools. For PDFs, [install Poppler](GETTING_STARTED.md#install). Run these
commands in the checkout.

```sh
./install
export PATH="$HOME/.local/bin:$PATH"
brn2 doctor
brn2
```

The first interactive launch creates a private library in
`~/Library/Application Support/BRN2` and watches its `Inbox` while open.
For scripting, `brn2 init` does the same setup without opening Terminal.
Use `brn2 --data-dir DIR init` to choose another folder, then pass that
prefix to every command for the separate library. A read in a missing
workspace reports an error. `brn2 --help` lists the commands.

For an empty library, type or paste a first note directly into the box.
Click **Create note**. Check the title suggested from the first line or
type a different one. Click **Save**, then type a question in Ask.

Capture, search, backup and local viewing need no provider account.
Check [what the agent can see](#agent-access) before asking about real data.
Use synthetic records for tests. The [evaluation results](tests/eval/RESULTS.md)
describe the measured limits of both clients.

## Try the full-screen terminal

Run `./demo` for a disposable [North Pier Cinema](examples/north-pier)
library. The launcher prints a reopen command when you quit. No subscription
is used until you send a request. From your own library, run `brn2`.

### Ask and follow up

Start typing immediately or paste a draft. **What changed since I last
checked?** opens [Catch up](#catch-up) locally. The other suggestions
fill the prompt. **Enter** sends your draft to the displayed client. By default the client
can **search and read all current notes and inspect PDF pages** in this
library. **Ctrl+O** narrows the scope to a project, a note or the notes you marked.
A change of scope starts a fresh conversation. The typed draft stays visible.

Click a tab or press **Ctrl+P** and then **1** for Ask, **2** for Catch up,
**3** for My work or **4** for Library. You can also type an action in
that menu. **F4** searches notes in Ask, changes in Catch up and tasks in My work.
Choose **Ctrl+P → Clear draft** to remove all lines and any attached quote.
While the composer is empty, **Ctrl+P → Undo clear** restores the last cleared
draft in this chat. **Ctrl+U** only erases back to the start of the current line.

Ask and Catch up share a draft. The **▸** marks the focused list or editor.
In Catch up, **Enter** opens the selected change while browsing. Press
**Tab** to edit your question and **Shift+Tab** to browse again. Only the
editor or an explicit **Send** submits the question. In Library and My work,
click **Resume chat** to continue typing. **Esc** from Ask opens Library.
From the unfiltered Library list, **Esc** returns to the conversation after
any marks are cleared.

Try “What’s happening?”, “When is the last ferry at North Pier?”, “What was
it before?” and “Could we do 20:45?” Check that the calculation distinguishes
a one-minute margin from permission to move the screening. The saved
programme should still say 21:00. Click a complete citation, press **Esc**
to return, then type another question.

| In a conversation | Action |
| --- | --- |
| Enter / Ctrl+N | Send / insert a line break. A paste never sends. |
| Tab / Shift+Tab | Move between the draft, scope, agent, history mode, send button and visible quick actions. Enter selects. Esc returns to typing. |
| F1 | Open Setup. To switch between Codex and Kiro, click the agent below the draft. The next send includes recent chat context. |
| Ctrl+O | Choose Library, a project, a single note or the current marks. |
| Ctrl+P | Search **More** for commands in the current view. **?** also opens shortcuts in an empty composer. |
| Ctrl+E | Edit a document in this scope. Use End to reach the end of the question line. |
| Ctrl+Q | Review a suggested edit or task. Choose one if there are several. |
| F2 | Open My work. Press again to return to the same draft. |
| F3 | Open Catch up for the library. Press again to return to the same draft. |
| F4 | Find a passage in this chat’s notes. In a search result, return to the list. |
| F5 | Keep the latest or selected answer as a cited article. In Catch up F5 refreshes the list. |
| Ctrl+Z | Review undo of the last edit made in this conversation. |
| Ctrl+L | Show revisions opened across this conversation, newest turn first. Includes wrapped citations. |
| Ctrl+G / Ctrl+Y | Preview the last reply’s inspected images / copy its Markdown on Mac. |
| PgUp / PgDn / Ctrl+B | Scroll the conversation / return to the latest reply. |
| Ctrl+X | Stop an active turn. Incomplete replies stay out of history. |
| Ctrl+R / Ctrl+D | Resume a chat or quote one in a draft / start fresh in the same scope. |
| Ctrl+T | Start a temporary chat, or switch back to a fresh saved chat. |
| Esc / Q | Go to the library / return from the library with your draft intact. |
| Ctrl+C | Quit. Repeat to discard an unsent question. |

While typing, click **Find** or use **More** to look something
up locally. Search for a phrase or click **All words** to find clues in
any order. A blank search lists the notes in scope. Click the preview
to read that exact version. **F4** returns to the results with your
selection intact. **Esc** returns to the unsent draft.
**Quote passage** (**J**) brings the highlighted line into the question
with its note and version. On long lines it takes an excerpt around
the selected match. This replaces any previous quote, keeps the same
project and leaves evidence marks alone. The client can check the current
note when you send the question. Use **Compare** for an earlier version.

**History on** stores completed questions, answers, model settings, warnings
and evidence references in this library, including suggestions. Unsent
drafts last only for this session. A temporary chat lives only in
memory until replaced or you quit. Both modes use the selected provider,
whose retention and billing rules still apply. Opening BRN, inspecting a
source and reading history work offline.

If a request stops or fails, its question goes back into the prompt.
Already typing a follow-up? Click **Other draft** or press **F7** to switch
between the two. Each keeps its own quote. These drafts stay in memory
for this conversation only. Switching drafts never sends a question.

Ask for the exact wording to see a short quotation. Click its citation,
including either part of a fully visible wrapped citation. BRN opens
the recorded revision and highlights matching words. For repeated
citations it uses the visible quote next to the one you clicked.
At 120 columns and 14 rows or more, the answer stays beside the source,
version comparison or suggested edit. Smaller terminals use the full screen.
**Resume chat** returns to the composer with the cursor where you left it.

**Sources** below a reply lists its cited and opened notes. **Copy** takes
just that answer as Markdown on Mac. **Ctrl+L** opens the conversation’s
sources, or the selected exchange when you return to a search hit.
You can also **Find here** (`/`) and use
**Next** or **Prev**. **Newest** opens a later revision separately.
**Esc** goes back one step, keeping your position and question.

Click **Chats** and type a few words from a question or answer. For
separate clues, type two or more words and click **All words** (**F4**).
One clue can be in the question and another in its answer. Choose a
match to return to that exchange in its original scope. **Copy**, **Sources**
and inspected pages now refer to that answer. Your next question includes
excerpts of the selected exchange, even in a long conversation. Click
**Latest** to clear that focus and keep your draft. Searching stays local.

Already typing? Open **Chats** and choose an earlier exchange
to add an editable quote below your question. Only saved conversations
with the same scope appear, including the same project name and note list.
Adding a new quote replaces the previous intact one. **Remove quote**
or **Ctrl+R** takes it off the end of the draft.
Changing scope does this too. After you edit the quote, it counts as draft
text. Check the draft before sending. BRN asks the agent to check current
sources when you refer to an earlier answer.

For new messages, **Save my words** leaves out the intact quote even
after a restart. The conversation keeps the question as you sent it.
Earlier messages may lack that boundary. Review the text before saving.

BRN marks visible answers with **! Sources** when the evidence changes.
A citation like **↗ Port notice v2!** still opens v2. Click **Newest**
for the latest version. The status line refers to the last or selected
answer, including corrections behind a summary. It checks matching citations when available and all
opened notes otherwise. **Recheck** (**F6** in chat) prepares a question.
You can edit it before sending. With an existing draft, click **Inspect**
instead. **Sources** distinguishes **Cited** from other notes **Opened** by
the agent. **Updated** points to a changed original in scope, including
a correction the agent opened but left out of the citations. A change
is a reason to check a claim. It may still be true.

For new whole-library answers, BRN also watches for replies to
the emails behind the answer, including replies to an acknowledgement
and messages behind a summary. **New email reply**
uses the local save order when the question began. Open **Sources** to
inspect a reply without asking an agent. Older answers without that
checkpoint still track revisions. Restricted chats keep their original
selection.

### Compare two versions

Click **Compare** or press **C** in a note, in History or on an opened
citation. An earlier version is compared with the latest at the time you
open Compare. On the newest version you get its previous save. **Esc** goes
back to the same spot.

**Quote in chat** (**Q**) adds the changed lines to your draft. You
can inspect and remove them before sending. This also works from
**Quote change** in Catch up. For comparisons up to 8 KiB that still
match the draft, the next read of that source gives the agent those
lines with their version numbers. **Quoted** in Sources opens the exact
earlier version. Editing the lines turns them into ordinary draft text.
Other versions, unchanged paragraphs and notes outside the scope stay
out of the comparison. For longer changes select a passage to copy.

An article kept from this answer retains the quoted lines if it cites the
old version. Later passage edits keep that history while the citation
remains. Removing the historical citation drops the comparison from
the new version. Earlier versions still have it.

To use several notes, press **Esc**, mark them with **Space**, then
**Q**, **Ctrl+O** and choose **Marked only**. The allowed names stay fixed,
and each turn uses their current revisions. A single selected-note question
with **a** also offers **f** to follow up in a temporary chat with that
selection. Browsing a link or changing the library cursor never adds access.

### Save a project

Click **All notes ▾** or press **Ctrl+O**. Choose **New project**, click
notes to include them, then **Next**, give it a name and **Save and open**.
You can type to filter the list. **Enter** toggles a note and **F5**
continues. Any marks in the library start checked and stay unchanged.

The name at the top shows the active scope. Open it to see **View notes
in this chat**, **Edit project** or **Forget project**. A project is a
shortcut to a list of notes. It neither moves the notes nor makes them
private from Library questions. The selected client receives the project
name and can read the listed notes. A link cannot expand access.

Each saved chat keeps the list it started with. Resume reopens that list
and reads current versions. To use a changed list, select the project
again. Forgetting the project removes the shortcut and keeps your notes
and conversations.

```sh
brn2 project save "North Pier" Programme "Port notice"
brn2 project list
printf 'When does the ferry leave?' | brn2 chat codex project "North Pier"
brn2 project forget "North Pier"
```

### Automatic memory

In a saved **All notes** chat, try “I prefer window seats on long trips.
Which seats are available?” The agent can pick one lasting preference,
personal fact or settled decision while answering. BRN checks that the
sentence comes from your current message and saves it with the completed
chat. The **Remembered** line opens the exact version. No line means
there was no automatic save. There is no second agent run or background
scan of past conversations.

- **More → Memories** lists active memories with your words, the chat
  number and the turn. Filter the list, then click a result to read it.
  **Esc** returns to your draft.
- To correct a preference, state the new rule. The agent must open the
  existing memory and reuse its topic. BRN checks the revision again
  before saving. For direct control, edit the note in **Library**. It then
  becomes a regular searchable note and automatic updates stop.
- **Forget** withdraws the fact and removes its pin. BRN leaves that
  memory out of agent searches, opening summaries and resumed chats. It
  also withholds revisions that depend on it and turns that saved or
  opened those revisions. You can still inspect the chat and earlier
  versions locally, or state a new rule for the same topic. Independent
  copies, text you explicitly paste or quote, and backups remain intact.
  BRN follows recorded evidence links and cannot recognise every paraphrase.
- **Temporary** turns off chat saving and memory formation. It still has
  access to the selected library material. Projects, selected-note chats
  and questions with a BRN quotation also skip automatic formation. Use
  a restricted scope to control which notes the client can read.

Each automatic memory is a short Markdown note named `Memory · <topic>`
in the existing SQLite library. The agent chooses what is durable and
can miss a fact, misinterpret pasted text or pick a different name for
a correction. BRN checks the wording. You decide whether the memory
captures what you meant. Use the manual
controls below for anything essential.

### Remember something in your own words

Type a decision or preference, for example “For trips to Riga I prefer
the train.” Click **Save as note** above the draft (**F9**) to keep
it without sending. To keep something you already wrote, click **Save
my words** above that message. **F8** uses the latest or selected message.
Use the first line as the title or type a **Title**. Check the **Body**
and choose **Save**. Ask keeps your draft unsent. Click **Library** to
read the saved note. **Esc** in the form cancels.

This saves just the text in the form, even in a temporary chat. You can
find the note from a new Library conversation. An existing project or
restricted conversation keeps its original selection.

For something you want BRN to consider again, choose **Save & pin**.
For example, pin a note named “Overnight travel” with your preferences
for seats and budget. The reminder list stays separate from recent saves.
Very long names can be omitted from the preview. The agent
still has to open the note to see the text. Check the citation in its
answer. A pin cannot guarantee the agent will use it.

- Click **Pin** or **Unpin** in a note, or press `*`. A star marks a
  pinned note. Editing the note updates what the next question can see.
- Choose **More → Pinned notes** to manage up to 12 pins, enough to
  open together in one read. **Save** commits the list, even when empty.
  Removing a pin keeps the note searchable and leaves its history intact.
- A Library question can include the names even in a temporary chat.
  Projects, selected notes, articles and fact checks keep their own scopes.
- From the command line use `brn2 pin "Overnight travel"`, `brn2 pin` to
  list pins, or `brn2 unpin "Overnight travel"`.

### Keep a useful answer

Click **Keep** beside the answer, even halfway up a conversation. Enter a
**Title** and press **Tab** to edit the **Body**. **Save** or **Ctrl+S**
returns to your question. Click **Library** to read the new article.
**Esc** in the form cancels. The original answer stays intact. This works offline.

Keep at least one exact `[[name@revision]]` citation. Only sources cited
in the edited text become dependencies. BRN checks the opened versions,
records any pages inspected and blocks the save if the evidence changed.
When you cite an earlier version from a comparison, also cite the current
one. BRN keeps the quoted lines in **Sources** for article checks and
updates. Only the current version is tracked for future changes.
A later correction flags the article for
[review](#update-an-article). Review the wording yourself. A valid citation
can still support a different conclusion.

Even from a temporary chat, **Save** creates a searchable article that a
future library question can read. The question, conversation and unused
sources stay out of the article. Writing details record the client, model,
effort, whether you edited the wording and, for new answers, the BRN version
and instruction fingerprint. For a personal note use **Capture**.

### Catch up

Click **Catch up** above the question. A dot signals new activity.
Notes you create here stay in the list without lighting the dot during
this session. Later edits still trigger it.
The list works offline. In the demo open **Port notice** to see the last
ferry move from 23:10 to 22:40. Click **Before** or **Open** to read the
actual versions. If you created and edited a note within the same period,
BRN compares its first and last saves. **Back** returns to the same place.
**All saves** opens individual versions, including intermediate changes
that were later undone.

The **New** list puts changed evidence and newly due tasks first. A
follow-up can appear overnight without a new edit. A correction can affect
a completion record, a guide based on the correction’s source and a reply
based on the guide. Click an underlined source to inspect what changed.
**My work** opens a task’s current record. The original completion stays
in its history.

Click **Used by** on a change to find current records that depend on the
source. BRN lists records using older versions first.
**Via notes** means there is an intermediate record such as a summary.
Click through to read a record. Back keeps the question and change open.
This works even after marking the change reviewed.

Edits and tasks appear above first-time captures, even when many files
arrive at once. Click the **updates** or **new notes** count to jump
between them. **Find** looks through names, titles and change previews
in the list you opened. Choose a result to inspect it. Your question
stays in place. The agent sees the same priorities when you ask about
what changed.

**Mark reviewed** covers every item in the list you opened, including
rows below the screen. A save that arrives while you read stays new.
**Refresh** includes later saves before you mark. **Undo review** restores
the previous review point. Neither action closes tasks or resolves stale
evidence. The review point belongs to the library, including when you
choose to mark from a temporary chat. Asking a question, opening a note
and quitting all leave it alone.

**Today** and **Yesterday** show saves on the Mac’s local calendar.
They never mark anything. The times in **History** and **Sources** are
when BRN saved a revision. A message can report a much earlier event.
The first review includes saves tracked since installing this version and
open tasks already due. BRN leaves unknown times on earlier notes blank.

Type a question here at any time. With a change open, “What does this
affect?” gives the client the visible note’s name and revision numbers.
It can read current records. To include earlier wording, click **Quote
change**. This inserts the removed and added lines in your editable
draft. **Remove quote** takes out an intact quote. Nothing leaves BRN
until you send the question. Like other typed text, the quote goes to
the chosen client and becomes part of a saved chat. For comparisons
over 8 KiB, select and copy just the lines you need.
[Restricted chats](#evidence-access) have no library-wide Catch up.

| While catching up | Keyboard |
| --- | --- |
| Select, inspect, return | ↑ or ↓ and Enter browse changes, even with a draft. Esc goes back. |
| Browse days or adjacent changes | ← or → while browsing. |
| Edit the question | Tab, click the draft or start typing. Enter sends a nonempty question. Shift+Tab returns to changes. |
| Scroll with a draft | Page Up or Page Down. |
| Mark the New list, refresh, undo review | F11, F5, F6. |
| Find a change or jump between updates and new notes | F4, F8 in the list. |
| Read the older version, the displayed version or all saves | F7, F8, F9 in the comparison. |
| See what depends on this source | Ctrl+L in the comparison. |
| Add or remove a quote | F10 in the comparison. |

For scripts, `brn2 changes` returns the list, a `last_check` and a
`mark` token. Pass that exact token to `brn2 changes mark TOKEN` after
reviewing the list. The result contains an `id` for `brn2 changes undo ID`.
If another window already moved the review point, reopen the list
(exit 3). `brn2 changes today` and `brn2 changes yesterday` return
read-only lists. `brn2 sources KEY [REV]` includes the save time in UTC
or `null` when unknown.

### Edit from a conversation

Try “Please change the advertised start in the Programme to 20:30. Keep
everything else the same.” Click **Review edit** or press **Ctrl+Q**.
Compare the original wording, proposed replacement and reason. Press **e**
to refine the text. If you change it, use **Tab** to add your own reason
if you want one. **Enter** returns to review. Only **a** or a click on
**Apply** saves a revision. Ask “Has it been sent to the printer?” The
printer task is still open. The local edit tells you nothing about delivery.

To edit it yourself, press **Ctrl+E** or **e** on a source opened from
the conversation. Pick the document and filter its paragraphs by typing.
The cursor lands after the first literal match in the passage.
**Ctrl+N** adds a line. To ask
for a rewrite instead, leave the text alone, type instructions under
**Tab** and press **Ctrl+R**. This fills an empty question draft for you
to review before sending. **Esc** returns without applying. The original
chat, position and unsent question stay in place.

Each suggestion targets one unique passage in a revision the client opened.
BRN checks the document and the revisions opened for that suggestion again
at Apply. If anything changed, review the current sources and ask again.
You can still use the ordinary library editor. Emails and PDFs are
references here. Editing an imported text note changes only the library copy.

Click **Applied** to see the saved version. **Ctrl+Z** previews the reverse
edit. Press **a** to restore the previous text as a new revision. A later
edit blocks undo. On a saved conversation, pending suggestions and the last
edit survive a restart. In a temporary conversation, Apply still saves the
document and credits the writer. BRN omits the conversation, reason and
list of opened notes from that record. Undo there lasts for this session.

### Track work and delivery

Open **My work** to see what’s outstanding. In the demo you owe the
printer a programme. Lina owes you two transcripts. Click **Waiting** to
group follow-ups by person. Click **Mine** for your next steps. **Open**
shows changed evidence first, then dated tasks and finally undated ones.

Try “Track a task. I’m waiting on Mira to approve the credits. Follow up
tomorrow. Link Supplier.” Click **Review task**, change any field and
click **Save**. **View task** returns to the saved item. You can also use
**+ Add** offline or open **Tasks** on a document or citation. Leave
**Waiting on** blank for your own task. Adding a person turns the due date
into the day to follow up. Dates use the Mac’s calendar. BRN sends no
reminders, mail or files.

1. Change the Programme to 20:30. Open **My work** and select the printer
   task. Saving the edit left it open.
2. Click **Record done**. Choose the exact version you delivered. Describe
   what happened or choose a receipt from the library. You can find email
   by subject or sender. Use **View evidence** to check it before saving.
3. If you choose an earlier version, the task stays open in **Review**.
   The same happens when the document, receipt or an underlying source
   changes later. Use **Compare** to open the latest and recorded versions.
   **Correct** replaces the completion record. **Reopen** puts the next
   step back on your list. **History** retains both accounts.

For a simple task with no linked document, **Record done** followed by
**Enter** in the empty confirmation field records “Confirmed by owner”
on the selected date. **F5 Confirm done** does the same.
For a linked document, if a new version arrives while you type, choose
the version you completed. Your confirmation stays in the form.

Your account of sending something can close your task. Only the recipient
can confirm receipt. BRN checks version references and changes to the
linked sources. A receipt can mention the task. Its saved evidence must
be independent of the task, even through summaries. You decide what
the evidence establishes. A separate email with a different key needs
your review and a new link.

| In My work | Keyboard |
| --- | --- |
| Switch lists, select a task, search | Tab, ↑/↓, / |
| Add, edit, record completion | n, e, d |
| Choose a field or save the form | Tab to move, Enter to choose, Ctrl+S to save |
| Open the recorded document or evidence | v or p, Ctrl+O or Ctrl+L in a form |
| Compare sources, view history | l, h |
| Reopen, cancel a task, go back | r, x, Esc |

### Browse the library

Run `./demo supplier` and press **Esc** for the supplier example below.
To use an existing directory, run `brn2 --data-dir DIR tui`.

Press **Ctrl+P** or **:** to find a command. Type a few letters, choose a
result with the arrow keys and press **Enter**. **@** opens the same picker
for note names, including notes outside Recent. Try `dlvry` to open Delivery.
**/** searches the full text.

Open `brief` with **@** and press lowercase **l** to browse the links.
Press **Enter** for Delivery v1 (22 November), **Esc** to return, then **l**,
**↓**, **Enter** for the latest delivery (30 November). From Request, the
PDF note links back to the email, so it appears under **Backlink**.

Click a note, tab or action. The wheel moves through notes over the library
and scrolls text over the reader. Press **t** to switch between dark and
light themes. Press **M** to toggle mouse capture for native terminal
selection. Both settings last for the session.

On macOS, drag across text in the reader and release to copy the visible
selection, including screen line breaks. Press **y** or click **Copy** for
the entire note or answer with its original Markdown and line breaks.
Copying an answer leaves out the question and activity details. Click in
an input field to position the cursor. Right-click inside it or use
**Cmd+V** to paste at the cursor. Pasting never sends or saves the text.

The reply still offers 22 November. Press **s** to see which lines changed
in the evidence. Press **f** for the complete sources, including the original
request. Click **Revise** or press **r** to edit the reply in BRN. **Save**
accepts the source versions you reviewed, even if the wording can stay
the same. If another source changes, the draft stays open. Use **Save
copy** to keep it separately. **F6 Compare** shows what changed on disk.
**Esc** from Compare returns to your edit. Discarding a conflicted edit
reloads the latest version. Articles have their own **Update article**
review so a text edit alone cannot claim a page you haven't checked.

For a long note, find the passage first. **Ctrl+F** looks within the
open note. Move between matches with **Next** and **Previous**. **Edit**
places the cursor just after the selected wording. Saving returns to the
same place and keeps the original version in History.

For a quick note, press **c**, enter a title, press **Enter**
and write or paste the body. **Ctrl+S** saves a new note. If the name is
taken, edit the title and save again. **Esc** pauses the capture in
memory until you resume it with **c** or quit. Press **Ctrl+D** twice to
discard a draft. Quitting with an unsaved capture also takes two presses.

| Keys | Action |
| --- | --- |
| ↑ ↓ or j k | Browse notes. Enter switches to scrolling the document. |
| 1, 2, 3 | Show the current note, sources or read-only history. |
| h | Toggle history. Use [ for older revisions and ] for newer ones. |
| l | Browse links, recorded sources and backlinks, or the notes opened for an answer. Type to filter, Enter to follow and Esc to return one step. |
| L | Used by. See the current notes and tasks that rely on this source. |
| Ctrl+F | Find in the open note or linked revision. In a note, **f** or **More → Find here** works too. Use `[` and `]` to move between matches. |
| / in History | **Find here**. Use `,` and `.` for matches and `[` and `]` for versions. |
| N | Compare a linked revision with the newest copy. Esc returns to the older one. |
| b, m | Toggle the sidebar or switch between styled Markdown and raw text. |
| / | Search names and text. Click **All words** or press Tab to match words anywhere in the same note. An empty search lists all notes. |
| H | Click **Past versions** in search results to find wording that has since changed. Open a match, choose **Compare** and optionally **Quote in chat**. |
| z | Click **By date** after a search. Choose newest, oldest or the day you last saved the note. **Best match** clears the date filter. |
| [ and ] | Jump between highlighted matches in the selected note. |
| c | Capture or resume a note inside BRN. |
| i, I | Import a file or folder, show watched folder and processing results. |
| v | Open the PDF in Preview. In an answer or Sources, cycle the inspected pages. |
| p | Enter a page number to open that page from the PDF revision on screen. |
| e, r, u | Edit in BRN, review changed inputs, undo the last saved edit. **Ctrl+S** saves. **F5** saves a separate copy. |
| n, E | Create or edit with `$EDITOR`. The demo uses `nano` unless `EDITOR` is set. |
| s, f, R | Compare sources, toggle full text when evidence changed, reload. |
| Space | Mark or unmark evidence. Without marks, the active note is selected. |
| a, w | Ask a read-only question or write a cited article on macOS. |
| U | Update the current article using the latest versions of its own sources. |
| K | Review updates across the library, starting with notes whose sources are ready. |
| S, D | Apply or discard a proposed article update. |
| F1 or A | Open Setup. Check local clients and PDF tools, change the model and pick an effort. |
| F | Preview a fact check for the displayed article revision. F1 opens the reviewer picker. Enter sends. |
| d | See who wrote the article, the BRN version and its writing instructions. Works in history too. |
| F1 in a prompt | Choose Codex or Kiro. Enter in the prompt sends. |
| Ctrl+O | Add or remove evidence while composing. Keep at least one note selected. |
| Ctrl+A, Ctrl+E | Move to the start or end of the line in library prompts and the passage editor. |
| Ctrl+U, Ctrl+K, Ctrl+W | Erase to the start of the line, to the end or back one word. |
| Ctrl+N | Add a line to the agent prompt. Paste preserves line breaks. |
| PgUp, PgDn | Scroll the selected evidence list while composing. |
| x, g | Stop the active turn, return to its answer. |
| E | Edit a failed or stopped question or article request with the same evidence selected. |
| y | Copy the displayed note revision or the agent’s reply on macOS. |
| Esc, ?, q | Back, help, quit. |

**Esc** pauses an unsent question or article prompt for this session.
Switching tabs also pauses a Library question. BRN keeps paused prompts
separately for each selection. Press **a** with the
same notes selected to resume a question. For an article, use **w** and
the same article name. Quitting discards these drafts after a warning.

Changing evidence with **Ctrl+O** updates the marked notes. The composer
shows the revision of each selection.
If an inbox update or another edit changes it before you send, BRN keeps your
prompt and stops the request. Press **Esc** to pause, **R** to reload the
marked revisions, then reopen the prompt and check the evidence.

While the agent works, BRN counts distinct notes opened automatically or
through its tools, plus PDF page images the agent viewed. Press **Esc** to browse the library, **g** to
return or **x** to stop. After a failure or stop, select the same notes
and choose **E Edit request** on the response. You can also press **a**
or use **w** with the same article name. **F1** opens the agent picker.
Review the evidence, then press **Enter** or click **Send** to retry.

Library Ask, Write and Check each start an independent turn. To try
a handoff, mark Request and Delivery, press **w**, name the article Status
and ask for a short account of the dates. See [agent access](#agent-access)
for what the provider receives. Use **a** for questions without saving.

### Update an article

From a Library chat, choose **More → Review updates**. In the library,
click **Updates** or press **K**. The first rows show what changed, such
as “Guide · Port v1 → v2”. “Flyer · after Guide” means the guide needs
review first. Select a row to compare the changes locally. A task opens
in **My work**. Return to **Updates** after each save to see what's left.
**Q** brings back your conversation and draft.

If a source changed but the wording is still right, choose **Update
article → Keep wording** (**U**, then **w**). Review the changed passages
and each proposed citation. If the sources still support the article,
click **Apply** (**S**). This records your judgment in **Writing details**.
No agent runs. Esc leaves the article untouched. Press **u** after saving
to undo. When a changed source needs a page image checked again, or the
article quotes two versions of a source, use the agent preview instead.

The same order appears in `brn2 attention`. If a record depends on
another that needs review first, `review_first` names it. Marking Catch
up reviewed leaves these reminders in place.

When a source changes, open the article in the library and click
**Update article**. BRN lists exactly which revisions the writer can read.
Unrelated marks stay out. If a source itself needs review, BRN takes you
there first. Use **F1** to choose the writer and **Preview** to send.

If a new record supersedes an old one, click **Choose sources** or
press **o** on the article. The existing sources are checked. Click a
name to include or remove it. Enter toggles the highlighted name.
**Review** (F5) lists additions and removals before any agent call.
The writer receives the previous article, including its citations, and
access to just the checked sources. A removed source stays in your
library and in earlier versions. Use **o** directly to replace a stale
summary with the original document.

When a reply arrives about one of the source emails, the article shows
**Later reply**. Click **Replies** to read it. In **Choose sources**,
replies appear first and are unchecked until you select them. A later
reply might just say thanks. The saved article and its dependencies stay
untouched until you apply a revision.

Editing a sentence or restoring an earlier guide keeps the reply notice tied
to the original evidence. **Keep** on a saved Library answer also checks
for replies since you asked the question, including ones received before
you clicked **Keep**.

Compare the removed and added lines and read the complete proposal below
them. **Opened** shows what the writer read. **Apply** saves a revision
after checking the article and its sources again. **Discard** leaves the
library alone. **Esc** lets you browse while the proposal stays in memory.
Click **Review** to return before quitting. **u** undoes a saved update.

**Write article** saves a new article directly. When you use an existing
article name, it offers the same review before replacement. Use this route
to give specific instructions. Both **Write article** and the direct
command-line `article` operation require every previous source.

BRN stops before asking a writer to use a source that already depends
on the article. Otherwise saving the update would immediately invalidate
its own evidence. Choose the underlying record instead. The same check
applies to recorded inputs in a manual save. Plain links can go both ways.

## Run it

Install [Rustup](https://rustup.rs/) and a C compiler (on macOS, run
`xcode-select --install`). The first check fetches the pinned Rust toolchain
and locked dependencies. No database server, account or API key is needed.

```sh
./check
cargo run --frozen -- --help
```

Try a note in a temporary directory. Each command launches a new process.

```sh
demo=$(mktemp -d)
printf 'Delivery on 22 November' | cargo run -q --frozen -- --data-dir "$demo" save delivery 0
cargo run -q --frozen -- --data-dir "$demo" search november
cargo run -q --frozen -- --data-dir "$demo" read delivery
printf 'Delivery on 29 November' | cargo run -q --frozen -- --data-dir "$demo" save delivery 1
cargo run -q --frozen -- --data-dir "$demo" restore delivery 1 2
cargo run -q --frozen -- --data-dir "$demo" read delivery
```

The last read returns the 22nd at revision 3. Revision 2 remains recoverable.
The base revision is the one you last saw, with zero for a new note.

Search ignores case. Accented words such as “Põhja” also match when the
accent and the letter are stored separately. BRN keeps the original
spelling of the name and text. For example, `brn2 search 'Ada Rask' Caldera` finds
current notes that contain both the phrase “Ada Rask” and “Caldera”.
Each clue can appear in the name or anywhere in the text. In the Library,
try a phrase first. If nothing matches, click **Try all words** and use
**Next match** to step through the clues in the note.

Exact names rank highest, followed by other name matches, headings, whole
words and partial words. BRN combines the ranks and breaks ties by name.
The Library, CLI and agent tools share this order. A chat always searches
within its own scope.

For “Which handover did I save most recently?”, choose **By date** and
**Newest first**. Try `brn2 search --newest handover`, `--oldest` or
`brn2 search --on 2026-03-19 handover`. Ordering uses the sequence BRN
saved the current versions in, even within a single import. The day uses
your Mac’s local time. If you edited the handover later, it appears on
the day you edited it. Use **Catch up** to look through earlier saves.

A whole-library chat can also search by save order and day. Dates inside
an email or a document can be different. Ask for the email date if that
is what matters.

If you remember “Põhja dock” but the route has changed, choose **Past
versions** even if your search found nothing. Filter the list by name or
excerpt. You can read the older version, compare it with today’s text and
return to your search with Esc. Opening an old version is local. Only
**Quote in chat** puts the changed lines into your draft.

`brn2 search --past 'Põhja dock'` lists earlier versions by name, newest
first within a name. Read one with `brn2 read Route 2`. To look for the
literal word `--past` in current notes, run `brn2 search -- --past`.

The first open of an older library builds a SQLite search index. This can
take a while and adds space to the library and its backups. The index stores
which revisions may match. BRN checks their actual text before returning a
result. Very short searches and terms with no usable three-character run
still scan the text. No external service or separate search database is needed.

Write `[[delivery]]` to follow the latest version or `[[delivery@1]]` to
refer to the first revision. Names are exact and case sensitive. Only the
last `@` followed by a positive number denotes a revision. For a key ending
in a number like `trip@2026`, write `[[trip@2026@1]]` for its first revision.

`brn2 links KEY [REV]` lists each distinct destination in reading order.
The `revision` is the version to open and `current` is the latest available.
A missing note has `current` zero. A missing version never redirects to a
different one. Backlinks list current notes referring to the exact version
you opened. If an old article cites `[[delivery@1]]`, view the backlinks
on delivery v1 to find it. The interactive shell also accepts `links KEY`.

Open an email and click **Replies** (or press **l**) to follow a direct
reply or return to its parent, even if the sender changed the subject.
Esc takes you back. BRN matches a single `In-Reply-To` to `Message-ID`.
When that header is missing it uses the final ID in `References`.
It checks the saved originals, so the order of import doesn't matter.
The CLI adds `replies` and `in_reply_to` to `links` when available.

An agent sees only the related keys and versions in the question's scope.
For Library questions, `thread_ends` points to the last saved message in
each connected branch, including branches behind a summary. Each hop
requires matching headers. A missing intermediate email can break the
connection. A project or selection shows direct links inside it only.
It must open a message to use it. A reply can be a correction or a simple
acknowledgement. It doesn't automatically invalidate an article. To use
it in an article, open **Update article → Choose sources**.

`brn2 used-by KEY` follows recorded evidence through all revisions. The
result gives the source's latest revision and each current dependent once.
`used` lists the source versions it relies on. `direct` is true if at least
one path goes straight to the source. A difference warrants checking the
claim. It never rewrites an article or reverses a delivery.

Browsing is read-only. Adding a link to a note does not add a tracked
dependency, mark evidence or extend an agent's access. Use `sources` to
inspect the actual inputs to a saved draft.

Outside the interactive prompt, commands print one JSON result to stdout. Failures print JSON to stderr and
exit with 1 for storage, 2 for invalid input, 3 for a stale edit or 4 for a
missing note or revision. Agent failures exit with 5.

## Work interactively

```sh
cargo run --frozen -- --data-dir "$demo" shell
```

The prompt opens on the brief, attention and recent work. Type `help` for
commands. Try `edit brief` for your current plan, `import report /path/to/report.md`
and `draft reply report` to open a new reply with that source. Use `read reply`
or `search delivery` to pick up work again.

Set `EDITOR` to a single executable that waits until you finish, such as
`nano`. The default is `vi`. Saving changed text commits it on editor exit.
Use `review reply` to see changed evidence and revise the reply. Unchanged
text leaves the alert open. `undo` restores the previous revision of the last
update in the session. It cannot remove a new note or overwrite a later edit.
On interruption or conflict, look for `brn2-edit-*.md` in the workspace.
These working copies stay outside SQLite backups.

To write a separate text file, run `export KEY NEW_FILE [REV]` with the
usual `--data-dir DIR` prefix. BRN refuses to replace an existing file.

## Import Send to BRN captures

The **Send to BRN** menu-bar helper writes files to the folder you chose.
Use `brn2 tui "/path/to/captures"` to watch it for this session. The
worker waits for a file to stay stable across two checks. It detects a
replacement even if the size and modification date stay the same.
Quit stops the worker. **I** shows the latest processing report.
**i** can also import a path once. The shell's `inbox PATH` and the CLI
command below each scan once. BRN leaves the input files in place.

```sh
work=$(mktemp -d)
inbox=$(mktemp -d)
printf 'From: Supplier <test@example.invalid>\r\nMessage-ID: <729@example.invalid>\r\n\r\nPlease move delivery to 15 November.' > "$inbox/request.eml"
cargo run -q --frozen -- --data-dir "$work" inbox "$inbox"
cargo run -q --frozen -- --data-dir "$work" read email-request
cargo run -q --frozen -- --data-dir "$work" original email-request "$work/copy.eml"
cmp "$inbox/request.eml" "$work/copy.eml"
```

The scan takes visible, top-level EML files, PDFs and Teams Markdown captures.
It skips symlinks and subfolders. Helper keys use `outlook-ID` or `teams-ID`.
Other EML files use `email-` followed by the filename without its extension.
Standalone PDFs use `pdf-` and their stem.
Scans recognize byte-identical copies after a move, local edit or undo.
Only the original path can update an untouched capture. BRN reports a
conflict if a moved copy changes or a refresh would replace your edits.
To choose a new key, use `import KEY FILE`. A partial batch returns exit 2 with
`imported`, `unchanged` and `failed`. Retry after correcting those files.

Search covers sender, date, subject, body, attachment names and processed
PDF text. BRN checks the stored original's SHA-256 before exporting.
Attachments of forwarded messages follow the outer attachments in order.
Use the numbers shown by `read`.

- `export KEY NEW_FILE [REV]` writes the readable note.
- `original KEY NEW_FILE [REV]` writes the exact email or PDF for that revision.
- `attachment KEY NUMBER NEW_FILE [REV]` decodes one attachment, starting at 1.

If a message is incomplete, inspect its original. A link in the message
cannot supply missing bytes. After a local edit, specify the imported revision
when extracting files. [Run the email tests](tests/email.rs) with
`cargo test --frozen --test email`.

## Read an attached PDF

Importing the [sample](examples/order.eml) produces `Request` and
`Request-pdf-1`. Every PDF gets a separate searchable note. The attachment
number is the one shown in the email. Importing a standalone PDF uses the
chosen key directly.

```sh
work=$(mktemp -d)
cargo run -q --frozen -- --data-dir "$work" import Request examples/order.eml
cargo run -q --frozen -- --data-dir "$work" read Request-pdf-1
cargo run -q --frozen -- --data-dir "$work" render Request-pdf-1 2 "$work/scan.png"
```

`pdftotext` preserves page boundaries and approximate spacing. Empty pages
appear in `without_text`. Page 1 of the example needs visual inspection for
the checkbox, even though its table has text. Page 2 is a scan. There is no
OCR. `pdftoppm` renders individual page images on demand.
When the renderer is missing, BRN omits the page tool and warns that
the agent can use only the extracted text. Run `brn2 doctor` to check both
tools before asking about scans or checkboxes.

- `render PDF_KEY PAGE NEW_PNG [REV]` renders a page of that specific revision.
- `page EMAIL_KEY NUMBER PAGE NEW_PNG [REV]` works directly from the email.
- `extract EMAIL_KEY NUMBER NEW_KEY` makes a separate, manually named snapshot.
- `process` retries unfinished work from saved originals. The TUI does this
  once at startup, including for mail imported before automatic extraction.
  Edited and restored notes are skipped.
- `process KEY` explicitly retries one stored email or standalone PDF.

Automatic refresh updates untouched PDF notes. An unchanged scan leaves
annotations alone. If a changed file collides with an edited note, BRN
reports the conflict on that import and automatic retries leave it alone.
A removed or unreadable
replacement retires the prior text from current search. Its original remains
available by revision. BRN preserves local edits and restored reports. Check
`warnings` for conflicts or missing tools and use `extract` with a fresh key
for an independent copy. An email can import successfully while an attachment
needs a retry. Each Poppler command is limited to 30 seconds and 16 MiB of
output. A failed or interrupted scan leaves the source in place.

Run `./check-knowledge --pdf` for the real extraction and rendering check.
The [document journeys](tests/documents.rs) also exercise background imports,
missing tools, late edits and selection boundaries with simulated tools.

## Track a task from the CLI

This example uses a temporary library. The first receipt covers the
original programme. The second covers the revised copy.

```sh
library=$(mktemp -d)
brn_work_example() { cargo run -q --frozen -- --data-dir "$library" "$@"; }
printf 'Friday at 21:00' | brn_work_example save Programme 0
brn_work_example work add Printer 'Send the programme' --document Programme --by 2026-12-25
brn_work_example work add Transcripts 'Check the last two' --waiting Lina --by 2026-12-28
printf 'Friday at 20:30' | brn_work_example save Programme 1
printf 'Received [[Programme@1]]' | brn_work_example save Receipt 0
brn_work_example work done Printer 1 --version 1 --evidence Receipt 1
brn_work_example work show Printer
printf 'Received [[Programme@2]]' | brn_work_example save Receipt 1
brn_work_example work done Printer 2 --version 2 --evidence Receipt 2
brn_work_example work
printf 'Correction. Neither upload arrived.' | brn_work_example save Receipt 2
brn_work_example work reopen Printer 3 'Resend requested'
brn_work_example work history Printer
```

`work` lists open and closed items with an outstanding count. Changes
take the current task revision. `work edit KEY BASE STEP` replaces the
open fields, including any `--waiting`, `--by` and `--document` values.
Omitted options clear those fields. `work done` requires `--version` for a
linked document and at least one of `--note TEXT` or `--evidence KEY REV`.
Use `--on YYYY-MM-DD` for an earlier completion. History timestamps show
when BRN recorded each change in UTC. `work cancel KEY BASE [REASON]`
closes a task without claiming delivery. Use `work reopen` to resume it.

## Resume work

Use an ordinary note called `brief` for current work. It stays in the
terminal sidebar even when ten newer notes fill Recent. `resume` returns
the brief, ten most recently changed notes, an attention list and a `work`
summary when you have tracked items. `attention`
alone lists current notes that depend on changed inputs, once per key. A
rewrite or restore changes the list automatically.

```sh
work=$(mktemp -d)
printf 'Delivery on 22 November' > "$work/report.md"
cargo run -q --frozen -- --data-dir "$work" import report "$work/report.md"
printf 'Confirm the 22nd' | cargo run -q --frozen -- --data-dir "$work" save brief 0 --if-current report 1
printf 'Delivery on 30 November' > "$work/report.md"
cargo run -q --frozen -- --data-dir "$work" import report "$work/report.md"
cargo run -q --frozen -- --data-dir "$work" resume
cargo run -q --frozen -- --data-dir "$work" sources brief
cargo run -q --frozen -- --data-dir "$work" read report 1
```

Text import copies UTF-8 and remembers the original path. Identical repeats
return `changed: false`. Use a separate key after a local edit or when
switching files. Reimport explicitly to refresh. `sources KEY [REV]` lists
the path and the exact revisions used, alongside the current revisions.
`read KEY REV` opens that evidence without changing history.

## Back up and recover

Open **Setup** from the question screen and click **Back up**. Press
Enter to use the dated folder in `~/BRN Backups`, or drag in another
folder. When BRN says **Verified**, click **Copy path** to keep its location.

Choose **Recover**, drag in the backup folder or its `brn2.sqlite3`, and
select a separate destination. **Open copy** lets you use the recovered
library in the same terminal. Look for **Copy** at the top. Ctrl+C
returns to the original library with its draft intact. Opening a copy
leaves the default library location unchanged.

The equivalent commands work in scripts.

```sh
cargo run -q --frozen -- --data-dir "$work" backup "$work/snapshot"
cargo run -q --frozen -- --data-dir "$work/recovered" recover "$work/snapshot"
cargo run -q --frozen -- --data-dir "$work/recovered" resume
```

Both commands check SQLite integrity, foreign keys and every original's
SHA-256 checksum in the snapshot before placing it in the destination.
They refuse to overwrite an existing database. Choose a fresh destination for
each backup. It includes history, imported text and the full bytes of imported
emails and PDFs. Recovery creates an Inbox when needed. Files waiting to
be imported stay in the original folder. Store important backups on a separate device.

## Check a saved draft

The restored delivery note above is at revision 3. Record that input when
saving the draft, then change the delivery date and reopen the draft.

```sh
printf 'We confirm 22 November' | cargo run -q --frozen -- --data-dir "$demo" save draft 0 --if-current delivery 3
printf 'Delivery on 30 November' | cargo run -q --frozen -- --data-dir "$demo" save delivery 3
cargo run -q --frozen -- --data-dir "$demo" read draft
```

The read succeeds. The draft still says 22 November. The warning shows that
the delivery note moved from revision 3 to 4.

```json
{"key":"draft","revision":1,"stale_inputs":[{"current":4,"key":"delivery","used":3}],"text":"We confirm 22 November"}
```

Repeat `--if-current KEY REV` for each input. A missing or changed input
rejects the whole save. If an input changes **after** the save, `read`
includes `stale_inputs` until you update the draft. Review the changed
note and save the draft with the inputs you used this time.

Each revision records its direct inputs. BRN follows those links to detect
changes further back. If a brief depends on an updated report, a reply based
on the brief shows `stale_source: true` even while the brief's own revision
is unchanged. Review sources from the original outward. Saving without inputs
starts an independent revision. Restore copies the text, original inputs and
inspected page numbers, so a warning can return. Older workspaces open
automatically. Revisions saved before tracking began have no recorded inputs.

Open **Sources** to compare a changed original with the version behind a
summary. **Browse evidence** (or **l**) opens either version. Esc returns
to the comparison. Two summaries citing the same version share one diff.
The CLI returns these changes in `sources KEY` under `newer_sources`.
For an article, `later_replies` lists messages in the source email threads
saved after the evidence was selected. Where available, `evidence_through`
records that position in the local save log. Older articles use the
original writing revision's save time when known.

## Verify a change

On a Mac with Python 3 and Poppler, install both Rust targets and run
the release check. It includes the ordinary tests and packages an ad hoc
signed universal build in `dist/` with a SHA-256 checksum. It installs and
updates the packaged binary in a temporary home, drives a real terminal,
interrupts an extraction and checks recovery of the original and the scan.
It also runs the [independent library test](scripts/check-libraries.py) in
100 temporary Mac homes on the same machine. No provider is involved.
The binary has not been notarized.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./check-release
```

Run `./check-knowledge` for account-free knowledge checks, including the PDF
journey when Poppler is available. The [knowledge evaluation](tests/eval/README.md)
explains the separate live sample and the 50-task test per client. On a
signed-in Mac, `./check-knowledge --visual both` uses one paid turn per
client to check the fictional order, the saved article and both viewed pages.
Use `./check-knowledge --north-pier` for a four-turn conversation on a Mac.
It alternates between Codex and Kiro and changes the ferry notice before
the final question. Each client uses two paid turns.
Use `./check-knowledge --edit` for six paid turns covering a what-if,
suggestion, explicit application and delivery check in both directions.
`./check-knowledge --work` uses five turns per client to check ownership,
follow-up dates, a task suggestion, two receipts and a correction.
`./check-knowledge --changes` uses two turns per client to check an
overnight follow-up, a new programme, a corrected receipt and a quiet review.

The [six-month evaluation](tests/eval/months/README.md) follows an
exhibition organiser from June through November. On a Mac with Poppler,
`./check-knowledge --six-months` rehearses the fictional library and
scripted article work offline. Adding `codex` or `kiro` opts into
**250 turns per client**. The client answers 200 questions, maintains ten
guides over 30 turns and repeats ten questions with two more evidence
selections to see when the guides help. An exact case ID runs just that
diagnostic and its prerequisites. See the [Astra baseline](tests/eval/months/README.md#astra-baseline).

Run `./check --offline` after the first setup. To see the actual command
sequence, including the rejected write and the saved result, run

```sh
cargo test --frozen --test cli late_edit -- --nocapture
```

The same [check](check) runs locally and in [CI](.github/workflows/check.yml).
On pushes to `main`, the macOS runner also builds the universal archive
and runs the full release check. The archive stays on the runner.
[AGENTS.md](AGENTS.md) is the short guide for coding agents.

## Replay the supplier handoff

The [handoff test](tests/handoff.rs) opens the workspace in a new process for
each command. One participant records the owner's decision. The next drafts
a reply using only that saved note. A changed decision blocks a late follow-up.
The test checks the updated date and reason, restores both draft versions and
verifies the reply remains open. Nothing is sent to a supplier.

```sh
cargo test --frozen --test handoff scripted -- --nocapture
```

On macOS, the [live tests](tests/handoff/live.rs) use the official clients
and their existing sign-ins. They send fictional prompts and consume subscription
quota. Run a single handoff or the full set of four.

```sh
cargo test --frozen --test handoff codex_to_kiro -- --ignored --nocapture
cargo test --frozen --test handoff copilot_to_antigravity -- --ignored --nocapture
cargo test --frozen --test handoff -- --ignored --test-threads=1
```

| Client | Requested model | Where the test checks it |
| --- | --- | --- |
| `codex` | `gpt-6.3-astra` | CLI banner |
| `kiro-cli` | `claude-opus-5.5` | Latest model selection in session updates |
| `copilot` | `gpt-5.6-sol` | Assistant message |
| `agy` | `gemini-helium-low` | Session initialization |

Each pairing records one decision and writes two drafts. The first client
also gets an unavailable model request and a turn interrupted by Stop.
The test kills the local process group on a turn event, waits for exit and
reopens the draft to check its text and revision. It cannot verify when a
remote service stops processing or billing.

Each client starts in an empty directory. A macOS sandbox rule blocks direct
reads and writes to the temporary BRN workspace. BRN passes the selected text
in the prompt. The clients can still load personal settings and use resources
outside that directory. Keep these tests synthetic. If a client reports
`SignInRequired`, sign in through that official CLI. The test never retries
with another model or client.

## Agent access

On macOS, sign in through the selected official client. Calls use your
account and may consume quota. Use the fictional workspace from
[the PDF example](#read-an-attached-pdf).

```sh
printf 'What is confirmed? Check the marked vehicle and gate.' | cargo run -q --frozen -- --data-dir "$work" ask kiro Request Request-pdf-1
printf 'Distinguish the request from the commitment.' | cargo run -q --frozen -- --data-dir "$work" article codex Status Request Request-pdf-1
cargo run -q --frozen -- --data-dir "$work" sources Status
```

- `codex` uses the ChatGPT sign-in and Codex App Server. BRN defaults to
  `gpt-6.3-astra` with `low` effort. Saved library settings still take
  precedence.
- `kiro` uses the official Kiro CLI and a temporary profile. BRN defaults
  to `claude-opus-5.5` with `medium` effort. BRN tools use a local socket
  via macOS `nc`. The CLI controls billing and session retention.

### Choose the model and effort

From Ask, choose **More → Setup** or press **F1**. In the Library,
**A** opens the same screen. Setup checks for both
clients and the local PDF tools. It never signs in or sends your question.
Click the other client or press **Tab** before editing. Use **Effort** (F4)
to choose a level, or edit the model ID and effort together, separated by a
space. **Enter** saves the pair for this library. **Reset** then **Save**
restores that client's defaults. **Esc** cancels. Your draft stays in place.
The active client starts as Codex each time you launch BRN.

```sh
brn2 agent
brn2 agent codex --model gpt-6.2-astra --effort low
brn2 agent kiro --effort high
printf 'What is confirmed?' | brn2 ask codex --effort medium Request
brn2 agent codex --reset
brn2 agent kiro --reset
```

`agent` without changes displays saved settings offline. Options after
the client in `ask`, `article` or `fact-check` apply only to that turn.
Place them before the first note key. Use `--` before a key that starts
with `--`. Settings travel in a library backup. They leave the official
clients' own settings alone.

Use an explicit model ID. Available models and effort levels depend on
the client and account. BRN checks Codex's model list and session settings,
and Kiro's reported profile, model and effort. A mismatched or unconfirmed
selection stops the turn. Choose another combination explicitly.

### Conversations from the CLI

```sh
printf 'When does the last ferry leave?' | brn2 chat codex
brn2 chats
brn2 chats 1
brn2 chats search 'last ferry'
brn2 keep 1 1 'Ferry times'
printf 'What was it before?' | brn2 chat kiro resume 1
printf 'Which time is advertised?' | brn2 chat codex only Programme Cinema
printf 'Can I make the connection?' | brn2 chat codex temporary
brn2 memory
```

Use the returned `conversation` number instead of 1 in an existing library.
`chat` and the terminal share saved history. `chats ID` returns the full
conversation, including its scope. A null selection means library access.
`chats search TEXT [ALSO...]` returns the conversation ID, one-based turn
and a preview for each matching exchange. For example, `brn2 chats search
gate 'North Pier'` looks for both clues within one question and its reply.
`keep ID TURN NAME` copies a cited answer into a new article without a
provider call. It refuses to overwrite an existing note.
Use `ask` with explicit keys for a question without local chat history.
Use `chat AGENT temporary` for one unsaved Library turn. An automatic
save returns `memory.key` and `memory.revision`. List the current words
and their origin with `brn2 memory`. To withdraw one, use
`brn2 memory forget KEY BASE` with its exact name and current revision.

When a reply includes `task`, check its next step, person, date and
document. `brn2 apply ID TURN` saves that suggestion once as an open task.
You can edit it first in the terminal. Saving a task in a temporary chat
persists the task without the conversation or a link to it.

When a reply includes `proposal`, inspect its `key`, `base`, `before`,
`after` and `reason`. The client cannot apply it. To accept the proposal
unchanged, run `brn2 apply ID TURN` with the returned conversation number
and 1-based turn. A changed target or source returns exit 3. Use
`brn2 sources KEY REV` to see the edit record, including the BRN version
and the client, model and effort that produced a suggestion. The terminal
also shows these details under Sources and History.

### Evidence access

Every turn starts a new client session. A **fresh conversation** includes
no previous exchanges. BRN limits the Library overview to about 3.3 KB of
JSON. Up to four matching memory titles may appear alongside recent notes
and pins. Reading an automatic memory still requires a tool call.

**Automatic context** is on for chat and Ask. Before contacting the client,
BRN looks in the selected SQLite revisions for a note title, an identifier
such as `TA-407`, or a short phrase in your question. A follow-up like
“Is that still correct?” can reopen the sources behind the previous answer
or an exchange you selected. BRN follows recorded inputs and email replies
within the same selection. It sends the current text, including possible
corrections and disagreements. The client decides what the records establish.

BRN sends at most six complete notes in 2 KiB of extra context. They count
as opened and appear in **Sources**. If the set is too large, includes
a PDF or a link outside the selection, or the match is unclear, the client
can still search and read as usual. Automatic retrieval adds no model call
or saved facts. Attached quotations, Catch up, article writing and fact
checks use their existing evidence paths.

`generation.brn_input_bytes` records the size in UTF-8 bytes of the
assembled prompt, BRN's client instructions and tool schemas. It includes
your question. It excludes provider-specific overhead and later tool
results. The [startup checks](tests/knowledge.rs) enforce a 16 KiB
budget for a fresh chat after subtracting the owner's question. When BRN
opens notes up front, `generation.preopened` counts them and
`generation.context_bytes` reports the size of that addition.

Only when continuing a conversation does BRN include up to
12 recent exchanges within 24,000 bytes of history, newest first when
choosing what fits. If a long reply would crowd out a whole exchange,
BRN includes a marked excerpt with the beginning and conclusion when
space allows. A selected search hit reserves one turn for the matching
passage. The full conversation stays available locally. This context can
include earlier questions, replies, suggestions and opened revision
identifiers even when you change clients. When an answer has matching
citations, follow-ups list the corresponding opened revisions. A cited
comparison keeps its live source in that list even if only the older
side is quoted. The full record of what the agent opened stays in Sources.
BRN also identifies the last local change in the conversation. It asks the client
to reopen evidence for factual claims. Conversation history stays out of
note search, article sources and the attention list. A saved memory
sentence has its own searchable revision.

In library scope, the client gets a count, names of recent notes, the brief
if present, up to ten names with stale inputs and an outstanding count
with up to 30 task keys and statuses in My work order. Long names can
shorten these lists. More than 30 open tasks also trigger a count of
waiting tasks. The client sees
the review point, the count of new items and up to ten entries with
keys, versions, save times and attention labels. A question from a
day view includes that day's own index with the same limit. Each index
indicates whether it’s partial. BRN tells the client
whether it has the complete list of names. Search can reach older
records. It returns up to 40 ranked results at a time. When there are more,
the client can repeat the query using the next offset. The search, links
and reads in one question all refer to the same revisions, even if a
new file arrives while the client is working.
A source changing later cannot redirect an earlier citation. A missed
record can still change an answer.

When a client opens an outdated note, BRN also points
to up to twelve newer sources by name and version. These may be several
steps back in the evidence. The client must open a source to see its text.
In a restricted chat, only corrections inside the selection are visible.
If the correction is outside the selection the client gets the stale flag.

An open record can also identify up to twelve of its direct sources in
the selection, with recorded versions and any page numbers inspected.
This works even when the record has no link in the text. A hint gives
the client a way to investigate. It does not count as reading a source.

In Library questions, opening a source also lists up to twelve current
records that used it as evidence. This includes indirect dependencies
through older summaries. The list is frozen at the start of the question.
The client has to open each record to read its contents. Project and
selected chats receive no library-wide list.

For a restricted chat BRN sends the question and selected keys. When the
encoded names exceed 2 KiB, BRN sends a count and up to twelve names
that fit. Both clients can search and read
the selected snapshots. When an agent reads a note, it also sees the names
of other selected notes that link to that version. It must open each one
to read it. A backlink from an unselected note stays private.

After a turn, BRN checks the opened revisions locally. If a newer revision
exists or the underlying evidence is stale, the answer includes a warning.
Press **l** on the response to open the exact versions the agent read.
The list comes from BRN's record of successful reads. A reference in the
answer alone cannot put another note on the list.

Long messages and notes reach the agent in 16 KiB parts. Adjacent parts
overlap slightly so a phrase can cross a boundary. Search identifies the
matching parts. If the agent has seen only some of them, BRN says how
many it read. Writing details record the part numbers. Local reading and
export still include the whole note.

Selecting a PDF note also allows the provider to
request its page images after reading the note. Selecting the parent email
alone grants no access to the PDF pages. BRN takes the attachment number
and source revision from SQLite. The provider cannot choose an arbitrary file.

On long reports the agent's search results include matching PDF page
numbers. A read of a multi-page PDF over 16 KiB of extracted text returns
the first page with a partial flag. The agent can then ask for one page's
text at a time. The response and writing details record the page numbers
in `parts` with `unit` set to `page`. Seeing the extracted text and
inspecting an image are recorded separately. This limit leaves your local
note and CLI search intact.
Ask to check the original image when an important table row looks unusual.

The response lists `opened` revisions and any `pages` returned. A saved
article's `sources` records inspected pages separately from the model's prose.
Selected text and images can contain private information. Tools omit local paths
and unselected input metadata. There is no automatic provider switch. Each turn
has a 12-call limit and 90-second timeout. Stop terminates the local client
and discards a pending result. It cannot retract data already sent.

`ask` never writes a note. `article AGENT KEY SOURCE...` explicitly creates or
updates a Markdown article. Updates also send the prior generated article.
Include all previous source keys. BRN validates `[[key@revision]]` citations
against opened evidence and checks for competing edits before saving.
An outdated source blocks publication until you update that source.
The agent must open every selected source, even for an unchanged article.
BRN asks the writer to keep current citations when another source
confirms the same fact. The CLI saves directly. Use the terminal preview
to check an update before applying it.
Reading extra evidence alone leaves the saved revision and its sources intact.
If an agent leaves an article unchanged while its citations are still out
of date, BRN keeps the existing article and names the evidence to review.

BRN checks simple English confirmations like “Confirmed 15 November” beside
their citations. It rejects the article if each cited source explicitly
contradicts the date or only proposes it. This narrow check skips uncertain
wording and image evidence. Check the original for other claims, competing
decisions and dates in other formats. A manual edit protects
that revision against automatic replacement. Copilot and Antigravity remain
handoff experiments.

### Try linked evidence

On macOS, launch `BRN_EXPLORE=1 brn2 tui` to let the agent look up a
subject and follow two links in one call. For example, it could open a
handbook entry, the schedule it cites and an email changing that schedule.
Ordinary search and reading stay available. Close BRN and start it
normally to return to the default tools.

The agent gets at most four passages, with a combined response limit of
8 KiB. Each passage identifies the record, version and connection. An
excerpt still needs a full read to establish coverage. A reply can be an
acknowledgement. Check the wording before treating it as a correction.
The [comparison](tests/eval/EXPLORE.md) explains what has been verified
offline and what still needs testing with each client.

### Check an article

Press **Esc** after a saved answer to return to the article. Press **F**
on the article, its Sources view or a revision in History. Check the
reviewer and the original source list. **F1** opens the reviewer picker.
**Enter** starts a fresh, read-only turn. **Esc** cancels before sending.
Each check uses the chosen account and may consume quota. Nothing runs
automatically when you save.

Two summaries can repeat the same mistake. When BRN knows about evidence
behind a summary, click **Include originals** (**t**) to review the longer
list before sending. **Direct only** switches back. Each new check starts
with direct sources. A deeper check uses the saved versions all the way
back, including the PDF pages used by the summaries. This may give the
reviewer access to additional private material. Check the names first.

Replies imported after the article was saved sit outside both checks.
BRN flags those separately in the preview and in the result. A clean
check means the reviewer found no issues with the recorded evidence.
Read any later replies before relying on the article today.

```sh
brn2 fact-check kiro Status
brn2 fact-check codex --effort high Status 1
brn2 fact-check codex Status --trace
brn2 sources Status 1
```

The reviewer receives the displayed article and can open the exact source
revisions used to write it, including PDF page images. Current marks and
other links cannot expand the selection. BRN asks the reviewer to recompute
figures and cite evidence for contradictions and unsupported claims.
With `--trace`, `checked.traced` counts all distinct source revisions
included in the check. Skipping one makes the check incomplete.
**l** opens the actual evidence list and **v** cycles inspected images.

After an edit, **Check citations** means a numbered reference falls outside
the saved evidence or a source lost its citation. Click **Sources** to see
which one, then **Edit** to repair it. This works offline. Ordinary links
like `[[Travel]]` can still point anywhere. The CLI lists any problems under
`citation_issues` in `sources`.

`checked.status` is `no_issues` when both the citation check and reviewer pass,
`findings` for a report to read, or `incomplete` if a source, numbered
text part, PDF text page or required image was skipped. Required images
include pages without extracted text even when the writer skipped them.
If you see an incomplete check on a long report, open the unread pages.
`checked.current` says whether the article and
its evidence were still current at the end of the check. It is `null` if
BRN couldn’t verify the versions. A **Historical check only** message
flags newer evidence, even when the original article passed.
An older article can agree with its original sources and still need updating.
The reviewer can miss a mistake or flag a reasonable inference. Checks never
edit articles, change their sources or clear attention.

### Inspect writing history

Press **d** on an article or browse with **h** and **[** or **]**, then
press **d**. This view works offline. Starting in 0.2.0-rc.5, each new generated
revision stores the BRN version, client, route, model, effort, the exact
[writing skill](src/knowledge/article.md), BRN's client and evidence
instructions, and the available tool definitions. The short IDs identify
the instruction set and writing skill independently. `sources KEY [REV]`
returns the full text and SHA-256 IDs in `provenance`.

Development builds can share a version. **Writing details** and
`brn2 doctor` show the Git revision when available. `-modified` means
the source had local changes at build time. An archive without Git
metadata reports `unknown`. When you keep a chat answer, BRN records
the original answer's build separately from the one that saved it.

The record covers BRN's instructions. It excludes private provider
instructions, the owner's prompt and client transcripts. A restore keeps
the original `written_revision`. An unchanged answer leaves the record
alone. A manual edit has no agent attribution. Earlier generated articles
show `provenance: null` and can still be checked.

## Replay an investigation

The [scripted investigation](tests/investigate.rs) starts with a question about
a supplier. Search finds possible sources. One read can open several keys.
The test limits both tools to four fictional notes and probes a private note
by search and by key. Only the test driver can save. It checks the citations
against opened revisions, reopens the draft and tries a stale update.

```sh
cargo test --frozen --test investigate -- --nocapture
```

The [live journeys](tests/investigate.rs) use both official clients on macOS
and exercise native cancellation in Codex. These checks use subscription quota.

```sh
cargo test --frozen --test investigate -- --ignored --test-threads=1 --nocapture
```

See the [full plan](PLAN.md) and [next experiment](PLAN.md#next-change).

## Design notes

- [OpenAI's harness engineering experience](https://openai.com/index/harness-engineering/)
  informed the short guide and isolated workspaces. Each test can run alongside
  another checkout without sharing a personal library.
- [Cargo's integration test support](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#integration-tests)
  gives tests the path to the compiled binary. This keeps local verification
  and CI on the same entry point without installing the app.
- [Anthropic's evaluation guide](https://www.anthropic.com/research/demystifying-evals-for-ai-agents)
  distinguishes an agent's claims from the resulting state. Tests read back
  the saved text even when the command reports success.
- [FreeHand](https://microsoft.github.io/FreeHand/) motivates trying fewer tools.
  Its results vary by model, so compare on actual knowledge tasks.
