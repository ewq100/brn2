# BRN 2

A terminal-first experiment in personal knowledge for **one owner**. The goal is
to resume work with a different AI agent and still know what you decided, why,
and what needs your attention.

The CLI saves, searches, reads and restores local text notes. [SQLite stores notes and
history](PLAN.md#3-storage-decision). Use disposable data. The optional handoff
tests pair four local agent clients. The Mac app stays local. On macOS,
the explicit `ask codex` command sends a question and selected evidence
to Codex.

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

Search returns matching keys and revisions in key order. It looks for a
literal substring in each current key and body, ignoring case. Use `read`
to open a result. The owner CLI searches the entire workspace.

Outside the interactive prompt, commands print one JSON result to stdout. Failures print JSON to stderr and
exit with 1 for storage, 2 for invalid input, 3 for a stale edit or 4 for a
missing note or revision. Agent failures exit with 5.

## Try the Mac prototype

On macOS 14 or newer with Swift and the macOS SDK, build the local app and
open it. Choose **Try a sample** for a temporary fictional workspace. Open
**Supplier reply** under **Attention** to compare the original delivery
report and the update beside the draft. Edit the text and press ⌘S.

```sh
./mac/build
open target/BRN2.app
```

Choose **Open workspace** to use an existing BRN directory or an empty
folder. Use **New note** to create a note or link it to the current source.
Search runs on Return. **Reload workspace** picks up changes from Terminal.
When a competing edit blocks a save, **Save copy** preserves your text as
an independent note. The original stays in the library.

The [Mac app](mac/BRN.swift) bundles the CLI. Rebuild after changing either.
It keeps one unsaved working copy per folder in `.brn2-draft.json`. Reopen
the same folder to resume it. Use one Mac window per folder. A backup
includes only committed revisions. The app runs locally and makes no
agent calls.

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

## Resume work

Use an ordinary note called `brief` for current work. `resume` returns the
brief, ten most recently changed notes and an attention list. `attention`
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

Import copies UTF-8 text and remembers its original path. Identical repeats
return `changed: false`. Use a separate key after a local edit or when
switching files. Reimport explicitly to refresh. `sources KEY [REV]` lists
the path and the exact revisions used, alongside the current revisions.
`read KEY REV` opens that evidence without changing history.

## Back up and recover

```sh
cargo run -q --frozen -- --data-dir "$work" backup "$work/snapshot"
cargo run -q --frozen -- --data-dir "$work/recovered" recover "$work/snapshot"
cargo run -q --frozen -- --data-dir "$work/recovered" resume
```

Both commands copy a consistent SQLite snapshot, check its integrity and
refuse to overwrite an existing database. Choose a fresh destination for
each backup. It contains imported text and history. Original files stay
where they are. Store important backups on a separate device.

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

Each revision tracks only the direct inputs named on that save. Saving
without inputs starts an independent revision. Restoring a draft copies
the original text and input revisions, so a warning can return. Older
workspaces open automatically. Revisions saved before tracking began have
no recorded inputs.

## Verify a change

Run `./check --offline` after the first setup. To see the actual command
sequence, including the rejected write and the saved result, run

```sh
cargo test --frozen --test cli late_edit -- --nocapture
```

The same [check](check) runs locally and in [CI](.github/workflows/check.yml).
On macOS it also type-checks the native view and runs the [Mac workflow](mac/Check.swift)
against the compiled CLI.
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

## Ask Codex about selected notes

On macOS, sign in with ChatGPT through the official Codex CLI. Use the
fictional notes above for this experiment. This command consumes subscription
quota and makes the listed notes available to Codex.

```sh
printf 'What changed since the brief was written?' | cargo run -q --frozen -- --data-dir "$work" ask codex brief report
```

Name at least one key. BRN captures the current revisions together before
starting a turn. It sends the question and selected keys. Codex can search
these snapshots and open them in batches. It can see the text it opens,
including anything private written in it. The tools omit local file paths
and the names of other inputs. A note with changed inputs carries a warning.
Include the original evidence in the selection when you want it consulted.

The result includes the model, subscription route, reported token count
and `opened` with the revisions BRN served. Check those against the answer.
BRN never saves an answer automatically. A turn is limited to 12 tool calls
and 90 seconds. The command requires an App Server with isolated dynamic
tools and fails if the model, provider or sign-in route is unavailable.
Kiro, Copilot and Antigravity remain available in the handoff tests.

## Replay an investigation

The [scripted investigation](tests/investigate.rs) starts with a question about
a supplier. Search finds possible sources. One read can open several keys.
The test limits both tools to four fictional notes and probes a private note
by search and by key. Only the test driver can save. It checks the citations
against opened revisions, reopens the draft and tries a stale update.

```sh
cargo test --frozen --test investigate -- --nocapture
```

On macOS, the [live version](tests/investigate/codex.rs) exercises the actual
`ask codex` command with the local Codex subscription. It asks
`gpt-6.3-astra` to investigate without giving it any dates. A separate turn
tests native Stop on the first tool request. Both use subscription quota.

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
