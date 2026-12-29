# BRN 2 for Mac

BRN keeps your notes, email, PDFs and tasks on your Mac. If you have the
Mac package, you can start by double-clicking a file in Finder.

- **Try BRN 2 0.7.0-dev.command** starts a fresh, fictional North Pier library.
- **Open BRN 2.command** opens your own library and watches its Inbox.

Keep the files in the package together. Both open in Terminal. Click
the controls or type in the prompt. No provider account is needed to
browse notes, catch up, manage tasks or record a delivery.

## Move around

Click a tab or press **Ctrl+P** followed by its number. The same menu
works in **1 Ask**, **2 Catch up**, **3 My work** and **4 Library**.
Start typing an action in the menu to filter it. **Esc** closes it.
**F4** searches the current view. BRN keeps your question while you
browse. To discard the entire question, choose **Ctrl+P → Clear draft**.
**Ctrl+C** asks before discarding drafts on quit. **Esc** cancels the quit.

## Add your first note

Open your own empty library. Paste “For the pier visit, bring a badge and
meet at gate R13.” Click **Create note** or press **Ctrl+S** to review it
locally. The first line suggests a title. Type **Visit guide** in **Title**
to replace it and check the **Body**. Click **Save** to return to Ask or
**Esc Back** to return to the draft. If you changed the review form, BRN asks
before discarding those changes. Both actions work offline.

After saving, type “What should I bring?”
Click **Visit guide** to check the note
and press **Esc** to return to the question. Click **Setup** to check
which clients are installed. Click **Send** when you want an answer.

If you forget the note’s name, click **Find in notes** while typing.
Search for “gate R13” and click the matching passage. In a project
you’ll see only its notes. Click **Quote passage** to include the line
in your question, or press **Esc** to return to the draft without it.
You can remove the quote or edit the question before sending.

## See what changed

1. Double-click **Try BRN 2 0.7.0-dev.command**. Click **Catch up** above
   the question. You can also click **What changed since I last checked?**
2. Click **Port notice**. The old ferry time was 23:10. The new one
   is 22:40. Click **Back** to return. You can leave a question in the
   box while you look around. In **Catch up**, ↑ and ↓ choose a change and
   **Enter** opens it. Press **Tab** to edit your question or **Shift+Tab**
   to browse again. While editing, **Enter** sends your question.
3. If you have a long list, click **Find** and type a name or a few
   words from a preview. Click **Mark reviewed** when you’ve seen
   enough. This marks the whole list, including items below the screen.
   New arrivals stay new. The printer task and other work stay open.
4. Click **Undo review** to get that list back. **Today** and
   **Yesterday** let you browse what BRN saved on each day. The date
   inside an email can be much earlier. **Back to chat** returns to
   your question.

In your own library, only **Mark reviewed** moves your review point
forward. Your first list includes changes since this upgrade and tasks
already due. Older notes with unknown save times stay in the library.
No sign-in is needed for these steps.

With an agent connected, open **Port notice** and click **Quote change**
to add the old and new lines to your question. Type “How much earlier
is the last ferry?” Check the draft, then click **Send**. You can also
remove the quote before sending. The client can read all current notes
in **All notes** scope. It gets earlier wording when you include it in
your question.

## Install

This build supports Apple silicon and Intel. The packaged binary
has an ad hoc signature and has not been notarized. If macOS blocks a
downloaded binary, build from the [source repository](https://github.com/ewq100/brn2)
with Rustup and the Xcode command line tools. The same installer works in
the source checkout.

Install Poppler for searchable PDF text and page images. On Apple silicon,
[Homebrew](https://formulae.brew.sh/formula/poppler) offers `brew install poppler`.
On Intel, [MacPorts](https://ports.macports.org/port/poppler/) provides
[Intel packages](https://packages.macports.org/poppler/) via `sudo port install poppler`.
Run `brn2 doctor` after setup to check for `pdftotext` and `pdftoppm`.
Notes and email capture also work without them.

```sh
./install
export PATH="$HOME/.local/bin:$PATH"
brn2 doctor
brn2
```

The installer puts the command in `~/.local/bin`. Pass a different binary
directory as its only argument if you prefer. The export affects this
Terminal session. You can also launch `"$HOME/.local/bin/brn2"` directly.
For upgrades, back up your library, quit BRN and run the new installer.
The installer replaces the command and leaves the library alone.

## Start with a question

Run `./demo` from this folder to try North Pier Cinema in a temporary
library. The demo prints a command to reopen it when you quit. Launch
`brn2` for your own library. Opening either starts no agent.

Type or paste immediately. The other suggested questions fill in a draft.
Sign in through the official Codex or Kiro client to send a question.
Click the agent name below the draft to choose a client. You can also
press **Tab** twice from the draft and **Enter** to open the picker.
**Esc** cancels. **Enter** in the draft sends. The default **All notes**
scope lets that client search and read all current notes and inspect PDF
pages. **Ctrl+O** limits access to a note or selection. Click
**All notes ▾** → **New project**, select **Programme** and **Port notice**,
then click **Next** and name it. Choose **Save and open**. A project
remembers the list. Earlier chats keep their own lists. Choose **All
library notes** to return to the whole library. A scope change starts fresh.

Try “When is the last ferry?”, “What was it before?” and “Could we do
20:45?” Click a source label like **↗ Port notice v2** to read the version
the agent opened, or use **Ctrl+L** and **Enter**. Try **Find here**
to look for a word inside the source. If there’s a **Newest** button you
can compare a later version. **Esc** goes back one step at a time to the
conversation. At 120 columns or wider, keep the answer beside its evidence
and click **Compare** to check changes. Click **Resume chat** to
continue typing. **Ctrl+X** stops a turn. **Ctrl+P** lists actions.

**History on** means BRN keeps completed exchanges locally. Click **Chats** and
type words from an old answer. If you remember separate clues, choose
**All words**. Choose a match, inspect its sources or ask
“Is that still true?” Click **Latest** to return to the end of the chat.
**Ctrl+D** starts over. **Ctrl+T** starts a fresh temporary conversation,
which BRN keeps only in memory. Provider retention still applies. Recent
questions and answers go to the client you choose on the next send.
In a saved Library chat, BRN may remember a preference you state.
Document changes still need your approval. **Ctrl+C** quits.

## Save a decision or a preference

Try sending “I like a quiet carriage on longer trips. Which train should
I take?” If BRN remembers your preference, click **Remembered** below the
answer to see exactly what it saved. Open **More → Memories** to see
your words and their origin or choose **Forget** to withdraw a fact.
BRN skips the memory and linked answers when sending context to an agent.
The earlier chat and note history remain available locally. **Temporary** keeps
new statements out of memory. For an important decision, you can always
save the wording yourself.

Type “I prefer the train to Riga.” Click **Save as note** above
the draft or press **F9**. Name it “Riga travel” and check the wording.
Choose **Save** or **Save & pin**. Pinning reminds the agent about the
note by name on future Library questions. Manage pins in **More → Pinned notes**.
Ask keeps your draft unsent. Click **Library** to read the saved note.
You can also click **Save my words** above a message you’ve already sent.

In a new **All notes** chat, ask “How do I like to get to Riga?”
The note is searchable there. An existing project keeps its original
list until you change it. To correct the note, click **Library**, then
**Edit**, change the text and click **Save**. **History** keeps the
previous wording. Press **u** to undo the last saved edit.

## Keep an answer

Click **Keep** beside a useful answer. Enter a **Title** and press **Tab**
to edit the **Body**. Leave citations beside the claims they support.
Click **Save** to keep the article and return to your draft, even in a temporary chat.
Click **Library** to read it. **Cancel** leaves the answer in chat.

If a later email corrects the answer, reopen the saved conversation in
**Chats**. Press **Ctrl+L** to inspect the reply. With an empty prompt,
click **Recheck** to prepare a follow-up. BRN follows email headers
even when the subject changes.
A project chat can only check the notes in its saved selection.

The original answer stays in the conversation. To revise the article,
open it in Library, choose **Update article** and use **Choose sources**
to include the reply. Review the proposed wording before applying it.
**History** keeps the previous wording.

## Try a change

In the North Pier demo ask “Change the advertised start in the Programme
to 20:30. Leave the other wording alone.” Click **Review edit** or press
**Ctrl+Q**. You can press **e** to adjust the wording, **Tab** to add a
reason and **Enter** to review. Press **a** to apply or **Esc** to leave.
Then ask “Has it been sent to the printer?” Look for the printing record.
Saving a new time leaves the delivery task open.

To try this offline, press **Ctrl+E**, choose **Programme**, type
`21:00` and press **Enter**. The cursor lands after the time. Backspace
five times, type `20:30` and press **Enter**
to compare and **a** to apply. **Ctrl+Z** shows the undo. Press **a** to
restore the prior text as a new revision. If another edit arrived, BRN
shows the conflict and leaves the newer version alone. Even in temporary
chat, applying an edit changes the document.

## Try My work

1. Click **My work** above the question. **Mine** shows what you owe.
   **Waiting** shows who owes the next step and when you plan to follow up.
   In the demo, Lina is handling the two remaining transcripts.
2. Click **+ Add**. Type a next step. Leave **Waiting on** empty to take
   it yourself, or enter a name. Click **Tomorrow**, choose a document
   if you need one and click **Save**.
3. In the demo select **Open** and click the printer task. Click
   **Record done**. Check the programme version and describe a fictional
   handover, or choose an email receipt. You can search by sender or
   subject. **View evidence** lets you read it before you click **Save**.
4. Open **Closed** to see completed and cancelled tasks. If a linked
   document or receipt changes, the task returns to **Review**. Click
   **Compare** to check both versions, then **Correct** or **Reopen**.
   **History** keeps earlier records. Click **Back** to return.

You can also ask “Track a task. I’m waiting on Mira to approve the credits.
Follow up tomorrow.” Click **Review task**, change anything you need and
click **Save**. In a temporary chat, **Save** still puts the task in
your library. The conversation remains temporary. BRN never emails anyone
or schedules a reminder. A record of sending alone cannot establish receipt.

**F2** opens My work and returns. **Esc** opens the library from chat.
**Q** brings you back to the conversation. Open the library before trying
the order below.

## Try one order

1. Press **i**, type `examples/order.eml`, and press **Enter**.
2. Press **/**, type `22 November` and press **Enter**. Open the PDF note.
   Page 1 shows a marked transport mode. To see the scan on page 2, press
   **p**, type `2` and press **Enter**. Press **v** for the whole PDF.
   Preview opens temporary copies. Edits there leave BRN intact.
3. Press **Esc** to leave search. Mark the email and PDF with **Space**.
   Use **@** to jump to either note. A marked PDF allows access to its page
   images. Marking the email alone shares its text and attachment names.
   On narrow screens, look at the number after `-pdf-` to distinguish
   attachments. Check the full names and versions in the prompt before
   sending. **Ctrl+O** changes the selection.
4. Optionally sign in to the official Codex or Kiro CLI. Press **a**,
   use **F1** to select a client and ask “Which date was requested, which
   was confirmed, and what are the vehicle and gate?” Press **Enter** to
   send. Expect 15 November, 22 November, Ferry and gate 7. Check the
   revisions and pages in the answer. Press **l** to browse the notes the
   agent opened, then **Esc** to return. Press **v** to open each inspected
   image in turn. Use **x** to stop a running turn.
5. Press **w** to write a cited article from the same evidence. Give it a
   name, then an instruction. Press **s** on the saved note to see its
   sources. Here **v** shows the pages from the revisions used for the article.
   Treat model output as a draft and verify decisions and totals.
6. Press **Esc** on the response to return to the saved article. Press
   **F** to see what the reviewer will receive. Use **F1** to switch
   clients and **Enter** to check. The check compares the article with
   its original sources and leaves it unchanged. An incomplete check
   tells you which note or image the reviewer skipped.
7. Press **d** on the article to see the writer, model, effort, BRN version
   and writing instructions. This works offline, including on an earlier
   revision in **h** history. Articles written before 0.2.0-rc.5 lack this record.
8. When a source changes, open the article and click **Update article**.
   To replace a source, click **Choose sources**. Uncheck the old note,
   check the new one and click **Review**. The writer will see the
   previous article and can open only the checked notes.
   Check the source list and click **Preview**. Review the old and new
   lines, then choose **Apply** or **Discard**. If BRN opens another
   summary first, update that one and come back to this article.

From Ask, press **F1** or choose **More → Setup**.
You can see which clients and PDF tools BRN found on this Mac.
Click Codex or Kiro before editing. Click **Effort** to pick a level.
You can also replace the model ID and effort, keeping a space between
them. **Save** remembers this pair for your library. To reset a client,
click **Reset** and **Save**. **Back** leaves your settings alone.
BRN checks the combination when you send a request. Run `brn2 agent` to see
both settings from the command line.

Drag across a passage and release to copy it. Use **y** to copy the whole
note or answer as Markdown. Click to position the cursor in a prompt and
right-click to paste. You can edit the text before sending.

While the agent works, **Esc** returns to the library and **g** opens the
result. If a request fails, check `brn2 doctor`. After a failure or stop,
keep the same notes selected and click **Edit request** on the response.
Edit your question or article instructions, switch clients with **F1**
if needed, then press **Enter** to try again.

Press **c** to capture your own note and **Ctrl+S** to save. **:** lists
commands, **?** shows shortcuts, and **q** quits. A paused capture lives
in memory until you save or quit.

Try writing `[[email-order]]` in a note. Press lowercase **l** on the
saved note, then **Enter** to follow the link. Press **l** again to see
which notes refer back to the email, including the PDF. **Esc** returns
one step. A citation like `[[email-order@1]]` opens that exact version.
Following links leaves your agent selection alone.

## Collect new documents

Press **I** to see your watched folder and the latest import report.
BRN watches the library's `Inbox` while the terminal is open. To watch a
different folder, launch `brn2 tui "/path/to/Send to BRN"`. It picks up
top-level PDF, EML and Teams captures after they settle. Hidden files,
symlinks and subfolders are skipped. The files stay where you put them.
Use **i** to import individual text and Markdown files, too.

When BRN is closed, no watcher runs. Use `brn2 inbox` for one scan. On each
launch the terminal retries unfinished PDFs and checks older imported mail
from the library, even when the inbox is empty. If processing failed, run
`brn2 doctor`, correct the tool setup, and run `brn2 process` to retry
unfinished documents or `brn2 process email-order` for just the sample.
Scanned pages need visual inspection. There is no OCR index.

## Protect your work

The default folder is `~/Library/Application Support/BRN2`. To try another
library, run `brn2 --data-dir "/path/to/test" init` and use the same
`--data-dir` option before every command. There is no sync service.

Only a question, article request or fact check starts an AI turn. Your
prompt, selected notes, requested page images and the article you update
or check can reach the chosen provider. A check uses the original source
revisions even if you have marked different notes. The provider's account,
billing and retention settings apply. Stopping cannot recall information
already sent.

Choose **Setup → Back up**. Use the suggested folder under
`~/BRN Backups` or drag another folder into the field. After **Verified**,
click **Copy path** to copy its location. To check a backup, choose
**Setup → Recover**, paste the location and choose a new folder. Click
**Open copy**. The header says **Copy** while you work there. Press
Ctrl+C to return to the original library and your unsent question.

You can also use the command line.

```sh
brn2 backup "$HOME/BRN-backup"
brn2 --data-dir "$HOME/BRN-restored" recover "$HOME/BRN-backup"
brn2 --data-dir "$HOME/BRN-restored" resume
```

Choose fresh destinations each time. Backups include the database, saved
conversations, revision history and originals. Copy the backup to another device. Recovery creates
the Inbox folder if needed. Unimported files and unsaved editor buffers
are separate. To uninstall, remove the installed command. Keep your
library and backup.
