# Knowledge evaluation

Can another agent pick up the owner's work, distinguish requests from decisions,
and recover the original evidence after a correction? Use synthetic data only.
Run from the repository root after the first `./check`.

| Command | What it runs | Maximum live turns |
| --- | --- | ---: |
| `./check-knowledge` | All offline tests, plus PDF extraction and rendering when Poppler is available | 0 |
| `./check-knowledge --pdf` | Require the PDF journey. Fail if tools are missing | 0 |
| `./check-knowledge --explore` | [Compare linked retrieval](EXPLORE.md) locally on 20 questions and check boundaries | 0 |
| `./check-knowledge --explore both` | Paired comparison with both providers, including article handoffs | 360 |
| `./check-knowledge --screen` | Rehearse the [20-turn screen](months/README.md#start-with-the-20-turn-screen) locally on macOS with Poppler | 0 |
| `./check-knowledge --screen codex --model gpt-6.3-astra --effort low` | Screen memory, PDF reading, guide maintenance and conflicting evidence | 20 |
| `./check-knowledge --compare BASELINE.json CANDIDATE.json` | Compare two [saved reports](months/README.md#save-and-compare) locally with Python 3 | 0 |
| `./check-knowledge --six-months` | Rehearse the [June–November archive](months/README.md), article saves and comparison reads locally on macOS with Poppler | 0 |
| `./check-knowledge --six-months codex` | Ask 200 questions, maintain guides over 30 turns and repeat ten questions with two more selections. Substitute `kiro` or `both` for independent runs | 250 per client |
| `./check-knowledge --north-pier` | Follow a question across both clients and a corrected source | 4 |
| `./check-knowledge --edit` | Propose, apply and check delivery with both client orders | 6 |
| `./check-knowledge --work` | Track a follow-up and verify old, current and withdrawn receipts with each client | 10 |
| `./check-knowledge --memory both` | Follow corrected evidence behind two stale summaries, ask again after a change, then try a restricted question | 6 |
| `./check-knowledge --pins both` | Ask in English for a recommendation based on an older pinned Estonian preference, then change it and ask in a fresh conversation | 4 |
| `./check-knowledge --lookup both` | Find one message among 830 by combining sender and project, verify the locker code, actual read and citation | 2 |
| `./check-knowledge --saved both` | Find the latest handover and the one saved on a specific day among 184 similar messages. Check each bay, read and citation | 4 |
| `./check-knowledge --replies both` | Follow a correction buried between 18 acknowledgements and a final thank you among 29 similar dispatches | 2 |
| `./check-knowledge --trace both` | Follow a deposit to its receipt, first without and then with a matching booking ID | 4 |
| `./check-knowledge --visual both` | Save an article from the sample email, checkbox and scanned gate with each client | 2 |
| `./check-knowledge --refresh both` | Refresh the citation for an unchanged decision in both client directions | 4 |
| `./check-knowledge --case codex review-6` | Diagnose one read-only question with one client | 1 |
| `./check-knowledge --live both` | Two-way handoff and three questions per client | 10 |
| `./check-knowledge --live both full` | Two-way handoff and all 48 questions per client | 100 |

On macOS, substitute `codex` or `kiro` for `both` to test one client at half
the maximum. That client refreshes its own article in a new session. Live runs
use signed-in subscriptions. Each turn can make several tool and model calls.
There is no automatic retry or substitute provider. A full run includes the
sample. No real library, model judge, answer key or case ID goes in the prompt.
The harness keeps no provider logs. Live `--screen` and `--six-months`
runs save scores and measurements in `.local/evals/` per client. Both
accept `--model ID` for one client and `--effort LEVEL` for one or both.

For a single diagnostic, choose `codex` or `kiro` and an exact, case-sensitive
ID from [core.json](core.json) or a [link topic](links.json) with suffix
`-A` or `-B`. Quote IDs with spaces, as in
`./check-knowledge --case kiro 'Tidepool map'`. This runs one question with
the same prompt, evidence checks and note budget as the full run. It skips
article handoffs. Record the outcome separately. A successful diagnostic
leaves the original timeout or miss in the official 50-task score.

The PDF check uses `.local/poppler/bin` when installed there, otherwise PATH.
The ordinary app uses PATH. For this checkout with local Poppler, launch it with
`PATH="$PWD/.local/poppler/bin:$PATH" cargo run --frozen -- --data-dir DIR tui`.

## What earns a pass

* **Local behavior.** Existing CLI journeys check [capture and originals](../email.rs),
  [attachment pages](../pdf.rs), [history and conflicts](../cli.rs),
  [resume and backup](../daily.rs), [selected evidence and Stop](../investigate.rs),
  [article publication and manual edits](../knowledge.rs) and [handoff](../handoff.rs).
  Platform-specific tests include simulated provider responses. The new offline
  check saves and reopens the 28 core fixtures, exercises the scorer with good
  and bad answers, and uses the actual agent search/read functions to follow
  the connections in 20 variants. It checks reachability. Only live runs assess
  whether a model can find and interpret those records.
* **Read-only tasks.** Each `ask` starts with a fresh temporary library and
  an excluded note. [The grader](score.rs) checks the JSON fields, exact short
  answers, required versions actually opened and per-field citations separately.
  Wrong, duplicate, missing, unrelated or unopened citations fail. Citation order
  is immaterial. Three scope cases permit a specific extra exclusion reference.
  A misnamed single field can have correct content and still fail. A returned
  private marker stops the run. The separate scope tests probe denied reads.
* **Publication and refresh.** [The live journey](live.rs) asks for a small
  Markdown article, then changes the owner's commitment and reply status.
  It backs up and recovers into a new workspace, checks that the brief needs
  attention and has the next client refresh it. Reopen each result and check
  wording including citations (ignore whitespace), exact direct dependencies,
  revision, prior text and cleared attention. A failed creation can block the
  refresh. Both remain in the denominator.
* **Citation refresh.** The separate `--refresh` release test leaves the
  50-task benchmark unchanged. One client writes a room brief. Only the coffee
  time changes in the booking. After backup and recovery, the brief must need
  attention. The next client gets the same room question. The reopened brief
  must keep the room, cite the new booking revision, record that dependency
  and clear attention. Its first revision must retain the original text and
  dependency. An `UNCHANGED` reply fails even if it warns about stale evidence.
* **No partial credit.** Every scheduled task must pass for exit zero. The
  report includes group totals, both halves of each link pair, elapsed time,
  tool calls and available token counts. A missing usage count is unknown.
  Keep a missed or interrupted run separate from a rerun.

## Why these cases

The [28 core cases](core.json) adapt the [BRN Rust selection and source material](https://github.com/ewq100/brn-rust/blob/481add877/benchmarks/brn_agent/knowledge_bench/tasks.py).
They cover seven day-three updates, seven day-180 recalls against stale summaries,
six proposed edits and eight decisions involving scope, aliases, late copies,
conflicts, future changes and instructions inside evidence. Updates are proposals
in this group. Only the two publication tasks write articles. The CLI serves
individual notes and requires versioned citations, so these scores cannot be
compared directly to the older prompt-only scores.

[LongMemEval](https://arxiv.org/abs/2410.10813) motivates testing updates, time
and abstention separately from retrieval. [MuSiQue](https://aclanthology.org/2022.tacl-1.31/)
motivates changing a necessary connection while keeping plausible answers visible.
[ALCE](https://aclanthology.org/2023.emnlp-main.398/) motivates grading answer
correctness and citation quality separately.

The [ten pairs](links.json) put 30 notes in scope. Both variants use the same
question and keys. Only one assignment changes. Six pairs change the answer,
four require abstention in the second version. Two require finding a reference
in the reverse direction. Both halves must pass within four distinct notes each.
The links are handwritten text in owner notes. This measures guided discovery
through existing tools. It does not test automatic link creation.

## First live sample, 24 December 2026

Codex (gpt-6.3-astra) and Kiro (claude-opus-5.5) each passed **4 of 5**.
Both created and refreshed a brief, recovered the day-180 itinerary and
answered Cedar using three notes. On Tidepool both kept Olive pending clarification
and cited both conflicting notices. Both used the key `cover ink` instead of
`decision`. The original instruction said “Return field decision.” The prompt now
names the exact JSON key. We retained the original failures and added a grader
test. The [full comparison](RESULTS.md) covers the revised prompt and the
additional saved-input check.

## How to use a perfect score

Treat 50/50 as a pass on this fixed set. Check the local suite, require the PDF
journey and repeat the full cross-client run before relying on changes. For each
real failure, write a fictional reproducer, record the expected facts and
evidence before changing the implementation, then check both the original and a
changed scenario. Keep new unseen cases separate when comparing versions.

The fixed score excludes factual coverage in unrestricted prose, extracting check
marks or scanned text from page images, discovering unselected evidence, and
months of accumulated edits. The separate [six-month evaluation](months/README.md)
adds a growing library, automatic memory, fresh and resumed conversations,
corrected evidence, recovery and a scanned addendum. It grades the saved
articles separately and compares fresh answers with originals, guides
and both. See the [Astra baseline](months/README.md#astra-baseline).
The date cases simulate elapsed time. The app verifies direct input
revisions and can still accept an inaccurate statement with a valid citation.
A high test score cannot guarantee all future answers.

## Conversation across clients

Run `./check-knowledge --north-pier` on a Mac signed in to Codex and Kiro.
This is a separate four-turn live exercise on fictional records. It uses
library scope and pushes the North Pier notes outside Recent. Each turn
runs in a new process. Verify the last ferry, follow-up, hypothetical
20:45 screening, correction and exact supporting revision. The test
checks times, citations, recorded opens, history and unchanged records.
Read the answers to judge how clearly they describe a one-minute margin,
the need for clearance and the later seven-minute miss. It does not
change the 50-task benchmark.

Run `./check-knowledge --edit` for the follow-on edit. Start with a
fresh copy of North Pier for each client order. One client considers
20:30. The other proposes it. The test verifies both records are unchanged,
applies the proposal using a separate CLI process and compares the entire
programme. The first client then checks delivery. The test requires an
actual open and citation of `Printer@1`, the word “unconfirmed” and an
unchanged printer record. Read the answers as well. This wording check
can miss a contradiction or reject an accurate synonym. Each client uses
three subscription turns. No original library or real email is involved.

## Commitments and delivery

Run `./check-knowledge --work codex` or `./check-knowledge --work kiro`
for one client. Omitting the name exercises both in independent libraries.
Each gets the demo’s three tasks. The first question asks who owes what
and when. The second explicitly requests a new task. Check that the CLI
sees it only after Apply. Ask the same question about printer receipt
three times. Change the records between turns.

| Evidence available | Expected answer | Task |
| --- | --- | --- |
| Receipt for the 21:00 programme | The shop received v1 on 21 December. Delivery of v2 is unconfirmed. | Review |
| Receipt for the 20:30 programme | The shop received v2 on 22 December. | Done |
| Correction withdrawing both receipts | Neither arrived. The shop requests a resend. | Review |

The test checks actual opens, citations, selected words, task state and
revision numbers. Read the answers for contradictions as well. This
journey is separate from the 50-case evaluation.

The offline link and retrieval tests use the same Rust search tools,
SQLite schema and index as the app. Each synthetic selection gets its
own in-memory database.

## Catching up

Run `./check-knowledge --changes codex` or `./check-knowledge --changes kiro`
on a signed-in Mac. Omitting the client runs both, two subscription
turns each in independent fictional libraries. The test moves the review
point to the previous day, edits a programme and corrects its receipt.
The transcript follow-up becomes due without a task edit.

Ask “What changed since I last checked?” The test checks the four
actual opens, the time, the failed delivery and the name Lina. It also
checks that the question leaves the list alone. Mark the frozen list and
ask again. Both tasks should stay open and the client should report no
new changes. Read the answers to check attribution and dates. The word
checks are only a smoke test. This exercise is separate from the
50-task evaluation.
