"""Rehearse the same release in independent Mac homes with synthetic files."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def exercise(index):
    with tempfile.TemporaryDirectory(prefix=f"BRN {index} Õnne's ") as home:
        root = Path(home)
        env = {"HOME": home, "PATH": os.environ["PATH"]}
        binary = root / ".local/bin/brn2"

        def run(*args, text="", status=0):
            p = subprocess.run(args, cwd=root, env=env, input=text, capture_output=True,
                               text=True, timeout=40)
            if p.returncode != status:
                raise RuntimeError(f"home {index} {args} exit {p.returncode}: {p.stderr[:500]}")
            return p.stdout if status == 0 else p.stderr

        def brn(*args, **kwargs):
            return json.loads(run(binary, *args, **kwargs))

        run(package / "install")
        assert brn("doctor")["initialized"] is False
        inbox = Path(brn("init")["inbox"])
        assert root.resolve() in inbox.resolve().parents
        assert inbox.stat().st_mode & 0o077 == 0
        message = inbox / "Order.eml"
        subject = f"Customer {index:03}".encode()
        raw = sample.replace(b"Order AX-729", subject)
        message.write_bytes(raw)
        first = brn("inbox")
        key = "email-Order-pdf-1"
        assert first["documents"][0]["key"] == key and first["documents"][0]["pages"] == 2
        assert brn("links", "email-Order")["backlinks"] == [{"key": key, "revision": 1}]
        assert brn("inbox")["unchanged"] == 1
        assert brn("search", "22 November")["matches"] == [{"key": key, "revision": 1}]
        assert brn("search", f"Customer {(index + 1):03}")["matches"] == []
        brn("save", "Brief", "0", "--if-current", key, "1", text="Check the date.")
        brn("save", "Reply", "0", "--if-current", "Brief", "1", text="Waiting.")
        brn("work", "add", "Order check", "Review the order", "--document", key)
        done = brn("work", "done", "Order check", "1", "--version", "1",
                   "--note", f"Checked customer {index:03} against the scanned form.")
        assert done["status"] == "done"
        baseline = brn("changes")
        review = brn("changes", "mark", baseline["mark"])
        assert not brn("changes")["items"]
        message.write_bytes(raw.replace(b"15 November", b"19 November"))
        assert brn("inbox")["documents"][0]["revision"] == 2
        assert brn("work", "show", "Order check")["changed_sources"] == [key]
        assert brn("read", "Reply")["stale_inputs"][0]["stale_source"] is True
        updates = brn("changes")
        assert updates["last_check"]["id"] == review["id"]
        rows = {r["key"]: r for r in updates["items"]}
        assert rows[key]["previous"] == 1 and rows[key]["revision"] == 2
        for item in ("Order check", "Brief", "Reply"):
            assert key in rows[item]["attention"]["changed_sources"]
            assert rows[item]["recorded_at"] is None
        assert brn("save", "Brief", "0", text="Late edit", status=3)["error"] == "stale"
        message.unlink()
        run(package / "install")
        assert brn("read", "Brief")["text"] == "Check the date."
        brn("backup", "Backup")
        restored = ["--data-dir", "Recovered"]
        brn(*restored, "recover", "Backup")
        recovered = brn(*restored, "changes")
        assert recovered["items"] == updates["items"]
        assert recovered["last_check"] == updates["last_check"]
        brn(*restored, "changes", "mark", recovered["mark"])
        assert not brn(*restored, "changes")["items"]
        assert brn("changes")["items"] == updates["items"]
        pending = brn(*restored, "work")
        assert pending["outstanding"] == 1
        task = pending["items"][0]
        assert task["status"] == "review" and task["document_revision"] == 2
        assert task["completion"] == done["completion"]
        brn(*restored, "work", "reopen", "Order check", "2", "Replacement order")
        assert brn(*restored, "work", "show", "Order check")["status"] == "mine"
        assert brn("work", "show", "Order check")["status"] == "review"
        for directory in ("Backup", "Recovered", "Recovered/Inbox"):
            assert (root / directory).stat().st_mode & 0o077 == 0
        assert brn(*restored, "inbox")["imported"] == []
        brn(*restored, "original", "email-Order", "Message.eml", "1")
        assert (root / "Message.eml").read_bytes() == raw
        brn(*restored, "original", "email-Order", "Recovered/Inbox/Order.eml")
        assert brn(*restored, "inbox")["unchanged"] == 1
        assert "19 November" in brn(*restored, "read", "email-Order")["text"]
        assert brn(*restored, "links", key, "1")["links"] == [
            {"key": "email-Order", "revision": 1, "current": 2}
        ]
        assert brn(*restored, "links", "email-Order")["backlinks"] == [
            {"key": key, "revision": 2}
        ]
        brn(*restored, "render", key, "2", "Scan.png", "1")
        assert (root / "Scan.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")


if __name__ == "__main__":
    package = Path(sys.argv[1]).resolve()
    sample = (package / "examples/order.eml").read_bytes()
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    with ThreadPoolExecutor(max_workers=4) as pool:
        for i, _ in enumerate(pool.map(exercise, range(count)), 1):
            if i % 10 == 0 or i == count:
                print(f"{i}/{count} independent homes passed", flush=True)
