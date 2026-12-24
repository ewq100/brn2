# BRN 2

BRN 2 is an experiment for one owner on one Mac. Skip team roles and
approval workflows.

## Working principles

### Autonomy

- Start when the goal is clear. Make reasonable assumptions and handle
  reversible decisions independently.
- Ask only when a choice has significant consequences or materially changes
  the intended outcome.
- If an approach fails, investigate and try another. Follow through until
  the result is verified or a concrete blocker remains.

### Simplicity

- Build the simplest solution that fully solves today's problem.
- Prefer removing complexity. Delete experiments that lose the comparison.
- Add abstractions, dependencies, frameworks, compatibility layers or
  fallbacks only when they solve a concrete problem.

### Engineering

- Challenge assumptions, including the owner's and your own. Revisit
  earlier design decisions when the evidence changes.
- When uncertain, run a small experiment. Use the result to decide.
- Fix root causes and test in proportion to the actual risk. Keep moving
  when a concern is purely hypothetical.

### Communication

- Use concise, plain technical English. Give a clear recommendation and
  explain disagreements directly.
- Report meaningful findings, decisions and blockers.

## Working in this repo

- For product direction, storage or agent experiments, see [the plan](PLAN.md)
  and its [next change](PLAN.md#next-change).
- Run `./check` from a fresh clone. After setup, `./check --offline` runs the same checks.
- Start at [the CLI](src/main.rs) for commands, [notes](src/notes.rs) for reads,
  [revisions](src/notes/revisions.rs) for saves and [the journeys](tests/cli.rs)
  for behavior across restarts.
- Reproduce a bug with a small failing example. Verify the outcome through the
  cheapest observable interface. For persistence, reopen and read the result.
  For CLI changes, run the real binary. Use synthetic data in temporary directories.
- Keep the owner's newer edits intact. Keep real notes, credentials and provider
  traces out of this public repo. Default tests need no accounts.
- Run the relevant example, then `./check`. Report what you observed and any
  untested boundary. When verification is awkward, improve the test or command
  in the same change.
