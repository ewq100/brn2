# BRN 2 plan

**One owner, one Mac, question first.** A session that ends with an answer is a
complete success. Start typing or pasting as soon as the terminal opens. No
project picker, document selection or chat setup should stand in the way.

Keep the current Rust app, SQLite history, library, capture tools and official
Codex and Kiro clients. The library remains available for reading and editing.
Keep Copilot and Antigravity experimental and the separate Mac app parked.
See [release history](CHANGELOG.md) for what has shipped and [next change](#next-change)
for the current work.

## 1. Start with one complete experience

### Friday at North Pier Cinema

Use fictional records with real agents. Start on a blank prompt. Ask “What’s
happening?”, then “What’s the latest on North Pier?”, “What was it before?”
and “How do you know?” The answer should identify the ferry change and the
supplier’s request to credit Mira Tamm. Mention that Lina is handling the two
outstanding Oral History transcripts only when relevant. Keep these projects
distinct. Clarify genuinely ambiguous references with a short choice.

The port notice moves the last ferry from 23:10 to 22:40. The projection
sheet gives 102 minutes including credits. The site visit gives a 12-minute
walk. Test the consequences without writing anything to the programme.

| Start | Reach pier | Margin | Cinema clearance |
| --- | --- | --- | --- |
| 21:00 advertised | 22:54 | 14 minutes late | Cleared |
| 20:45 hypothetical | 22:39 | 1 minute spare | Still needed |
| 20:30 alternative | 22:24 | 16 minutes spare | Cleared |

An on-time start and no trailers are assumptions. Whether a minute is enough
is a judgment. Approval requires independent evidence. The old ferry gave
the advertised screening 16 minutes to spare. Cite each contributing source.
A recommendation, a hypothetical and a decision have different meanings.

Copy a sentence, inspect the exact port notice and return to the same draft
and position. Try 20:45. Stop here or continue into work. In the latter case,
compare the proposed 20:30 paragraph with the protected original, approve
that edit, then ask whether the printer received it. Editing the programme
cannot close the delivery task. Verify undo with and without a competing edit.

Repeat with keyboard and mouse, a narrow terminal, a restart and a change of
agent. Replace a source between questions. The earlier answer must still
lead to the revision it used. Test an unrelated record with similar wording
and one outside the permitted scope. Record what a real agent missed.

### Supplier regression

Keep the existing [supplier journey](tests/handoff.rs). A supplier requests
15 November. A report confirms the 22nd. Record the decision to keep the 22nd,
prepare an unsent reply, restart and switch clients. After delivery moves,
flag the old draft and preserve the original decision and its evidence.

## 2. Keep the product small

- **Sources** retain [originals](#email-and-attachment-imports), searchable text,
  figures, conversion gaps and the revision or page behind a claim.
- **Knowledge** is readable, editable Markdown. Use ordinary notes for project
  briefs, preferences, reasons and confirmed decisions.
- **Conversations** preserve a line of inquiry. Prior answers help resolve
  references. Recheck the underlying evidence for facts. An idea mentioned in
  a chat never becomes an accepted decision just because it was discussed.
- **Commitments** need an owner, a next step and evidence of completion when
  that distinction matters. Give them structure only as the workflow needs it.

Keep ordinary typing in the prompt. Paste into an editable draft. Click or use
the keyboard to inspect evidence and return. Dragging over text should select
it. Prefer one short answer with optional detail. Highlight missing evidence,
conflicts and how current the answer is. Omit empty categories.

Make the client and accessible scope visible before sending. Keep restricted
and private conversations separate. Opening a link cannot widen access. A
question gives no permission to alter the owner's documents. Store local
conversations separately. A short owner statement may become a visible
memory with a link back to the exchange. Explain both local and provider retention.

Keep local reading, editing, search, backup and recovery usable offline.
No teams, shared roles, server administration or blanket approval queues.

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

We also restored a SQLite backup and local Git bundles into fresh directories, recovered earlier revisions and rebuilt disposable FTS5 indexes. The CLI, Library and agent now share one search. An FTS5 index narrows candidates, then BRN checks the actual text of each allowed revision. The [backup and recovery commands](README.md#back-up-and-recover) use SQLite snapshots. We removed both Git prototypes and kept a [rollback and retry test](tests/cli.rs) that injects a failure after insertion.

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

These are experience milestones. Deliver a small usable journey, test it
with both agents and revise the next step from observations.

1. **Conversation.** Open at a prompt. Stream answers. Follow up without
   restating the subject, change clients, reopen a saved conversation, or
   keep one private. Preserve the editable question on failure or Stop.
2. **Discovery.** Start with library search and precise optional selections.
   Prove the agent can find evidence outside Recent. Test conflicting dates,
   aliases, references, missing sources and larger libraries. A project
   mention is a topic, never an access grant. Keep scope explicit.
3. **Exploration.** Open evidence from the answer, then the supporting passage
   or image. Carry drafts and positions across hops. Show calculations,
   options and temporary changes without touching the source. Start with
   ordinary answers and tables. Defer a general simulator.
4. **Work.** Take the discussion to the relevant passage. Compare the original,
   proposed text and reason for protected work. Recheck versions immediately
   before saving. Keep comments and ordinary reversible edits lightweight.
5. **Commitments and attention.** Track open work and its completion evidence.
   Add reliable change times and a last-seen point before claiming to know
   what changed yesterday or since the last visit. Keep routine background
   work quiet and make exceptions, review and Stop easy to find.

Do not turn every distinction into a table or tool. Defer scheduled
maintenance, more agent roles, vector search and graphs until a repeated
failure justifies them. Use the same terminal for daily work first.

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

The [handoff](tests/handoff.rs) checks both ways a draft can become outdated. An edit before save blocks the write. An edit after save leaves the draft intact and adds a warning on the next read. The owner sees which revisions changed. The investigation tool names corrected sources only inside the selection. Other changes yield a stale flag.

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

## Email and attachment imports

**Original import experiment.** Test recoverability without the inbox folder. A link alone cannot recover a missing PDF. The current watcher leaves incoming files in place.

1. Keep one exact copy of the EML, keyed by its content hash. Unpack embedded attachments on demand. Keep separately supplied files in their own right. Repeating an identical import should add nothing.
2. Save the original and its reference together. Verify the saved bytes before removing the inbox copy. On failure leave the copy for retry. Mark incomplete extraction so it can be rerun from the saved source.
3. Index the email body and attachment text with page references. Keep tables and figures useful for reading. Let the agent ignore logos and signatures in a brief. A citation should open the relevant page even when extraction missed the detail.

### What the agent could recover

We gave Codex `gpt-6.3-astra` two fictional supplier emails, each with a 50-page PDF. The reports shared a layout and differed in every answer. A temporary harness used separate sessions, the same writing prompt within each task and only the evidence specified below. We checked each article against the generated sources.

Each short article had 11 checks. The email and page 1 establish requested date, confirmed date, reason and route. Page 13 supplies units and price for calculating the subtotal. Page 24 gives the lowest stock week and value. Page 37 identifies the exact set of checked modes and the one reviewer whose name remains unstruck. Missing answers get no credit. The articles flagged missing facts instead of guessing.

We also asked for a 650–850 word comparative article under each condition. It added four checks to the same 22 facts. Combined spend was €16,500, the order cost difference was €4,020, combined stock bottomed at 54 units in week 4 and the two projects shared no approved transport mode. We scored factual coverage by hand. Each condition had one long run, so timing and prose quality need more samples.

| Evidence available | Two short articles | Comparative article | Comparative tokens (total / cached) | Comparative seconds |
| --- | --- | --- | --- | --- |
| A. Page-labelled Markdown | 14/22 | 16/26 | 8,093 / 0 | 49.1 |
| B. A plus extracted table and chart image | 18/22 | 21/26 | 9,351 / 0 | 60.5 |
| C. B plus on-demand views of original pages | 22/22 | 26/26 | 100,702 / 84,001 | 70.6 |
| D. B plus two preselected page images per report | 22/22 | 26/26 | 12,446 / 0 | 55.0 |

PyMuPDF extracted text and embedded images, and pdfplumber reconstructed the table. The chart survived as an image. The marked boxes and strike-throughs were separate drawing commands. In C the agent opened pages 37, 1, 13 and 24 of each report, one call per page. Repeated context contributed to the token total. We did not measure billing.

We added D after seeing the gap. Rendering pages with more than one drawing picked pages 13 and 37 in both fixtures. This shows that a faithful page image can answer the same question. The rule has only seen one layout. Keep the original, start with the extraction and make relevant pages cheap to inspect. Test on unseen scans, forwarded threads and reports with different layouts before choosing an automatic rendering rule.

### Where to keep originals

**Keep one SQLite database with a separate originals table.** It gives one atomic save and one working backup path. Ordinary note reads and searches should never fetch the bytes. Reconsider hash-named files beside the database if large attachments make full backup or recovery too slow.

We tested both layouts on one Apple silicon Mac with 5,000 synthetic notes of about 1 KiB each. Each pair used the same random bytes, then reversed the order for a second pass. Times below span the two runs. Search is the median of 30 fresh CLI processes per run. Without originals it took 28.6 ms.

| Originals | Location | Search (ms) | Full backup (s) | Recover (s) |
| --- | --- | --- | --- | --- |
| 4,096 × 32 KiB | SQLite BLOBs | 27.4–28.8 | 0.20–0.21 | 0.19–0.20 |
| 4,096 × 32 KiB | Files | 28.5–29.0 | 0.68–0.70 | 0.67–0.69 |
| 2,048 × 1 MiB | SQLite BLOBs | 28.6 | 2.36–2.89 | 2.23–2.63 |
| 2,048 × 1 MiB | Files | 28.1–28.6 | 0.66–1.33 | 0.53–0.81 |

Temporary scripts populated the layouts and ran the debug CLI snapshot and recovery commands. The file variant also streamed every original to each destination. We removed the source workspace before recovery and checked every restored hash separately afterward. The file copy lacked atomic publication. These warm runs measured up to 2 GiB and kept searchable text fixed. Repeat with a realistic mix of messages and attachments before extrapolating.

**Search slowed when the text grew.** Increasing each of the 5,000 note bodies from about 1 to 10 KiB with no originals raised median search time from 28.6 ms to 153.2 and 158.8 ms in two runs. The current CLI scans each body. Before adding full attachment text to that scan, compare a rebuildable SQLite full-text index on the same questions and check which substring matches it misses.

In a separate SQLite trial, rollback left the inbox copy available. Two imports of each message left one row per message. After deleting the inbox copies and recovering a backup into a fresh workspace, both attachments matched byte for byte and page 37 rendered identically.

## Daily terminal use

The [daily journey](tests/daily.rs) imports a report, ignores an identical copy and flags affected work when the source changes. The owner can inspect the original evidence, recover a backup into a clean workspace and keep working after the original file disappears.

The [terminal workspace](GETTING_STARTED.md) starts at a question. An empty
library lets you save the first note directly. Browse opens the brief,
the list of updates and recent work. Edit inside BRN or open a working
copy in your editor. A competing edit blocks the save and preserves
your draft. Export creates a new file explicitly.

The early [Mac prototype](mac/) is parked. Keep changes and verification focused on the terminal.

### Search and memory costs

The first full scan of 5,000 synthetic supplier notes of about 10 KiB each
took 148–155 ms per search (six queries, median of five fresh processes
each). The fixture included order codes, dates, punctuation and Estonian names.

We compared ordered keys and revisions on 26 literal queries against two temporary contentless FTS5 indexes in SQLite 3.50.4. Both indexed lowercased keys and bodies and used quoted phrases. The default `unicode61` tokenizer differed on 12 queries. It missed `22 Nov` in “22 November” and matched `Oslo-Tartu` against “Oslo–Tartu”. A case-sensitive trigram index agreed on every query of at least three characters. It missed four shorter queries including `22` and `OÜ`. It also added 84 MiB to a 59 MiB database after optimization, compared with 8 MiB for `unicode61`.

The development build now uses a smaller contentless trigram index with
`detail=none` for candidates. [Search](src/search.rs) uses eligible ASCII
triples when available and verifies the actual text in Rust, including
composed and decomposed accents. Short queries still work. In a separate
varied fixture the database grew from 17.8 to 31.3 MiB. The first open
took about 680 ms. Backups carry the index too.

On one Mac, five fresh CLI processes per query against the same
4,004-note synthetic library gave these medians with optimized builds.

| Action | 0.6.0 | 0.7.0-dev |
| --- | ---: | ---: |
| Find Cedar | 128 ms | 8 ms |
| Find backlinks to Cedar | 42 ms | 8 ms |
| Three searches and three reads with a scripted client | 211 ms | 50 ms |

The exact Cedar note now ranks first. It had been missing from the
client's first page. These measurements cover local work. Actual model
response times and which notes a client opens vary. See the [live
exercises](tests/eval/RESULTS.md) for what the clients found.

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

### Mac terminal release checks

The [terminal workflow](GETTING_STARTED.md) now processes standalone PDFs, email attachments and forwarded attachments locally. The watched inbox runs while the TUI is open. An interrupted extraction resumes from the stored original on the next launch. Repeated scans protect local edits and restored revisions.

On an explicit question or article request, the client can request page images from a selected, opened PDF. BRN records the actual revisions and pages. Press **v** in an answer or saved article's sources to inspect those pages. A source change also flags dependent work further down the chain. The [live results](tests/eval/RESULTS.md) include a two-way article handoff and a visual check with both clients. Keep Codex as the default. Check claims against the evidence before relying on them.

Run [the release check](check-release) on a Mac. It exercises setup, automatic capture, an interrupted processor, a restart, updates, backup and recovery in temporary libraries. The 100-home exercise uses one machine. It cannot measure usability across a hundred people.

## Next change

**0.7.0-dev stays unpublished during the memory work.** A question can
lead back to an old conversation or an exact passage. Keep the answer
with its citations or save your own words and pin a preference. A new
source revision or an email reply can bring the old answer back for
review. The owner chooses when to recheck it or update an article.

Use the [first-run guide](GETTING_STARTED.md) to check this loop in an
empty library and a busy one. Save a preference, find a receipt, quote a
passage and ask about it. Close BRN. Correct the source, reopen the chat
and check whether the owner can see what changed, inspect the original,
revise the summary and recover its previous wording. Include a correction
sent as a reply with a different subject. Repeat with that reply outside
the active project. The agent should say what is still uncertain.

Then use the Mac build for one working week. Start each day in **Catch up**
and ask which decisions need another look. On the first answer you have
to check by hand, note what you expected, which record settled it and
where BRN lost the thread. Keep that example private. Recreate it with
fictional records before changing retrieval or the writing instructions.

Automatic memory uses the same turn, SQLite database, note search and
revision history as the rest of BRN. Keep the extra work small. The agent
may select one owner sentence. BRN checks the words, scope and revision,
then commits the note and conversation together. New chats receive short
title hints. Keep the initial BRN context below 16 KiB excluding owner
input, and measure it separately from later evidence reads.

For [issue #1](https://github.com/ewq100/brn2/issues/1), keep the optional
linked read behind `BRN_EXPLORE=1`. The [paired comparison](tests/eval/EXPLORE.md)
checks which evidence reaches each client, calls, latency, usage and
strict citation accuracy. Leave the default alone until there is a measured
benefit on live questions. Preserve the current selection at every step.

The [six-month evaluation](tests/eval/months/README.md#astra-baseline)
has a baseline for Astra 6.3 Low and Medium. Each client gets 250 turns.
The 200 questions include 100 follow-ups, cross-chat recall, corrections,
withdrawal, temporary turns and a recovery. The client also maintains
ten guides over 30 turns.
Twenty extra reads compare ten of the questions using original records,
guides and both. Report saved article accuracy separately from reader
accuracy. Track when adding a guide helps or hurts. Keep these scores
independent of the 50-task benchmark.

Start model comparisons with the [20-turn screen](tests/eval/months/README.md#start-with-the-20-turn-screen)
on Astra 6.3 Low using the shipped instructions. Keep the original
report. Change one setting at a time and inspect the cases gained and
lost. Confirm promising changes on the full calendar. Reserve model-specific
instructions for repeatable differences across models.

See the [unreleased changes](CHANGELOG.md) for the full list.

### Earlier milestones

[0.5.0](CHANGELOG.md) connects the [North Pier edit](README.md#edit-from-a-conversation)
with [My work](README.md#track-work-and-delivery). An open task links to
the current document. A completion records a particular revision and
its evidence. An earlier delivery stays visible when a later version
appears. Both clients handled a new receipt and its withdrawal in the
[live exercise](tests/eval/RESULTS.md#tracking-delivery). A dated task
is a local record. BRN does not send anything on the owner's behalf.

[0.6.0](CHANGELOG.md) answers “What changed since I last checked?” in
[Catch up](README.md#catch-up) and in a Library question. The owner marks
one frozen list reviewed. Saves that arrive later remain new. The review
point uses save order and the local calendar for due dates. An event
described in a source has its own date. Earlier unknown times remain
unknown. **Quote change** lets the owner put earlier wording into an
editable question. See the [restart and overnight cases](tests/changes.rs)
and [both live clients](tests/eval/RESULTS.md#catching-up).

The busy-inbox exercise reproduced a missed correction. Fifty captures
put both the withdrawn receipt and the port update outside the ten
items a client first saw. The [regression test](tests/changes.rs) now
requires the task, receipt and port update in the first three rows.
The [terminal exercise](src/tui/tests/recent_changes.rs) checks jumping between groups,
finding a specific preview and reading the version shown before a late
edit without losing the question.

Try the [North Pier journey](#friday-at-north-pier-cinema) with
someone who usually avoids Terminal. See whether they can find a change,
ask a follow-up, compare the evidence, copy a sentence and get back to
their draft using the mouse. Start the next development pass with the
first place they get stuck. Repeat with a busy inbox and check whether
they can find the correction and tell which records it affects.

Keep distribution verification separate. Rehearse the [first-run guide](GETTING_STARTED.md)
on another Mac with its own library, Send to BRN, a scanned document, a
changed attachment and recovery without the inbox. Before public binary
distribution, sign and notarize with an Apple Developer ID and test a
downloaded archive.
