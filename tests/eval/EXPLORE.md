# Linked evidence experiment · 25 December 2026

**Keep `explore` opt-in.** It found the required records in all 20 scripted
cases using 75% fewer calls. The responses were only 8.3% smaller and
local retrieval took slightly longer at the median. We have no live
measurements of answer quality, tokens or time saved.

[Issue #1](https://github.com/ewq100/brn2/issues/1) started from
[4593d7a](https://github.com/ewq100/brn2/commit/4593d7a6542f68716cc95e806c8ba4fccd342728).
The last main commit before this experiment was
[f34119f](https://github.com/ewq100/brn2/commit/f34119f2f69985b9a6d95437b8d4a598f56d4da7)
with automatic memory. Both arms below used the same
[16927bf build](https://github.com/ewq100/brn2/commit/16927bf112bf8c7878f3d6d7cd1ab29a55bf2a52).
This keeps the underlying search, fixtures and compiler identical.

## Reproduce the offline comparison

Run `./check-knowledge --explore` from the repository root after setup.
It runs the [boundary checks](../explore.rs) and the [retrieval
comparison](explore.rs) in release mode. It uses no accounts or model calls.

| Metric across 20 linked questions | A · Search and read | B · Explore | B minus A |
| --- | ---: | ---: | ---: |
| Complete evidence sets | 20/20 | 20/20 | 0 |
| Required revisions returned | 56/56 | 56/56 | 0 |
| Extra records | 4 | 4 | 0 |
| Excluded records disclosed | 0 | 0 | 0 |
| Tool calls | 80 | 20 | −60 |
| Tool result bytes | 8,525 | 7,821 | −704 |
| Median local time per case | 283.5 µs | 317 µs | +33.5 µs |
| p95 local time per case | 386 µs | 433 µs | +47 µs |

This run used macOS 27.3.1 on arm64 with Rust 1.100.0. Across nine further
runs of the same compiled test, the median of the per-run medians was
222.5 µs for A and 237 µs for B. The median p95 was 287 µs and 266 µs
respectively. The p95 regression in the first run varied on repetition.

Each arm starts from a known literal subject in a fresh 30-note SQLite
selection with one more record outside it. A searches for the subject,
then reads one note at a time following links and backlinks. B makes one
`explore` call. Both use the production scope and search code. Arm order
alternates. The clock covers local tool execution, excluding setup,
client transport and grading. Bytes count compact JSON results only.
Choosing a good query and interpreting the evidence remain model tasks.

The [strict grader](score.rs) also checks two handwritten examples against
the records actually opened. Cedar needs the rename notice to support 11.
Pearl order B needs “unknown” after the assignment was withdrawn. Both
examples fail when the connecting citation is removed or the value is wrong.
Neither example contributes to an answer accuracy score.

## What the optional tool does

Launch `BRN_EXPLORE=1 brn2 tui` on macOS to try it. An ordinary launch
keeps the existing tools and instructions. The agent can still search or
read. An attached historical comparison continues to require a full read.

The [tool](../../src/scope/explore.rs) ranks literal matches inside the
turn's selection, follows at most two hops and considers up to 16 visible
connections per record. These include links, backlinks, saved evidence,
newer visible sources and email replies. A link explains how records are
connected. The wording determines whether a decision changed.

Up to four passages fit within 8 KiB of JSON. Only returned passages
count as opened. A clipped passage carries its revision, page or part
where applicable, and an excerpt flag. Follow up with a read when the
response is incomplete. A busy record can exhaust the limit before a
relevant correction appears.

## Live comparison pending

The [paired runner](paired.rs) is separate from the historical
[knowledge results](RESULTS.md). No live runs were made for this report.

| Explicit command on macOS | Maximum paid or subscription turns |
| --- | ---: |
| `./check-knowledge --explore codex` | 180 |
| `./check-knowledge --explore kiro` | 180 |
| `./check-knowledge --explore both` | 360 |

Use the last command for the full comparison. Each client gets both arms
on the same machine, with a fresh session and library per question,
identical neutral prompts and alternating order. A uses `BRN_EXPLORE=0`
for search and read. B adds the tool with `BRN_EXPLORE=1`. Every attempt
counts, including failures, timeouts and cases where B ignores the tool.
There are no retries.

- New libraries use Codex `gpt-6.3-astra` with `persistent` effort and
  Kiro `claude-opus-5.5` with `medium` effort. Record the reported model,
  effort and build with the results. Limits are 90 seconds and 12 tool calls.
- Each arm repeats the 20 linked questions three times and asks the other
  28 once. The linked budget is four notes, counting every passage
  returned by `explore`, including repeats. Create and refresh an article
  separately in each direction when both clients participate.
- Report strict passes, both variants correct out of ten pairs per run,
  failure categories, per-case regressions, tool calls, local retrieval
  time, end-to-end median and nearest-rank p95. Measure from submitting
  the CLI request through its response. Keep each client and group separate.
- Record total tokens, input, cached input, output and tokens per strict
  pass. Missing counters stay unknown. Keep any reported subtotal separate.
  Publish only synthetic results and aggregate counters.

Enable by default only if linked questions use at least 30% fewer tokens
and 50% fewer calls, median answers are faster and strict accuracy holds.
Review every ordinary-question or p95 regression, any disclosure and both
handoffs before deciding.
