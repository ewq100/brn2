# BRN 2

A terminal-first experiment in personal knowledge for **one owner**. The goal is
to resume work with a different AI agent and still know what you decided, why,
and what needs your attention.

Today the executable saves, reads and restores local text notes. Use disposable
data. There are no provider connections yet.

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
The last argument to a write is the revision you last saw, with zero for a
new note. This low-level interface lets a script detect a late edit without
asking the owner to approve each change.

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

## Next experiment

Give one agent a fictional delivery decision and a conflicting request. Close
the app. Ask a second agent to draft a reply. Check the date, evidence and
saved note after reopening. Change the decision during the run and see whether
the draft is flagged. The current revision check only covers the note being
written.

Start with a scripted agent so anyone can replay the case. Then try Codex
and Kiro through their official local clients. Keep live sign-in and model
quality checks separate from the repeatable tests. Add Copilot and
Antigravity after that handoff works.

SQLite is a starting point. Try Markdown with Git against the same journeys
before settling the storage question. Keep one source of truth. Compare a
small scoped query interface with an isolated command environment before
adding individual agent tools.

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
