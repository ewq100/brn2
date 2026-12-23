# BRN 2

A terminal-first experiment in personal knowledge for **one owner**. The goal is
to resume work with a different AI agent and still know what you decided, why,
and what needs your attention.

The CLI saves, reads and restores local text notes. [SQLite stores notes and
history](PLAN.md#3-storage-decision). Use disposable data. The optional handoff
test runs two live clients. The app itself stays local.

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
cargo run -q --frozen -- --data-dir "$demo" read delivery
printf 'Delivery on 29 November' | cargo run -q --frozen -- --data-dir "$demo" save delivery 1
cargo run -q --frozen -- --data-dir "$demo" restore delivery 1 2
cargo run -q --frozen -- --data-dir "$demo" read delivery
```

The last read returns the 22nd at revision 3. Revision 2 remains recoverable.
The base revision is the one you last saw, with zero for a new note.

If a draft relies on another note, include its observed revision in the save.
For example, the restored delivery note above is at revision 3.

```sh
printf 'We confirm 22 November' | cargo run -q --frozen -- --data-dir "$demo" save draft 0 --if-current delivery 3
```

Repeat `--if-current KEY REV` for each input. A missing or changed input
rejects the whole save. Read the changed note and reconsider the draft before
retrying. The check applies at save time only. BRN does not track those links
afterward or recheck them when you explicitly restore an old revision.

Commands print one JSON result to stdout. Failures print JSON to stderr and
exit with 1 for storage, 2 for invalid input, 3 for a stale edit or 4 for a
missing note or revision.

## Verify a change

Run `./check --offline` after the first setup. To see the actual command
sequence, including the rejected write and the saved result, run

```sh
cargo test --frozen --test cli late_edit -- --nocapture
```

The same [check](check) runs locally and in [CI](.github/workflows/check.yml).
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

For the live version, sign in with Codex and Kiro CLI first. This opt-in test
sends synthetic prompts to the two services and uses subscription quota.
It requests one Codex `gpt-6.3-astra` decision and two Kiro
`claude-opus-5.5` drafts. The test passes text between local CLI processes.
Keep it separate from automated checks.

```sh
cargo test --frozen --test handoff codex_to_kiro -- --ignored --nocapture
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
