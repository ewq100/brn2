"""Collect licenses from the versions Cargo actually resolved for the release."""
import json
from pathlib import Path
import subprocess
import sys

packages = {}
for target in sys.argv[1:]:
    result = subprocess.check_output(
        ["cargo", "metadata", "--frozen", "--format-version", "1", "--filter-platform", target]
    )
    for crate in json.loads(result)["packages"]:
        if crate["source"]:
            packages[(crate["name"], crate["version"])] = crate

for (name, version), crate in sorted(packages.items()):
    root = Path(crate["manifest_path"]).parent
    print(name, version, crate["license"] or "")
    files = []
    for entry in root.iterdir():
        if entry.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            files.extend(entry.rglob("*") if entry.is_dir() else [entry])
    if not files:
        raise SystemExit(f"No license file for {name} {version}")
    for path in sorted(files):
        if path.is_file():
            print(path.relative_to(root))
            print(path.read_text(encoding="utf-8"))
    print("=" * 72)
