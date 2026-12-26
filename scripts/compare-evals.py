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


def article_skill(run):
    versions = {r["skill_version"][:10] for r in run["cases"].values() if r.get("skill_version")}
    return ", ".join(sorted(versions)) or "unknown"


def failed_checks(checks):
    for name, value in checks.items():
        if name == "value_diffs":
            for field, reason in value.items():
                yield f"{field} — {reason}"
        elif name == "unverified_guide":
            yield f"unverified guide {value}"
        elif name in ("facts", "wrong_fields") and checks.get("value_diffs"):
            continue
        elif name == "citations" and checks.get("wrong_citations"):
            continue
        elif isinstance(value, dict):
            yield from failed_checks(value)
        elif isinstance(value, list) and value:
            yield f"{name.replace('_', ' ')} ({', '.join(value)})"
        elif value is False:
            yield name.replace("_", " ")


def reason(case):
    checks = case.get("checks") or {}
    if "blocked_by" in checks:
        return f"blocked by {checks['blocked_by']}"
    if case["status"] == "miss":
        return ", ".join(failed_checks(checks)) or "miss"
    return case["status"]


def misses(label, ids, run, other=None):
    print(f"\n{label} ({len(ids)})")
    for key in sorted(ids):
        detail = reason(run["cases"][key])
        if other:
            after = reason(other["cases"][key])
            if detail != after:
                detail += f" → {after}"
        print(f"  {key}  {detail}")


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
    if any(r["section"] == "writing" for r in a["cases"].values()):
        row("Article skill", (article_skill(r) for r in (a, b)))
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
    misses("Gained", new - old, a)
    misses("Lost", old - new, b)
    misses("Missed in both", a["cases"].keys() - old - new, a, b)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(prog="./check-knowledge --compare", description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    try:
        compare(load(args.baseline), load(args.candidate))
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        parser.error(str(error))
