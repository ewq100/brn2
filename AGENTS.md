# BRN 2

Keep it simple. This is an experiment for one owner on one Mac. Prefer the
smallest change that solves a problem you can reproduce. Skip team roles,
approval workflows, compatibility layers and speculative abstractions.
Delete experiments that lose the comparison.

- For product direction, storage or agent experiments, see [the plan](PLAN.md)
  and its [next change](PLAN.md#next-change).
- Run `./check` from a fresh clone. After setup, `./check --offline` runs the same checks.
- Start at [the CLI](src/main.rs) for commands, [notes](src/notes.rs) for persistence
  and [the journeys](tests/cli.rs) for behavior across restarts.
- Reproduce a bug with a small failing example. Verify the outcome through the
  cheapest observable interface. For persistence, reopen and read the result.
  For CLI changes, run the real binary. Use synthetic data in temporary directories.
- Keep the owner's newer edits intact. Keep real notes, credentials and provider
  traces out of this public repo. Default tests need no accounts.
- Run the relevant example, then `./check`. Report what you observed and any
  untested boundary. When verification is awkward, improve the test or command
  in the same change.
