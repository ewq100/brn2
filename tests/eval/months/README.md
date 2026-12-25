# Six months of memory

Leena organises a travelling exhibition. Her first island shipment gets a
collection bay in June. In November a reply with a different subject changes
that bay. She returns to her original conversation and asks, “Is that still
the right bay for that shipment?”

The [catalog](cases.json) contains **200 questions per client**, with 100
fresh starts and 100 follow-ups. Two starts are temporary. Each follow-up
continues the real preceding exchange, sometimes months later and after
recovery into a different directory. The evaluation is separate from the
[50-task benchmark](../README.md). **No results have been recorded.**

## Running it later

Use a Mac with BRN's Rust dependencies already fetched and Poppler
(`pdftotext` and `pdftoppm`). Each client gets a fresh temporary library.
The fixture uses the offline Mac **Keep** command for two background
articles. It never imports the owner's inbox.

| Command | Purpose | Maximum live turns |
| --- | --- | ---: |
| `./check-knowledge --six-months` | Rehearse the local archive, without forming memories | 0 |
| `./check-knowledge --six-months offline impact` | Prepare through September and check the fixed sources for one question | 0 |
| `./check-knowledge --six-months codex scan` | Inspect an order and its scanned addendum | 1 |
| `./check-knowledge --six-months kiro recheck` | Resume the June shipment question in November | 2 |
| `BRN_EVAL_EFFORT=medium ./check-knowledge --six-months codex changed-limit-return` | Learn, recall, correct and reuse a subtitle preference | 4 |
| `./check-knowledge --six-months codex route-winter` | Carry a schedule through five turns and two document revisions | 5 |
| `./check-knowledge --six-months codex` | Run all 200 with Codex | 200 |
| `./check-knowledge --six-months kiro` | Run all 200 with Kiro | 200 |
| `./check-knowledge --six-months both` | Run both clients sequentially in independent libraries | 400 |

The default is offline. Supplying a client name uses its signed-in
subscription. Each turn can include several model and tool calls.
There are no automatic retries or provider substitutions. A fresh library
uses BRN's default model and effort. Set `BRN_EVAL_EFFORT=medium` to
override the effort just for this run, including every prerequisite.
The runner prints the reported model and effort.

Use an exact case ID with one client or with `offline`. A diagnostic
includes the earlier turns needed for the conversation and memory being
tested, skipping unrelated questions. It does not contribute to a full score.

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

The offline path checks the fixed records, dates, source revisions, search,
tasks, links, PDF rendering and recovery. Only live runs exercise formation,
reasoning, cross-chat recall and follow-ups. The live client sees the month,
the owner's question and a short JSON formatting request. The scorer
checks each field's exact value, the opened revisions and the citations
`[[name@revision]]`. Extra, missing, duplicate or swapped citations fail.
The scan also requires inspecting page 2. Scope cases check for hidden
details and openings outside the selection. Every saved turn is reopened
and its prefix, answer, sources, pages and memory reference are checked.

Read format, fact, evidence, scope, memory and context failures separately.
A strict wording mismatch can fail a correct explanation. This exercise
does not measure free-form prose, real waiting time or background work.
Keep interrupted attempts separate from full results.
