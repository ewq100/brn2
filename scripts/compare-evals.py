"""Compare two completed BRN runs without starting BRN or a provider."""
import argparse
import json
from pathlib import Path


def load(path):
    run = json.loads(path.read_text(encoding="utf-8"))
    if run["schema"] != 1:
        raise ValueError(f"{path} has an unsupported report version")
    if not run["complete"] or len(run["cases"]) != run["scheduled"]:
        raise ValueError(f"{path} is incomplete")
    return run


def describe(run):
    return (f"{run['client']}  {run['model']}  {run['effort']}  "
            f"BRN {run['app_version']} {run['revision']}  {run['started_utc']}")


def counter(usage, key):
    count = usage[f"{key}_reported"]
    if not count:
        return "unknown"
    return f"{usage[key]:,} ({count}/{usage['attempts']})"


def passed(run):
    return {key for key, row in run["cases"].items() if row["status"] == "pass"}


def failed_checks(checks):
    for name, value in checks.items():
        if isinstance(value, dict):
            yield from failed_checks(value)
        elif value is False or (isinstance(value, list) and value):
            yield name.replace("_", " ")


def changes(ids, failed_run):
    for key in sorted(ids):
        case = failed_run["cases"][key]
        checks = case.get("checks") or {}
        reason = case["status"]
        if reason == "miss":
            reason = ", ".join(failed_checks(checks)) or reason
        elif "blocked_by" in checks:
            reason = f"blocked by {checks['blocked_by']}"
        yield f"{key} ({reason})"


def compare(a, b):
    if (a["suite"] != b["suite"] or a["fixture"] != b["fixture"]
            or a["cases"].keys() != b["cases"].keys()):
        raise ValueError("Choose runs with the same suite, source records and case IDs")
    old, new = passed(a), passed(b)
    if len(old) != a["passed"] or len(new) != b["passed"]:
        raise ValueError("Saved score differs from the case results")
    print(f"Baseline   {describe(a)}")
    print(f"Candidate  {describe(b)}\n")

    def row(label, values):
        left, right = values
        print(f"{label:<19}{left:>20}{right:>20}")

    row(a["suite"], ("Baseline", "Candidate"))
    row("Passed", (f"{r['passed']}/{r['scheduled']}" for r in (a, b)))
    for section in ("chat", "writing", "originals", "wiki", "both"):
        ids = {k for k, v in a["cases"].items() if v["section"] == section}
        if ids:
            row(f"  {section}", (f"{len(ids & wins)}/{len(ids)}" for wins in (old, new)))
    for status in ("blocked", "error"):
        row(status.title(), (sum(t["status"] == status for t in r["cases"].values()) for r in (a, b)))
    row("Turn time", (f"{r['usage']['elapsed_ms']/1000:.1f}s" for r in (a, b)))
    for key in ("calls", "tokens"):
        row(key.title(), (counter(r["usage"], key) for r in (a, b)))
    print("\nGained ", ", ".join(changes(new - old, a)) or "none")
    print("Lost   ", ", ".join(changes(old - new, b)) or "none")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(prog="./check-knowledge --compare", description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    try:
        compare(load(args.baseline), load(args.candidate))
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        parser.error(str(error))
