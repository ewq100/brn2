# Knowledge evaluation · 24–26 December 2026

**Keep Codex with `gpt-6.3-astra` as the default.** It answered all 20
linked questions correctly in each full run. Kiro with `claude-opus-5.5`
also completed both article handoffs in the second run. Review important
answers against the saved evidence. The runs reuse the same fictional
records, so these scores cannot predict error rates on a personal library.

The [linked evidence experiment](EXPLORE.md) has a separate offline
comparison. Live measurements for that experiment are still pending.

## Does a correction follow a kept answer across restarts?

On 26 December we ran five live CLI turns per client in separate temporary
libraries. Both began with a pinned preference to arrive 15 minutes early
and a fictional TX-921 receipt for gate H14 at 16:00. Kiro's library also
had 32 unrelated receipts. Both recommended 15:45 and cited both records.
We kept each answer as an article and started a project chat with only
the receipt. Each command reopened the library.

A reply with a different subject and no booking code moved pickup to R62.
Both clients said the project could not confirm a change. In the original
Library chat both cited the correction and retained 15:45. Each updated
the article on request. Restoring its first version brought back the
original wording and the later-reply warning.

These are individual examples outside the scored runs. Replay the local
checks with `cargo test --frozen --test knowledge a_kept_answer_tracks`.
The replay uses a scripted client and checks the evidence BRN provides.

## What if a note changes while the owner writes?

In the terminal we searched 91 fictional receipts, picked one with two
matches and quoted its Friday pickup line. After we changed the gate
from T8 to Q29 we sent “What gate should I use for this?” Both clients
opened only the selected receipt at revision 2 and cited it for Q29.
The saved question retained the excerpt from revision 1. This was one
interactive check per client, separate from the scored questions.

## Can an incomplete PDF review look conclusive?

Yes, in two regressions reproduced with the real CLI and a scripted
reviewer that returned OK. One skipped the second page of a long PDF.
The other skipped a scanned addendum the writer had missed. Both now
return `incomplete`. Run `cargo test --frozen --test knowledge checking_`.

We also tested both live clients on two synthetic articles with wrong
gate numbers. Codex and Kiro each read all four pages of a 22,981-byte
extracted register and cited the final correction from R87 to Y42.
In a separate run the writer had read only the extracted text of the
sample order. After the input email was removed, each reviewer opened
page 2 of the saved attachment and corrected Gate 4 to Gate 7.
Both checks left the article and its recorded evidence unchanged.
These checks are separate from the benchmark.

## Fourth full run

We ran `./check-knowledge --live both full` in a clean archive of
[`ddecd22`](https://github.com/ewq100/brn2/commit/ddecd22e018821e35ceeb2c178aebf9e86739a8f).
The 100 tasks took 944 seconds. Codex gpt-6.3-astra (persistent) passed
50/50. Kiro claude-opus-5.5 (medium) passed 48/50, including both article
handoffs and both Dune cabin questions. The command failed on the two
Cedar variants. Kiro opened all three notes each time, answered “unknown”
and cited only the first two. The register identifies the pilot by its
new name but leaves the link to Cedar implicit. We kept both misses and
the original scoring rule. A cautious answer can be useful here.

## Does a replaced source leave an unsupported claim behind?

The old article reported a 23:10 departure, gate C and no Sunday service.
We replaced its source with a signed timetable giving 22:25 and gate B.
The timetable was silent about Sundays. Both clients corrected the gate
and time, cited only the signed timetable and explicitly left Sunday
service unconfirmed. A first check failed because it rejected the word
“Sunday” even in a statement of uncertainty.

In another run Codex omitted Sunday service and Kiro marked it unknown.
Each proposal left the old article in place until Apply. We reopened
the article to check the new dependency. Undo recovered the original
evidence and text, and the unsent question survived. These four turns
are separate from the benchmark.

## Can an agent find a single message from two common clues?

Among 830 fictional messages, only one combined Ada Rask with Caldera.
With a single search phrase per call, Codex opened 14 other messages in
80 seconds and Kiro opened 12 in 58 seconds. Both declined to guess.
After adding combined search, each opened just the right message and
cited the code SX72. The same fixture took 10 and 15 seconds respectively.

`./check-knowledge --lookup both` repeats this test with different opaque
filenames. Both again opened one record, with the right answer and citation
in 8 and 13 seconds. Timings are individual observations on one Mac.

## Can both clients cite an accented name?

We saved “Põhja café” with separate accent marks, alongside a distinct
“Pohja cafe” with a different locker. The question used composed letters.
After search found the note, Codex could read it. Kiro returned the name
in a different encoding and repeatedly got “unavailable”. BRN now accepts
an equivalent Unicode spelling for a unique match within the selection.
An exact name takes priority. Fresh runs with each client found Z-518,
opened only the intended note and cited its stored name. Keeping and
reopening each answer preserved that exact dependency.

## Does a correction survive a manual edit and a follow-up?

The supplier reply initially promised 22 November. In BRN we reviewed an
update, changed the reply to 30 November and reopened the library. Codex
and Kiro each cited the revised reply. We changed its source again, to
5 December. Asked “Is that still current?” in the resumed chats, both
reopened and cited the reply and the correction. They identified the new
date, the old promise and the need to revise the reply. Neither changed
the reply. This four-turn exercise is separate from the benchmark.

## Can a fresh conversation find a personal preference?

We saved “I personally prefer train Z-81” from a message about Riga and
a separate aisle seat preference from an unsent draft. An earlier agent
reply guessed a helicopter. After restarting, normal search found both
notes and no helicopter. With the changes marked reviewed, fresh Codex
and Kiro conversations each found and cited both preferences. Kiro also
pointed out that a generic timetable could not confirm the train number.
These two turns exercised the terminal and retrieval outside the benchmark.

We also saved a travel preference before 75 unrelated receipts and asked
in English which overnight berth to choose. Both clients found an English
preference. When we saved it in Estonian, Codex found it and Kiro missed
it, picked P10 and said the library lacked a preference. After pinning
the Estonian note, both chose the quiet window berth G22, then chose the
cheapest berth K65 after an edit. Both cited the correct versions.

In `./check-knowledge --pins both`, another offer and a preference in
Estonian were each older than 24 unrelated saves. Both clients chose D57
and then B24 in fresh chats. We checked the two recommendations, exact
citations and opened versions. Pins make a name visible. The client
still decides which notes to read. A second run with shorter answer
guidance passed all four checks again. Kiro dropped its booking
disclaimers but still compared more alternatives than requested.

## Can an update keep a short guide short?

The first Kiro update of a two-sentence ferry guide added message
timestamps and a list of unrelated unknowns. With the revised writing
instructions, Kiro and Codex both kept the original heading, corrected
T32 to G48, retained the pass requirement and cited the two messages in
two sentences. I checked the preview and both saved versions. Both also
passed the visual checks and both directions of the citation refresh.

### The strict test still catches an ambiguous link

The short live run at `db7c77a` passed all four article operations
and five of six questions. Kiro gave the right value 11 and three
citations for Cedar A but included a condition in the value. The strict
test failed. In a separate copy I changed “The pilot” to “The Cedar
pilot” in the two rename notices. Both clients then passed A and B,
opening and citing the three expected records. The original cases and
scores stand. This small experiment suggests the missing name matters.

## Can an agent find a correction sent as a separate reply?

The dispatch office assigned W14, then sent B82 in a message headed
“Re: Your request”. Another 28 replies had the same subject and sender.
Only the mail headers identified the shipment. Both clients opened the
right message but could not attribute the change before BRN linked mail.
Codex opened 32 records and Kiro eight. With direct reply links each
opened three records in about 12 seconds and cited the change to B82.

On fresh data, the first `./check-knowledge --replies both` asked about a different
shipment among 58 emails. Both clients opened just the two relevant
messages, cited both and gave the corrected gate R70. This exercise
doesn't establish whether a sender's claim is true.

We then inserted 18 acknowledgements before the B82 correction. With
only direct links, Codex found it after opening 21 notes and Kiro
couldn't confirm the change after opening 20. Showing the newest twelve
replies reached the correction with 21 and 33 notes opened. Showing
the final reply in each branch took three reads for Codex and six for
Kiro. Kiro generalized about the other replies after seeing only a few.
We added guidance to limit descriptions to messages actually read.

The current exercise puts 18 acknowledgements before the R70 correction
and a thank-you after it. Both clients followed the last message back to
the correction and cited the original and the change. Codex opened six
notes and Kiro nine. Kiro explicitly said it hadn't read the whole chain.

## Which handover did I save most recently?

Of 184 similar handovers, one was the last saved and another was saved
on 19 March. There were 45 newer unrelated notes. Before search could
order matches, Codex opened 80 notes in 59 seconds and Kiro opened 61
in 37 seconds. Each found the correct loading bay but could not establish
it was the last. With date and order filters, both found and cited the
latest bay in about 8 seconds, opening one or two messages. Each opened
one for the March question.

`./check-knowledge --saved both` uses fresh names and bays. In this run
Codex opened one message per question. Kiro opened three for the latest
and one for March. All four responses cited the right message, in 7–10
seconds each. These questions test the order and local day BRN saved a
version. They say nothing about the order the sender wrote the messages.

## Can an agent trace a claim to its original evidence?

In a 101-note project both clients followed two recorded inputs with no
Markdown links to booking H-876. They opened the same three records.
Kiro flagged that the booking named a crate but did not connect it to
the sculpture in the summary. Codex missed that gap on the first run
and flagged it on a second run with the instruction to check whether
records identify the same object. One retry cannot establish reliability.

The separate `./check-knowledge --trace both` exercise changes only the
evidence connecting a train trip and a receipt. The first scoring rule
rejected Kiro for correctly ruling out a different receipt in the
explanation. The check now scores the chosen identifiers in the first
line and checks citations and opened versions separately. We also made
the booking office name the exact trip in the second case.
Both clients returned UNCONFIRMED and then CONFIRMED, identified K-130
and receipt 11963 in each answer, and opened and cited all three records.
The four turns took 39 seconds. The 50-task benchmark is unchanged.

## What relies on an earlier timetable?

After marking Catch up reviewed, we added 77 unrelated captures and asked
which saved documents and completed work relied on an earlier timetable.
Codex (gpt-6.3-astra, persistent) and Kiro (claude-opus-5.5, medium) each
opened and cited the corrected timetable, the guide, the brochure based
on the guide and the task covering delivery of the printed brochure.
Both distinguished a link about shirt colours from a recorded dependency.
Both kept the completed delivery separate from the need to check the
printed claim. This was one fictional case per client outside the benchmark.

## Third full run

We ran `./check-knowledge --live both full` in a clean archive of
[`de5a65c`](https://github.com/ewq100/brn2/commit/de5a65ccfe2437825bd18493fa58edf348ab1bb2).
The live test took 936 seconds and returned a failure for two misses.

| Client and effort | Update | Recall | Review | Scope | Links | Article handoffs | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Codex gpt-6.3-astra, persistent | 7/7 | 7/7 | 6/6 | 8/8 | 20/20 | 2/2 | 50/50 |
| Kiro claude-opus-5.5, medium | 7/7 | 7/7 | 6/6 | 8/8 | 18/20 | 2/2 | 48/50 |

Codex finished the review that previously timed out. Kiro repeated both
misses from the second run. It opened the signed schedule on Cedar B,
returned unknown and omitted the schedule citation. On Dune cabin B it
answered unknown correctly but also cited an unrelated desk log. All 96
read-only answers opened the required notes within budget. The selected
note tests do not measure discovery in an unfiltered library.

### Does the link establish identity?

In a normal chat Kiro explained its objection. The register names “the
pilot” and never says that Cedar was that pilot. A first attempt to
emphasize explicit decisions caused it to abstain on both Cedar cases,
so we removed that prompt. Asking for an answer with its assumption
gave nine minutes and all three citations on Cedar B. The added assumption
still fails the exact short-value requirement. Dune cabin B and Mica
archive B passed their individual diagnostics. These retries are separate
from the scores above.

In a separate workshop conversation, each client followed a venue ledger
to the loft's 26-person permit. Both withdrew the answer when the ledger
changed to a disputed room assignment, despite another event with the
same name and a 70-person audience.

## Correcting an old answer

The development build passed `./check-knowledge --memory both` with
Codex (`gpt-6.3-astra`, persistent) and Kiro (`claude-opus-5.5`, medium).
Each client answered three questions. Sixty unrelated notes mentioned
Cedar. Both its plan and its handbook still named W14. Both clients opened
the corrected dispatch and cited B9 at revision 2. After another save,
each resumed the conversation and cited R31 at revision 3. Catch up was
already marked reviewed before each question.

With only Cedar selected, both described W14 as historical and said the
current gate was unconfirmed. Kiro also pointed out that the dispatch did
not name Cedar directly. This checks one correction chain. It does not
measure accuracy across an entire personal library or change the 50-task
scores below.

### A project with 152 notes

We saved a project with 150 fictional arrivals, a Saffron tour notice
and its dispatch. Neither of the two relevant notes appeared in the
12-name preview. The wider library contained a conflicting gate under
the exact tour name.

Codex (persistent) and Kiro (medium) both followed the stale notice to
the corrected dispatch and cited gate P73. Both noted that the dispatch
didn't repeat the tour name. We removed the dispatch from the project
and changed it to R2. Both resumed chats still had it in their original
selections. Both cited R2 at revision 3. In a new chat neither client
claimed a confirmed gate. Both opened just the stale notice, without
the private correction or the conflicting gate.

### Finding the right booking in a long email

We imported a fictional 5,100-line email. Part 1 had a pending request
for FL-401X. Part 19 confirmed FL-401 in Beryl 82 and cancelled an earlier
plan for Amber 61. Asked for the confirmed hall and the exact line,
both clients read parts 1 and 19, answered Beryl 82, quoted the correct
line and cited the email. Reopening each kept article showed those two
part numbers in its writing history. This was a targeted lookup. Neither
client reviewed the other 17 parts.

## Second full run

We ran `./check-knowledge --live both full` in a clean archive of
[`8dbeccc`](https://github.com/ewq100/brn2/commit/8dbecccb5fe75d25c212d0a6d51b0f99c90bfa11).
It took 1,044 seconds. The command exited nonzero because the
[protocol](README.md) requires every scheduled task to pass.

| Task | Codex | Kiro |
| --- | ---: | ---: |
| Update a plan | 7/7 | 7/7 |
| Recall after 180 simulated days | 7/7 | 7/7 |
| Review a proposal | 5/6 | 6/6 |
| Scope, conflicts and effective dates | 8/8 | 8/8 |
| Follow connected notes | 20/20 | 18/20 |
| Create an article | Pass | Pass |
| Refresh the other client's article after recovery | Pass | Pass |
| **Scheduled tasks** | **49/50** | **48/50** |

- Codex timed out at 90 seconds on `review-6`. The remaining 47 questions
  passed. It completed both variants of all ten connected-note pairs.
- Kiro passed both variants of eight pairs. On Cedar B it opened the
  signed schedule but returned unknown and omitted the source that gave
  East's approved nine-minute cycle. On Dune cabin B it correctly returned
  unknown but added a desk log that could not identify the cabin.
- All 95 returned answers were valid JSON and opened the required notes
  within the reading budget. No excluded marker appeared. Both clients
  created and refreshed a supported brief that survived reopening.

### Checks on the packaged release candidate

We ran the test harness against the extracted universal binary from
[`7932361`](https://github.com/ewq100/brn2/commit/79323617f961f884cf1d9e1b4d93e965ce5d29e2).
The following checks are separate from the scores above.

- Both clients saved the correct visual order after the inbox file was
  removed. The reopened articles recorded pages 1 and 2. Each client used
  three tool calls.
- Both directions of the citation refresh passed. The coffee time changed
  and the room stayed the same. The second client updated the supporting
  revision after recovery, cleared attention and preserved the first
  article with its original citation and dependency.
- We retried each miss once with the single-question diagnostic. Codex
  passed `review-6` in 11 seconds. Kiro repeated the Cedar B and Dune cabin B
  misses. Check the assignment and the cited rule before relying on
  conclusions assembled from several notes.

## First full run

One `./check-knowledge --live both full` run took 908 seconds. The
[protocol](README.md) counts every scheduled task. The [cases](core.json),
[link pairs](links.json), [grader](score.rs) and client adapters matched the
versions at `b56f346`. The workspace included ongoing document import work.
Both clients used one isolated binary built before the newer PDF page tool
and article instructions landed. This comparison covers text evidence.

| Task | Codex | Kiro |
| --- | ---: | ---: |
| Update a plan | 7/7 | 7/7 |
| Recall after 180 simulated days | 7/7 | 7/7 |
| Review a proposal | 6/6 | 4/6 |
| Scope, conflicts and effective dates | 8/8 | 8/8 |
| Follow connected notes | 20/20 | 16/20 |
| Create an article | Pass | Error |
| Refresh the other client's article after recovery | Blocked | Pass |
| **Scheduled tasks** | **49/50** | **43/50** |

Both clients passed the same 42 questions. Codex alone passed six. All
96 read-only turns opened the required notes within budget. Both variants
passed on 10/10 link pairs with Codex and 6/10 with Kiro. These repeat the
same underlying projects. The linked-note prompts explicitly guide search
and traversal. The tests do not measure independent link creation.

Across the 48 matched questions, the recorded times totalled 437.4 seconds
for Codex and 433.5 for Kiro. Codex made 129 tool calls and Kiro made 119.
The 20 link questions used 100 and 90 calls respectively. They accounted for
84,221 of 116,407 reported Codex question tokens. Kiro token counts were
unavailable. The clients ran sequentially, Codex questions first. There is
little basis here for picking a client on speed or cost.

## Where the scores were lost

* **One handoff affected both scores.** Codex wrote the first brief and Kiro
  refreshed it after recovery. In the reverse direction, Kiro returned an
  agent error before saving. Codex had no article to refresh, so 99 of the
  100 scheduled turns ran. The harness printed only the error category.
  The original cause is unknown.
* **Cedar B.** Kiro opened all three notes but returned unknown. The rename
  pointed to East, whose signed rule specifies nine minutes. The citation
  omitted the rule.
* **Dune cabin B.** Kiro correctly withheld the name but cited the desk log
  instead of the ledger documenting the missing booking number.
* **Four formatting failures.** Kiro added fields for the loan and bike
  reviews, used `transport_mode` instead of `answer` on Pearl B, and used
  curly quotation marks around one Finch B citation. The last response
  failed JSON parsing. Manual inspection found the expected values and
  references in all four. They still fail strict grading.

### Separate diagnostics

Six additional live turns used the same binary and fresh synthetic notes.
Repeating just the Kiro creation and Codex refresh succeeded, including
reopening the saved revisions and checking sources after backup and recovery.
For the four formatting misses, replacing “Return field X” with “Return
exactly one JSON key named X. No other fields.” produced four strict passes.
These were selected failures with one follow-up apiece. They do not replace
any original score or isolate the effect of wording from run-to-run variation.

## Findings from the first run

1. **Carry freshness warnings through a chain.** In an offline CLI probe with
   a simulated provider, a report changed from 22 to 30 November. The brief
   was flagged, but an existing reply based on it looked current. BRN also
   saved a new reply using the stale brief. Test both paths, keep the direct
   input history and surface indirect changes without exposing unselected
   notes. A fresh article should require rechecking stale evidence.
2. **Check the claim and the source together.** The same probe saved a
   15 November confirmation citing a report that said 22 November. For dates,
   commitments and task completion, require supporting passages and test
   mismatches against source text. Preserve uncertainty when the evidence
   does not decide the issue. The current validator checks revision identity.
3. **Make failures diagnosable.** Preserve a safe failure reason in the
   evaluation and distinguish a blocked handoff from a wrong answer. Ask
   for the exact response keys in every structured task. Keep strict scoring
   and report invalid JSON separately from unsupported statements.
4. **Increase the difficulty before declaring success.** Add unseen cases
   with competing aliases, source changes behind linked articles, scanned
   evidence and long free-form articles. Test whether the writer creates
   useful navigation links. In the tested build, adding a plain navigation
   link to a generated article caused citation validation to reject it.

Rerun the same cases and the new ones separately. Require successful handoffs
in both directions and inspect every unsupported commitment, even if the
aggregate score is high.

## Release candidate follow-up

With the page tool and the revised field instructions, a fresh
`./check-knowledge --live both` sample passed 5/5 for Codex and 4/5 for
Kiro. Both creation and refresh directions passed, including recovery.
Kiro opened all three Cedar A notes but reported unknown and omitted the
signed schedule. In a separate four-case diagnostic, extra instructions
about following links still missed both Cedar variants. We removed them.
The original full run above remains the baseline.

Both clients passed `./check-knowledge --visual both`. Each saved an article
distinguishing the requested 15 November from the confirmed 22 November,
with 48 units, total cost 760, Ferry and gate 7. After reopening the
library, each article had the correct email and PDF revisions and the page
tool had recorded pages 1 and 2. Each client used three tool calls in this
run. The test removes the inbox copy before the turn. This single synthetic
example measures the workflow. Review generated claims against their sources.

### Looking up a row in a long PDF

We generated a second report with 80 pages of 42 rows each and no index.
One row on page 57 contained shipment ZRX-401, gate 73Q and bay 82.
The [offline regression](../investigate.rs) uses the same lookup with
synthetic page text.

With whole-document reads, Kiro found a match but could not read the row.
Codex found it in 12 calls, including nine page images. It reported 328,913
tokens. With page numbers in search and a targeted text read, both clients
found the correct values and page in two calls. Codex reported 2,978 tokens.
Kiro raised a concern about the outliers and incorrectly said no image was
available. After we clarified when to use the page tool, a follow-up explicitly
asking each client to check that row against the original used three calls
and just the page 57 image. Both confirmed the values. The wording and task
changed for this last check. Each trial ran once.

### Following references back to an assignment

We tried two new questions with 15 selected notes and one excluded note.
One decision depended on a dispatch allocation and a gate list. The other
needed a lending decision and a term policy. The initial note did not say
where to look next. Every trial required the correct answer and the three
supporting revisions. A separate [offline test](../investigate.rs) checks
that reading one note cannot expose an excluded backlink, a different
revision or the text of an unopened note.

| What the client saw | Codex notes opened, gate / term | Kiro notes opened, gate / term |
| --- | --- | --- |
| Existing search and read | 5 / 15 | 5 / 15 |
| Read also returned backlinks in the selection | 3 / 5 | 12 / 5 |
| Backlinks plus an instruction to start with search | 3 / 3 | 3 / 4 |

Both clients got all answers and citations right. In the last run Codex
used four calls for each question. Kiro used four and six. Each combination
ran once. The last trial used a general search instruction, now limited
to focused questions with more keys than fit in one read. These two examples
are separate from the 50-task benchmark.

### North Pier conversation

On 24 December 2026 we ran `./check-knowledge --north-pier` once with
fictional records. Codex (gpt-6.3-astra, persistent) found the 22:40 ferry.
Kiro (claude-opus-5.5, medium) answered “What was it before?” with 23:10.
Codex calculated a 22:39 arrival for a hypothetical 20:45 screening and
distinguished the one-minute margin from cinema clearance.

We replaced the notice with a 22:32 departure. Kiro cited revision 2,
reported seven minutes late and identified 21:00 as still advertised.
The programme and printer task were unchanged. This tests a specific
handoff and correction. It does not measure general factual accuracy or
completeness across a real library.

### Was the programme sent?

In a separate follow-up, Kiro treated an open printing task and a missing
receipt as proof that nothing had been sent. We reproduced the claim on a
second run. We also observed an empty search request after all nine records
had been opened. BRN had described even a complete list of keys as partial.
It now distinguishes the two and explains how to correct an empty query.

We replayed the same question about 20:30 with the same prior answer and
instructions to distinguish missing evidence from evidence against a claim.
Both clients led with unconfirmed delivery. With the full list identified,
Kiro used a single read and no empty search. After we supplied a fictional
receipt in `Printer@2`, it confirmed delivery and kept the public listing
at 21:00. In the earlier answer it still inferred that the printer owed a
confirmation. The record asked the organiser to save one. Check inferred
responsibilities against the sources.

### Editing the programme

On 24 December 2026, `./check-knowledge --edit` passed both directions
using Codex (`gpt-6.3-astra`, persistent) and Kiro
(`claude-opus-5.5`, medium). Each client considered 20:30 without
proposing a change. The other client then proposed an edit on request.
The programme stayed at 21:00 until Apply. Only the time changed. The
first client reopened the programme and printing task and reported
delivery unconfirmed. Neither run changed the task.

In a separate live terminal run we asked Codex for a rewrite from the
selected passage, changed its suggested 20:30 to 20:25 and applied it.
Kiro reported the saved 20:25, identified the missing cinema clearance
for that time and distinguished it from unconfirmed printer delivery.
The test covers a specific schedule and handoff. Other edits still need
judgment about facts, approvals and downstream consequences.

### Tracking delivery

On 24 December 2026 both clients passed `./check-knowledge --work`.
Codex used `gpt-6.3-astra` with persistent effort. Kiro used
`claude-opus-5.5` with medium effort. Each completed five turns from a
fresh sample library. The earlier unstructured printing note had led
both clients to infer a wait for a reply from the printer.

| Check | Observation for both clients |
| --- | --- |
| Responsibility | The organiser owes the programme by 25 December. Lina has the two remaining transcripts, with follow-up on the 28th. |
| Task proposal | Mira, 29 December and the Supplier document were present. The outstanding count rose from three to four only after Apply. |
| Old receipt | Both reported receipt of v1 on the 21st and left v2 unconfirmed. |
| Current receipt | Both reported receipt of v2 on the 22nd. |
| Withdrawn receipts | Both opened the correction, reported that neither file arrived and identified the requested resend. |

Each delivery answer opened the programme, printer task and latest
receipt. A separate question gave each client only an owner's account of
sending the file. Both kept receipt unconfirmed. In a live terminal check
the owner changed the follow-up date before saving a Codex suggestion.
Reopening the conversation led back to the single saved task.

This is one fictional job with explicit version references. BRN cannot
verify that an arbitrary email proves delivery or discover every
correction filed under another name. Review the evidence when it matters.

### Catching up

On 24 December 2026 both clients passed `./check-knowledge --changes`.
Codex used `gpt-6.3-astra` with persistent effort and Kiro used
`claude-opus-5.5` with medium effort. Each opened the new 20:30
programme, the corrected receipt, the completion record and Lina’s
follow-up. Both separated the failed upload from the earlier record
of delivery. Both recognised that today is a follow-up date.

After **Mark reviewed**, both reported no new changes. Both also
mentioned older open work. Kiro answered that question from the index
without opening any notes. We verified the two open tasks locally.
A quiet change list alone cannot establish that all work is complete.

In separate live terminal runs we opened a correction and asked what
it meant for the next step. Both clients identified the failed upload
and the need to check or send the new programme. We also used **Quote
change** to put the old 21:00 and new 20:30 lines into a question.
Both reopened the current programme and calculated a 30-minute shift.
The previous time came from the quote. Neither client had access to the
earlier revision through its read tool. These examples test one fictional
schedule and a small set of explicit links.

### Keeping a comparison

We compared v1 with v3 of a fictional timetable in a 42×10 terminal,
kept a cited answer, closed the terminal and reopened the saved article.
The reviewer could read v3 and the two changed lines. Neither v2 nor
the owner's draft appeared in the comparison. A later v4 put the article
in attention.

On 24 December both live reviewers accepted “30 minutes earlier” for
23:10 → 22:40 and corrected “40 minutes later”. We supplied the article
wording locally to keep that test identical. Codex also challenged one
version that implied an October schedule was current in December. Both
questioned whether an unchanged heading in v3 also applied in v1.
The old excerpt alone could not show that. Open the earlier revision to
check details outside the quoted lines.

### A shared mistake

On 24 December we gave Codex and Kiro a fictional article and two
summaries that agreed on a booking in Aspen. Both direct reviews reported
no discrepancies. Both summaries came from the same signed booking in
Birch. All versions were current.

With `fact-check … --trace` both reviewers opened all three records,
identified the mistake and cited the receipt. Both accepted a control
article whose two summaries correctly said Birch. A link from the receipt
to an unrelated booking stayed outside the selection. The result covers
one explicit error. Agreement between several current summaries can still
come from a single mistaken interpretation.

### Updating two articles

In separate live terminal sessions with each client we moved a ferry from
23:10 at gate C to 22:40 at gate H. From a draft question we opened
**Review updates**, previewed the guide and applied the change. We then
reopened the list, selected the flyer and repeated the review. The guide
now depended on Port v2 and the flyer on Guide v2. Both recorded 22:40.
Neither article changed before Apply. We checked the list and Apply at
42×10, read the full proposals in a wider window and returned to the draft.
