# BRN 2 plan

**One owner, one Mac, terminal first.** Keep the experiment small enough that a coding agent can make a change, see it work and catch a regression in the same session.

**Where to resume.** Run [the terminal demo](README.md#try-the-full-screen-terminal) to compare a draft with updated evidence. Use [Send to BRN captures](README.md#import-send-to-brn-captures) and [PDF extraction](README.md#read-an-attached-pdf) for evidence. [Codex and Kiro](README.md#agent-access) can investigate selected notes and write cited articles. Copilot and Antigravity remain test clients. Keep the desktop app parked.

You can change models, close conversations and replace the interface without losing what you learned or the work you have in progress.

The first version earns its place by helping you pick up something you last thought about a month ago. You should be able to ask what changed, see the evidence, make a decision and get a useful draft in one sitting.

## 1. Start with one complete experience

Open BRN in Terminal. Drop in a supplier report and an email. Ask what changed since the last review. The report confirms delivery on 22 November. A supplier requests 15 November. BRN keeps the distinction between a request and a commitment, cites both and asks whether you want to move the date.

You say, “Keep the 22nd and draft a reply.” BRN saves the decision and the draft. It asks no further permission for that instruction. The draft stays unsent. Close the app, switch agents and ask what remains open. BRN should know what you decided, why, and that the supplier still needs a reply.

The hard part is what happens a week later. When you change the date again, BRN should flag the old draft and offer to update it. When you ask what you knew last Tuesday, it should still be able to explain the earlier decision.

## 2. Keep the product small

- **Memory** holds readable Markdown articles, retained evidence, confirmed decisions and preferences you can inspect and correct. Keep original files in their existing locations. Retain the text and figures needed for later verification, mark incomplete imports and link to exact source versions.
- **Work** opens on a current brief, relevant documents, a draft and outstanding commitments. Conversations are available when you need the reasoning behind an outcome. Use ordinary notes for briefs. Give commitments their own status so closing a chat cannot complete a task.
- **Attention** shows decisions, conflicts and failures that need you. Routine changes belong in a quiet, undoable history. An empty attention list is a good outcome.

Use `brn2` during development. Build an interactive prompt, scriptable commands and JSON output over the same Rust services. The terminal needs capture, search, resume, inspect sources, change agent, review changes, Undo and Stop. Stay in Terminal until the owner has used it for daily work and asks to start the Mac app. The separate Send to BRN menu-bar helper supplies input files.

The opening view should answer “What needs me?” and “Where did I leave off?” Show a short list of decisions and recent work with a place to type or drop a file. Keep model choice, sources, changes and detailed activity one command away. A routine batch of reports might produce a single finding or none.

A project brief should distinguish what someone reported, what you confirmed, when it took effect and what remains uncertain. Preserve the reason for a correction. The date a file arrived cannot decide which rule applies. Eventually you should be able to ask “Which assumptions behind this decision have changed?” and follow the answer back to the original evidence.

Exclude teams, invites, user roles, shared ownership, branch management, collaboration queues and server administration. Keep working offline for local reads, writing, search and recovery. Online agents still receive the context you authorize.

## 3. Storage decision

**Keep SQLite as the sole authority for notes and history.** A save checks the target and the inputs it relies on, then writes a revision in one transaction. Keep Markdown as the readable content format. Build search from accepted notes. Future exports should be ordinary files, with explicit import against the last observed revision if edited elsewhere. A restorable backup must include history.

### Why SQLite won

We ran the same six offline CLI and [supplier handoff](tests/handoff.rs) tests on a Mac using three disposable builds based on `525fb13`. Only the storage code changed. Both Git variants used one local branch with Markdown files and per-file revision counts. All three builds passed, including stale inputs and overlapping restores. The difference appeared when another process edited a file or stopped a save.

| Experiment | SQLite | Git with editable Markdown | Git with a private checkout per save |
| --- | --- | --- | --- |
| Owner changes the decision before save | Saving an edited copy through BRN invalidated the pending draft. | A dirty file check caught the edit. The owner had to commit it before BRN could read it. | Publishing the owner's commit advanced the branch and blocked the stale save. |
| Owner edits after BRN checks revisions | The transaction held the writer lock. A retry against a changed target failed as stale. | An editor could change the decision while the old draft still committed. Editing the target in that window lost the owner's text. | The local push failed and preserved the owner's edit. Even an unrelated commit rejected the draft. |
| Kill the process before publication | After the insert and before commit, reopening returned the last saved revision. Retry worked. | After staging and before commit, the file differed from history. Reads blocked until we reconciled it. | After the private commit and before push, reopening returned the last saved revision. A scratch checkout remained. |

A test-only pause made each interruption repeatable. The file edit race is a property of the prototype. Git could handle it with more coordination. The private checkout avoided the overwrite but gave up direct editing of one live folder and required handling branch conflicts. That cost buys little for one owner.

We also restored a SQLite backup and local Git bundles into fresh directories, recovered earlier revisions and rebuilt disposable FTS5 indexes from current notes. These checks used external test tools. The CLI now searches current notes directly. The [backup and recovery commands](README.md#back-up-and-recover) now use SQLite snapshots. We removed both Git prototypes and kept a [rollback and retry test](tests/cli.rs) that injects a failure after insertion.

The same transaction now stores the direct inputs named on each save. A read checks the text and its inputs in one SQLite snapshot. Restore copies the original input revisions along with the text.

## 4. Remove routine approval work

One owner means one person can grant standing instructions. The remaining questions concern your own work, what leaves the Mac and which actions are reversible.

| Situation | Default behavior |
| --- | --- |
| Agent updates ordinary knowledge | After you enable maintenance, save quietly and show one undoable change. Keep Review First available. |
| You explicitly request a specific edit | Apply it within the scope of that instruction. Ask only if the target or intended outcome is unclear. |
| New evidence disputes protected writing or a decision | Keep the accepted text and show the disagreement with citations. |
| A document or agent asks to share private material or act externally | Require applicable owner authorization. A source cannot grant permission. |
| You edit or press Stop while a run is active | Preserve your typing. Reject late writes. Recompute affected work or show a comparison if intent is unclear. |

Use one internal save operation for ordinary edits. BRN remembers what the agent read, checks relevant versions immediately before saving and records what changed. No version numbers, candidate IDs or retry mechanics in everyday conversation. Reserve saved proposals for work that actually awaits review. Undo creates a new change and preserves later edits. If Undo overlaps your writing, show the affected passage.

## 5. Connect the subscriptions you actually use

Start with one selected agent and model. Keep the sign-in with each official client. Make account, model, route and failure visible. Never silently change account, model or billing route. A local sign-in alone does not establish access to a model.

| Agent | Initial connection |
| --- | --- |
| GPT through Codex | [Codex App Server](https://developers.openai.com/blog/codex-as-a-platform) |
| Kiro | [Kiro CLI over ACP](https://kiro.dev/docs/cli/v3/acp-migration/) |
| GitHub Copilot | [Copilot CLI over ACP](https://docs.github.com/en/copilot/reference/copilot-cli-reference/acp-server) |
| Google Antigravity | [Official Antigravity agent over ACP](https://antigravity.google/docs/cli/acp/) within [Google's usage conditions](https://antigravity.google/docs/faq/?authuser=1) |

The Agent Client Protocol (ACP) lets BRN talk to an agent. Where supported, the Model Context Protocol (MCP) lets the agent call BRN tools. Give each session only the scoped context and tools required for its task. Verify native tools, inherited settings and file access independently. A restricted BRN tool cannot contain a separate vendor shell. Keep unqualified integrations on synthetic data.

Use earlier BRN bridge experience to guide tests. Bring over individual components only when a specific experiment needs them. Keep this repository independently buildable. Add Antigravity as an official agent that takes a complete task and carries it out. Google prohibits repurposing it as a raw inference proxy. Keep Rig behind adapters where it saves work. Borrow [Pi's separation of responsibilities](https://github.com/earendil-works/pi). Defer writing a second agent loop until a direct model connection has a demonstrated advantage.

### One selection, two kinds of integration

Start with one default agent and model. A switch opens a fresh session with the current brief, relevant evidence and unfinished work. A vendor agent keeps its own execution loop. Let its official client handle sign-in, model availability and tool requests. BRN owns the work across sessions. A failed connection should name the selected agent and the failure, leaving the draft intact.

If direct model access later earns a place, let BRN drive that loop. Keep provider-specific streaming, authentication and continuation state in the adapter. Compare a lower-level Rig client with a direct implementation on the same fixtures before choosing. Exercise interrupted streams, malformed calls, expired sign-in, usage reporting and cancellation. Introduce a separate research or review role only when it measurably improves a recurring task. Start with the same tools and narrower access.

## 6. Give the agent room to think

Borrow [FreeHand's](https://github.com/microsoft/FreeHand) short instructions, visible resource budget and freedom to choose an approach. Start with two operations, **investigate** and **save**. In the first experiment, vary how the agent investigates. Keep the same save operation throughout.

1. Use a small menu of structured search and read operations as the baseline.
2. Offer a scoped, read-only SQL query with exact article and source opens.
3. Offer isolated Bash with discoverable `brn2 help` commands, branching and filtering. Keep the personal shell, unrestricted database and owner CLI outside it.

Let the agent discard intermediate results from its working context where supported. Preserve the actual conversation, decisions and sources. Add specialist guidance when repeated failures show what is missing.

Earlier exploratory work suggested that Bash could save tokens on some retrieval questions. It was rarely needed for routine writing once a query and document reads were available. Treat these observations as hypotheses. Test retrieval and writing separately. Measure correct outcomes, unsupported claims, unnecessary changes, owner interruptions, time and reported usage. Compare tools within each agent before comparing agents.

Keep prompts short. Give the agent a goal, accessible commands, scope and a way to see remaining time and context where available. Let it choose how to investigate. The model may suggest a change or decide no change is useful. Rust performs the save and reports what actually happened.

## 7. Build in order

| Stage | Deliverable | Move on when |
| --- | --- | --- |
| 1. One working journey | Isolated Rust terminal prototype on a synthetic workspace, first scripted, then with Codex and Kiro | Complete the supplier example, restart, switch agents, recover the decision and undo an update without losing a later edit. |
| 2. Storage decision | [Completed the comparison](#3-storage-decision) | SQLite retained. Both Git prototypes removed. |
| 3. All four agents | Add Copilot and Antigravity using official interfaces | Each qualified route can identify its selected model, read permitted evidence, produce a draft, stop cleanly and report denial without switching providers. |
| 4. Smallest useful tool set | Compare the three investigation approaches on the same frozen library | Select the simplest reliable approach per task. Check private scope, stale edits, Stop and recovery independently of answer quality. |
| 5. Daily terminal use | Import, current work briefs, attention list, reliable editing, backup and restore | A restored workspace can explain earlier decisions and resume work. Repeated reports add useful exceptions without creating repetitive notes or reviews. |
| 6. Mac experience (deferred) | Native reading, writing, inline evidence, comparisons and explicit document export | The desktop and terminal can resume the same work and preserve drafts across interruptions. |

Keep BRN 1 intact throughout. Use synthetic fixtures to verify isolation, Stop, recovery and restore. Defer scheduled maintenance, extra agent roles, vector search and graphs until a recurring need justifies them.

### What comes later

After the terminal proves useful, focus the Mac app on long documents, typography, search, passage comments, cited answers, comparisons and draft recovery. Use the same Rust services from the terminal and desktop. Preserve tables and figures in full imports. Export documents, presentations, spreadsheets, PDFs and HTML only when requested. A prepared reply stays a draft until there is evidence of delivery.

## 8. Make each experiment easy to verify

Stay in one Rust package until a real dependency or testing problem justifies a split. Keep command handling in [main](src/main.rs) and accepted note changes in [notes](src/notes.rs). Give a new behavior a small observable example. Prefer extending [the existing CLI tests](tests/cli.rs) to building another test framework.

- Run `./check` from a clean checkout. After dependencies are available, `./check --offline` runs the same checks. See [the README](README.md#verify-a-change) for a single journey with its command trace.
- Use isolated temporary workspaces and fictional evidence. Inspect stored results after restart. A successful answer from a model cannot prove that a change was saved.
- Keep provider simulations deterministic and account-free. Exercise real clients separately with synthetic tasks. Record which behavior was simulated and which was observed. Keep credentials, raw traces and personal notes out of the public repository.
- When a defect escapes, add the smallest example that catches it. If two approaches work equally well, keep the easier one to understand and delete the other.

## First experiment

[The supplier journey](tests/handoff.rs) uses the same workspace operations for scripted and live participants.

1. Save a fictional report confirming the 22nd and a later request for the 15th. Record the owner's decision to keep the 22nd with its reason and source references.
2. End the first process. Have a second scripted participant build an unsent reply using only the reopened workspace. Verify the date, evidence, reason and open commitment.
3. Repeat with the owner moving delivery to the 30th after the second participant read the decision. Verify that BRN flags or declines the outdated draft even though its own text was untouched. Keep an unrelated note editable.
4. Reopen and verify the owner's newer decision survived. Restore an earlier draft as a new revision. Confirm the later version remains available and nothing was sent.

The [handoff](tests/handoff.rs) checks both ways a draft can become outdated. An edit before save blocks the write. An edit after save leaves the draft intact and adds a warning on the next read. The owner sees which revisions changed. The scoped investigation tool gets only a stale flag so it cannot reveal private input names.

## Four-client experiment

We ran [the live handoff](tests/handoff/live.rs) from Codex to Kiro and from Copilot to Antigravity, then reversed both pairs. Each client recorded a decision, wrote a draft and revised it after the date changed. BRN reopened the results in fresh processes. Each client reported the requested model, declined an unavailable model and stopped during a separate turn without changing the saved draft.

This establishes a baseline for fictional prompts. The test supplies the evidence. A macOS rule blocks direct access to the test workspace, with separate read and write probes. It leaves the rest of the Mac outside that rule. Stop kills the local client process group. The separate investigation below exercises native cancellation and agent-selected evidence with Codex. Keep all clients on synthetic data.

## Investigation experiment

**Keep search and batched reads for supplier questions.** The [fixture](tests/investigate.rs) contains a superseded report, a corrected delivery report, an owner decision, a later supplier request and an excluded personal note matching the same keyword. The [live agent](tests/investigate/codex.rs) gets the question and tool descriptions. It has to find the dates itself.

We tried each approach twice with Codex `gpt-6.3-astra`, the same question and a 12-call limit. All eight runs cited the three correct revisions, distinguished the confirmed 22 November from the requested 15 November and drafted the agreed date with its reason. Reopening verified the saved text. After an owner edit, the same save path rejected a stale update.

| Tools | Calls per run | Reported total tokens | Elapsed seconds |
| --- | --- | --- | --- |
| Search and one key per read | 4 / 4 | 2,639 / 2,639 | 14.8 / 13.0 |
| Scoped SQL and read | 4 / 5 | 3,271 / 4,188 | 13.5 / 16.2 |
| Isolated Bash | 2 / 2 | 1,541 / 1,549 | 9.3 / 11.2 |
| Search and multiple keys per read | 2 / 3 | 1,493 / 2,184 | 10.5 / 11.0 |

Bash combined several opens in one call. Letting the structured read accept multiple keys captured much of that benefit with a smaller interface. The temporary shell used a read-only `brn2` function over synthetic notes. SQL queried an in-memory copy of the allowed rows. We removed both prototypes. Two trials on one small task tell us little about large libraries, other agents or aggregation questions. Revisit those tools when a real task warrants it.

[Replay the retained tests](README.md#replay-an-investigation). The driver limits search hits and checks every key before opening a batch. It uses observed revisions for the save. An account-free test probes the private note by key, in a mixed batch and by search. A separate live test interrupts Codex on a tool request and verifies the draft is unchanged after exit.

## Daily terminal use

The [daily journey](tests/daily.rs) imports a report, ignores an identical copy and flags affected work when the source changes. The owner can inspect the original evidence, recover a backup into a clean workspace and keep working after the original file disappears.

The [interactive prompt](README.md#work-interactively) opens on the brief, attention and recent work. An editor writes to a working copy. A changed input or competing edit blocks the save and leaves the copy available. Export creates a new file explicitly.

The early [Mac prototype](mac/) is parked. Keep changes and verification focused on the terminal.

### Search before adding longer documents

Keep literal search for now. On 5,000 synthetic supplier notes of about 10 KiB each, the release CLI took 148–155 ms per search (six queries, median of five fresh processes each). The fixture included order codes, dates, punctuation and Estonian names.

We compared ordered keys and revisions on 26 literal queries against two temporary contentless FTS5 indexes in SQLite 3.50.4. Both indexed lowercased keys and bodies and used quoted phrases. The default `unicode61` tokenizer differed on 12 queries. It missed `22 Nov` in “22 November” and matched `Oslo-Tartu` against “Oslo–Tartu”. A case-sensitive trigram index agreed on every query of at least three characters. It missed four shorter queries including `22` and `OÜ`. It also added 84 MiB to a 59 MiB database after optimization, compared with 8 MiB for `unicode61`.

If larger imports make search slow in daily use, try trigrams for longer queries and keep the scan for short ones. Check real document sizes, update costs and backup time before keeping an index.

### Send to BRN capture

Send to BRN is a separate menu-bar helper. Its Outlook path publishes one EML containing whatever MIME data Outlook supplied. Its Teams path publishes Markdown. In a temporary copy of the helper, two passes through validation and the inbox writer produced one file for a fictional order. The CLI imported it and recovered both the email and embedded PDF byte for byte from a backup. This exercise started with MIME bytes and did not drive Outlook.

[The inbox tests](tests/email.rs) cover repeats, changed attachments, interrupted saves, failed decoding, retry and recovery. BRN keeps originals in SQLite, exposes searchable email text and attachment names, and leaves incoming files alone. Keep real captures out of fixtures and provider experiments.

### PDF evidence and articles

With the [two-page fixture](examples/order.eml), Poppler kept the table columns aligned. Both PDFKit and Poppler missed the checked box and the text on the scanned page. The [PDF journey](tests/pdf.rs) keeps the original in SQLite and makes a separate searchable note. Inspect page images on demand. A page may need visual verification even if it has text.

Codex and Kiro can investigate the same snapshots. A read-only answer stays in the terminal. An explicit article request checks citations against the revisions actually opened and rechecks the target and sources before saving. The [article journey](tests/knowledge.rs) covers concurrent edits. We also used Codex to create and refresh a fictional delivery article, then Kiro to revise it after a request changed.

### Reading PDF pages with Codex and Kiro

**Keep searchable text and let the agent request individual pages.** In a temporary build we ran Codex (`gpt-6.3-astra`) and Kiro (`claude-opus-5.5`) on three fictional emails with PDF attachments. We used the [sample](examples/order.eml), a second two-page report with different answers and a sparse 50-page report with an index. No real mail went to either provider.

Ask for the requested and confirmed dates, total units, cost with arithmetic, checked transport mode and gate on the scanned addendum. Require a citation to the email or PDF page and “unknown” for missing evidence. For the sample, check for 15 and 22 November, 48 units, 28 × 20 + 20 × 10 = 760, Ferry on page 1 and gate 7 on page 2.

| Evidence available | Codex facts | Kiro facts | Mean seconds, Codex / Kiro |
| --- | ---: | ---: | ---: |
| Selected email and PDF text | 12/18 | 12/18 | 14.8 / 11.3 |
| Original EML, isolated Bash and PNG viewer | 18/18 | 18/18* | 20.3 / 20.9 |
| Selected text and a page image tool | 18/18 | 18/18 | 16.3 / 15.8 |
| Same tools with the text-first instruction below | 18/18 | 18/18 | 14.2 / 14.5 |

\* Kiro wrote 1,760 in one answer and corrected it to 760 at the end. We scored final facts and checked sources by hand. Both agents consistently marked the checkbox and scan unknown on text alone. With Bash, both used Python to unpack the email and Poppler to extract text and render pages. The viewer let them see the marks.

> Read the extracted text first. Only open page images for facts that the text leaves unresolved.

On the indexed report both agents initially opened pages 1, 13, 37 and 49. With that instruction Codex opened just the checkbox on 37 and scan on 49. Kiro also checked the table on 13. Both got 75 units, 879.50, Rail and delivery gate 12B, distinguishing it from visitor gate 4. Codex reported 39,813 tokens before the instruction and 16,400 after. Kiro reported 0.796 and 0.699 credits respectively. These units are provider-specific.

Each combination ran once per report, 24 live turns in total. Times include client startup and any agent-run extraction. BRN's one-time import and extraction took 41–70 ms separately. The cases share a task and two share a layout. Treat timings as observations. The experiment used temporary page and shell tools.

### Mac terminal release candidate

The [terminal workflow](GETTING_STARTED.md) now processes standalone PDFs, email attachments and forwarded attachments locally. The watched inbox runs while the TUI is open. An interrupted extraction resumes from the stored original on the next launch. Repeated scans protect local edits and restored revisions.

On an explicit question or article request, the client can request page images from a selected, opened PDF. BRN records the actual revisions and pages. Press **v** in an answer or saved article's sources to inspect those pages. A source change also flags dependent work further down the chain. The [live results](tests/eval/RESULTS.md) include a two-way article handoff and a visual check with both clients. Keep Codex as the default. Check claims against the evidence before relying on them.

Run [the release check](check-release) on a Mac. It exercises setup, automatic capture, an interrupted processor, a restart, updates, backup and recovery in temporary libraries. The 100-home exercise uses one machine. It cannot measure usability across a hundred people.

## Next change

Try the [first-run guide](GETTING_STARTED.md) on a second Mac with a separate user library. Check a fresh installation, the Send to BRN folder, a new scanned document, a changed attachment and a restore without the original folder. For a public prebuilt download, sign and notarize the universal binary with an Apple Developer ID and test the downloaded archive. Keep the separate GUI deferred.
