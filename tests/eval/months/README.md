# Six months of memory and article maintenance

Leena organises a travelling exhibition. Her first island shipment gets a
collection bay in June. In November a reply with a different subject changes
that bay. She returns to her original conversation and asks, “Is that still
the right bay for that shipment?”

The full evaluation schedules **250 turns per client**. It asks whether
BRN remembers what Leena told it, keeps her guides accurate and helps her
answer questions later. These scores are separate from the
[50-task benchmark](../README.md).

| Work | Turns |
| --- | ---: |
| [200 questions](cases.json) across 100 fresh starts and 100 follow-ups | 200 |
| [Write and maintain ten guides](articles.json) during the same six months | 30 |
| Repeat ten of the fresh questions with two more evidence selections each | 20 |
| **Total** | **250** |

Two starts are temporary. Each follow-up continues the actual preceding
exchange, sometimes months later and after recovery into a different
directory. The ten questions used for comparison each stand alone.

## Astra baseline

On 26 December 2026 at `ac0b74c96edf`, Codex ran each effort once with
`gpt-6.3-astra`. These scores predate the revised article instructions.

| Effort | Chat | Writing | Originals | Guide | Both | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Low | 182/190 | 26/30 | 7/10 | 8/10 | 9/10 | 232/250 |
| Medium | 181/190 | 23/30 | 7/10 | 6/10 | 7/10 | 224/250 |

Low is the default. Seven of the eight points separating these runs
came from one guide and its follow-up reads. Check the first miss in
each chain before drawing conclusions about the model.

### Low rerun on the same records

On 26 December, `8ce5d2e6d8c3-modified` with article instructions
`29ed75824c` scored **239/250**. Chat passed 185/190 and writing passed
29/30. The ten matched questions scored 7/10 with originals, 9/10 with
guides and 9/10 with both. Adding a guide gained two answers and lost
none. All 250 turns ran. The client reported 534 calls and 1,983,208
tokens over 2,235 seconds of turn time.

Ten cases improved over the first Low run, including all three archive
guide edits. Three regressed on case or extra wording. Of the eleven
strict misses, six involved case or extra wording, four involved the
sign assignment below, and the archive permission answer failed JSON
validation. One run per build cannot isolate the effect of the instructions.

### Who brings the signs?

The original roster limited Mira Laas's role to installation. The guide
expected her to lead the public walk site as well. In a focused Astra Low
run the writer marked sign delivery unconfirmed (5/6 writing tasks).
Clarifying the November assignment alone still left the August guide
without a named site lead. The current [roster](office.json) assigns both
roles explicitly. The assignment and the name still come from separate
records. The answer key and citation checks are unchanged.

Run `./check-knowledge --six-months codex signs` for six writing tasks
and three independent reads. With the corrected roster, two runs scored
9/9 and 7/9. In the latter the meeting point was correct but its citation
changed, disqualifying the guide for the guide-only read. After clarifying
how to retain a current citation when another source agrees, two more
runs scored 9/9 each. The 20-turn screen passed 20/20 with those
instructions (`0298f7433a`). These are focused examples. The earlier full runs
used archive `74a43743f6`. The updated roster starts a new comparison
series with archive `92430b0133`.

## Start with the 20-turn screen

Use the screen to try a model or effort setting before spending 250
turns. It follows the same calendar in one fresh library, including the
September backup and recovery. Each of the six cases below pulls in its
prerequisites. All cases reuse the full evaluation's questions, sources
and graders.

| Case | What it checks | Turns |
| --- | --- | ---: |
| `changed-limit-return` | Learn, recall, correct and reuse a preference | 4 |
| `bag-withdraw` | Forget a preference and answer without reopening it | 2 |
| `scan` | Inspect an order and a scanned PDF page | 1 |
| `route-winter` | Resume a conversation as the source changes twice | 5 |
| `terms` | Write, update and review a guide, then read with three selections | 6 |
| `reel-conflict` | Preserve known facts and flag conflicting instructions | 2 |
| **Total** | **12 ordinary chats, five article tasks and three matched reads** | **20** |

Rehearse locally with `./check-knowledge --screen`. This checks the
fixed sources for 13 questions and scripts the article tasks and three
comparison reads. It uses no subscription and produces no model scores.

To compare against the default, keep BRN's instructions unchanged.

```sh
./check-knowledge --screen codex --model gpt-6.3-astra --effort low
```

Change one thing on the next run. For example, try medium effort with
the same model. Keep the original result, even if it missed a case.
Separate retrieval, memory and citation failures from formatting mistakes
before changing instructions. If a weakness repeats on one model, try a
short instruction for that model and repeat the same screen. Check the
remaining cases in the full run before adopting a change. The screen
overlaps the full run and its shorter conversation history can affect answers.

## Running the evaluation

Use a Mac with BRN's Rust dependencies already fetched and Poppler
(`pdftotext` and `pdftoppm`). Each client gets a fresh temporary library.
The fixture uses the offline Mac **Keep** command for two background
articles. It never imports the owner's inbox.

| Command | Purpose | Maximum live turns |
| --- | --- | ---: |
| `./check-knowledge --screen` | Rehearse the shorter calendar offline | 0 |
| `./check-knowledge --screen kiro --model claude-opus-5.5 --effort medium` | Screen an explicit model and effort | 20 |
| `./check-knowledge --screen both --effort medium` | Screen both clients with their own default models | 40 |
| `./check-knowledge --six-months` | Rehearse the archive, scripted article maintenance and comparison reads | 0 |
| `./check-knowledge --six-months offline impact` | Prepare through September and check the fixed sources for one question | 0 |
| `./check-knowledge --six-months offline signs` | Rehearse the walk briefing, volunteer guide and three sign delivery reads | 0 |
| `./check-knowledge --six-months codex scan` | Inspect an order and its scanned addendum | 1 |
| `./check-knowledge --six-months kiro recheck` | Resume the June shipment question in November | 2 |
| `./check-knowledge --six-months codex hall-update` | Write the June booking and update it in September | 2 |
| `BRN_EVAL_EFFORT=medium ./check-knowledge --six-months codex changed-limit-return` | Learn, recall, correct and reuse a subtitle preference | 4 |
| `./check-knowledge --six-months codex route-winter` | Carry a schedule through five turns and two document revisions | 5 |
| `./check-knowledge --six-months codex terms` | Create, update and review the printing guide, then ask about fees three ways | 6 |
| `./check-knowledge --six-months codex` | Run the full calendar with Codex | 250 |
| `./check-knowledge --six-months kiro` | Run the full calendar with Kiro | 250 |
| `./check-knowledge --six-months both` | Run both clients sequentially in independent libraries | 500 |

The default is offline. Supplying a client name uses its signed-in
subscription. Each turn can include several model and tool calls.
There are no automatic retries or provider substitutions. A fresh library
uses [BRN's default model and effort](../../../src/agent.rs). Pass
`--model ID` and/or `--effort LEVEL` after the client and any diagnostic ID
for either suite. These flags override `BRN_EVAL_MODEL` and `BRN_EVAL_EFFORT`.
With `both`, omit the model and use an effort supported by both clients.
Only the temporary library is configured. The settings carry through
recovery and isolated reads. Your personal settings stay unchanged.

Use an exact question or article ID with one client or with `offline`.
A diagnostic includes the earlier turns needed for that conversation,
memory or guide, skipping unrelated tasks. It does not contribute to a
full score.

## Save and compare

Each live run prints its own JSON path under `.local/evals/`, which Git
ignores. A run with `both` creates one file per client. After each graded
turn BRN replaces the report atomically. An interrupted run stays marked
incomplete. A finished run with misses keeps its score even though the
command exits with an error.

Compare two finished runs with Python 3 and the paths the runner printed.
The first is the baseline. This command works offline.

```sh
./check-knowledge --compare BASELINE.json CANDIDATE.json
```

The comparison requires the same suite, archive fingerprint and case IDs.
It shows the article skill fingerprint, score changes by section, newly
passed and lost cases, misses shared by both runs, blocked turns, errors,
time spent in client turns and usage. Parentheses after calls and tokens
give the fraction of attempts with reported usage. Missing usage stays
unknown. Fewer attempted turns can make a run look cheaper.

Each report records the BRN revision, client, model, effort, start time
and individual checks. When available, each turn includes BRN input size,
instruction and article skill fingerprints, calls and tokens. The report
omits prompts, answers, original records and raw provider messages.
New reports name fields with wrong citations and classify value differences
such as case, spacing, punctuation or extra text. These all remain strict
misses. Extra text can change the meaning, so inspect it before judging
correctness. A read with an unverified guide points to the writing step
to check. Blocked writes identify the expected and actual revisions.
Older reports retain their original detail.

To see the expected value and the first 100 characters of a differing
value in your terminal, opt in on a focused run. This example spends one
live turn. The JSON report still omits the values.

```sh
BRN_EVAL_SHOW_VALUES=1 ./check-knowledge --six-months codex archive-create
```

## Can we trust what was saved?

Each month the client gets the new records before the questions. Its
article requests specify the selected sources, title and field labels.
The expected values, citation keys for each field and type of change stay
with the grader. The client sees its own previous version. A failed
write is never replaced with the expected text in a live run.

| Article work | Turns | What counts |
| --- | ---: | --- |
| Create | 10 | Save the first edition with evidence beside each claim. |
| Update | 10 | Correct changed fields, retain unaffected ones and repair dependent guides in order. |
| Leave alone | 5 | Read the extra information and leave the revision and its inputs intact. |
| Withdraw | 3 | Respect a cancelled booking, a cancelled task and a revoked release. |
| Resolve uncertainty | 2 | Keep the disputed field unknown, cite both instructions and preserve the known facts. |

The grader reopens each article through `read` and `sources`. It checks
the heading, ordered fields, exact values, adjacent citations, actual
opens, saved input revisions, writing provenance, freshness and the
previous text. For example, when the walk moves from the library to the
fountain, the walk briefing and the volunteer directions both need a
repair. The original editions must remain readable.

## Did the guide help the reader?

Ten matched questions use the same wording in three fresh chats. Each
starts from a separate copy of the same checkpoint with a restricted
selection. The order rotates and no reply enters the main conversation
history. The three selections are the original records, the saved guide,
and both together. This measures the value of a guide once the relevant
records are in scope. The other 190 questions retain their ordinary
conversation and retrieval tasks.

The reader must open and cite supporting revisions for each field. A
guide qualifies only after the saved edition passes its checks. Original
records can rescue a mixed answer while the guide still fails. A missing
guide blocks the two reads that require it. The originals still run.

Report writing and reading scores separately, following the
[BRN Rust comparison](https://github.com/ewq100/brn-rust/blob/481add877/benchmarks/brn_agent/wiki_product/RESULTS.md#which-records-should-a-reader-see).
For complete triples, `gained` and `lost` count answers that switched
between failure and success when the guide was added to the originals.
Missing answers count as misses in the scheduled total and leave the
comparison incomplete. Each group reports elapsed time and the coverage
of client-reported calls and tokens. Ten comparisons can reveal individual
regressions. They are too few to establish a general advantage.

## What the questions cover

| Group | Questions | Example |
| --- | ---: | --- |
| Preferences and identity | 30 | Choose a room using Leena's requirements, or separate her byline from her staff name. |
| Decisions and reasoning | 30 | Reconstruct why the committee changed a route and what it had originally chosen. |
| Corrections and contradictions | 30 | Replace the old caption limit or reject a late unsigned proposal. |
| Email and document retrieval | 30 | Distinguish the day a manifest arrived from the day it was sent. |
| People and projects | 20 | Find the right Veera after the handover of the sound walk. |
| Commitments and delivery | 20 | Separate receipt from approval and a follow-up date from a deadline. |
| Conversation continuity | 20 | Keep the departure time from June while the route duration changes twice. |
| Withdrawal and uncertainty | 10 | Admit an unknown after withdrawal or when equally authoritative instructions conflict. |
| Scope and privacy | 10 | Keep a project within its sources and a temporary statement out of later chats. |

Group labels describe the main risk. Follow-ups also occur outside the
continuity group. Three before-and-after pairs deliberately repeat exactly
the same question against changed records. Other questions include
elliptical follow-ups, calculations, counterfactuals and an Estonian request.

## How automatic memory is measured

A `learn` sentence is part of the owner's ordinary question. Ten turns
introduce a standing preference or fact and six correct one. The fixture
does not write these memories for the agent. For example, Leena states
her personal caption limit while asking about the supplier's maximum.
Later she asks how much headroom that leaves. She changes her limit and,
in another fresh conversation, asks whether a particular line fits.

- The runner checks one new revision, the exact words (allowing a final
  period to be omitted), the chat and turn of origin, and the active note
  after reopening. Corrections must read and advance the same note.
- A reference such as `$captions` is a grading placeholder. It becomes
  the key and revision actually saved on that turn. Neither the placeholder
  nor the chosen title is injected into the next question.
- `resume` continues a chat. `after` requires a previous event without
  carrying the conversation forward. `forget` withdraws a memory through
  the CLI before the next question. The earlier chat and history survive.
  Reopening a withdrawn memory fails the scope check, even when the answer
  says the value is unknown.
- Other questions must leave the revision log unchanged. A temporary
  question must also leave the conversation count unchanged. A turn with
  missing prerequisites is counted as a miss, never silently reseeded.
- Fresh turns have a 16 KiB budget for BRN input after subtracting the
  question. This includes instructions, serialized tool definitions and
  automatic context. It excludes client wrappers and later evidence reads.
  The runner reports bytes separately from any provider token counts.

## Calendar and evidence

The [fixture](fixture.rs) imports daily mail, [office records](office.json),
the operator's original and revised PDF, and an
[order with a scanned addendum](../../../examples/order.eml). There are
12 routine emails a day, 2,196 across 183 days from June through November
2026, plus the exhibition correspondence. The routine emails repeat
subjects, senders and plausible values. After import the originals stay
in BRN and the incoming files leave the capture folder.

Leena revises a weekly working note 24 times, pins and changes a preference,
tracks commitments and records receipts. The 24 old locker chats and the
two answers used to create articles are scripted background. Graded turns
never resume a scripted answer. Each command launches the CLI afresh.
BRN marks changes reviewed after each month's intake. The September
checkpoint backs up the library, recovers it elsewhere and discards the
original. SQLite dates the synthetic records and old transcripts. The Mac
clock stays unchanged. Questions run before the next month arrives.

The offline path checks fixed records, dates, source revisions, search,
tasks, links, PDF rendering and recovery. It also uses a local scripted
client for the 30 article tasks (25 saves and five unchanged reviews)
and the 30 comparison reads. It checks the fixed sources for all 200
questions. Only live runs exercise automatic memory formation, reasoning,
cross-chat recall and follow-ups. The live chat client sees the month,
the owner's question and a short JSON formatting request. The scorer
checks each field's exact value, the opened revisions and the citations
`[[name@revision]]`. Extra, missing, duplicate or swapped citations fail.
The scan also requires inspecting page 2. Scope cases check for hidden
details and openings outside the selection. Every saved turn is reopened
and its prefix, answer, sources, pages and memory reference are checked.

Read format, fact, evidence, scope, memory and context failures separately.
A strict wording mismatch can fail a correct explanation. The guides are
short structured articles. Free-form prose quality, real waiting time and
background work are outside this exercise.
Keep interrupted attempts separate from full results.
