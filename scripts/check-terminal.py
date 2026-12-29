"""Exercise the installed terminal and its inbox without any provider account."""
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time


def exercise(binary, sample, root, package=None):
    tools = root / "test tools"
    tools.mkdir()
    env = dict(os.environ, HOME=str(root), TERM="xterm-256color")
    env["PATH"] = str(tools) + os.pathsep + env["PATH"]

    def brn(*args):
        return json.loads(subprocess.check_output([binary, *args], env=env, cwd=root, timeout=10))

    first = brn("doctor")
    assert not first["initialized"] and first["pdf"]["ready"], first
    inbox = Path(first["inbox"])
    assert root.resolve() in inbox.resolve().parents
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 28, 99, 0, 0))
    def launch(command=binary):
        # Use a separate process group for cleanup. A shell that leads a new
        # session can claim and detach this shared PTY on exit on macOS.
        return subprocess.Popen([command], stdin=slave, stdout=slave, stderr=slave,
                                env=env, cwd=root, preexec_fn=os.setpgrp)

    app = launch()
    screen = bytearray()

    def wait_for(reason, condition, timeout=10):
        end = time.monotonic() + timeout
        while True:
            exited = app.poll() is not None
            if condition():
                return
            if time.monotonic() >= end or exited:
                raise RuntimeError(f"{reason}: {screen[-500:]!r}")
            if select.select([master], [], [], 0.05)[0]:
                screen.extend(os.read(master, 16384))

    def show(keys, phrase):
        screen.clear()
        if keys:
            os.write(master, keys)
        wait_for(f"Expected {phrase!r}", lambda: phrase in screen)

    def quit_app():
        os.write(master, b"q")
        # A final redraw can fill the PTY buffer. Keep reading until exit.
        wait_for("Terminal did not quit", lambda: app.returncode is not None, timeout=3)
        assert app.returncode == 0
        assert termios.tcgetattr(slave) == before, "Terminal settings changed"

    try:
        show(b"", b"Welcome")
        # Click the first starter in this 99 x 28 terminal. A mouse action
        # previously collided with Ctrl+C and exited instead of capturing.
        show(b"\x1b[<0;6;12M\x1b[<0;6;12m", b"Title")
        show(b"\x1b", b"Welcome")
        show(b"\x1b[200~quit?\x1b[201~", b"quit?")
        show(b"\x03", b"Quit again")
        show(b"\x15\x1b", b"Capture your first note")
        shutil.copyfile(sample, inbox / "Order.eml")
        show(b"", b"email-Order-pdf-1")
        assert brn("read", "email-Order-pdf-1")["pdf"]["pages"] == 2
        assert brn("search", "22 November")["matches"][0]["key"] == "email-Order-pdf-1"
        # A sync or copy can replace a capture while preserving its size and timestamp.
        original = inbox / "Order.eml"
        staged = inbox / ".incoming"
        staged.write_bytes(original.read_bytes().replace(b"15 November", b"19 November"))
        shutil.copystat(original, staged)
        staged.replace(original)
        wait_for("Missed replacement PDF", lambda: brn("read", "email-Order-pdf-1")["revision"] == 2)
        assert "19 November" in brn("read", "email-Order")["text"]
        assert "15 November" in brn("read", "email-Order", "1")["text"]
        show(b"I", b"Watching this folder")
        note = root / "Plan one (1).txt"
        note.write_text("Emergency stock 41")
        show(b"i", b"Paste a path")
        escaped = str(note).replace("(", "\\(").replace(")", "\\)").replace(" ", "\\ ").encode()
        os.write(master, b"\x1b[200~" + escaped + b"\x1b[201~\r")
        # A terminal redraw can skip cells that already match. Verify the
        # saved note instead of looking for a contiguous name in the diff.
        wait_for("Pasted path was not imported", lambda: brn("search", "Emergency stock 41")["matches"])
        assert brn("read", "Plan one (1)")["text"] == "Emergency stock 41"
        show(b"\x1b", b"History")
        print("Watched email, searchable attachment and pasted path passed.")

        # Keep a question in the composer while editing the imported text.
        # Waiting for the review screen before applying also catches input
        # routed to the wrong field by the installed terminal.
        show(b"Q", b"All notes")
        show(b"\x1b[200~Next?\x1b[201~", b"Next?")
        # Tab twice reaches the agent picker. Cancelling and visiting My
        # work with the mouse must leave the unsent question in place.
        show(b"\t\t\r", b"Choose agent")
        show(b"\x1b[200~no-such-client\x1b[201~", b"No matches")
        show(b"\x1b", b"All notes")
        show(b"\x1b[<0;32;1M\x1b[<0;32;1m", b"Resume chat")
        show(b"\x1b[<0;6;28M\x1b[<0;6;28m", b"Next?")
        assert brn("chats")["conversations"] == []
        show(b"\x05", b"document")
        show(b"Plan one\r", b"passage")
        show(b"\r", b"Replacement")
        show(b"\x15Emergency stock 42\r", b"Apply")
        assert brn("read", "Plan one (1)")["revision"] == 1
        show(b"a", b"Next?")
        assert brn("read", "Plan one (1)")["text"] == "Emergency stock 42"
        show(b"\x1a", b"Original")
        show(b"a", b"Next?")
        restored = brn("read", "Plan one (1)")
        assert restored["revision"] == 3 and restored["text"] == "Emergency stock 41"
        assert note.read_text() == "Emergency stock 41"
        # F2 opens My work over the still unsent question.
        show(b"\x1bOQ", b"outstanding")
        show(b"n", b"Waiting")
        show(b"\x1b[200~Trackproof\x1b[201~", b"Trackproof")
        show(b"\x13", b"Added")
        listing = brn("work")
        assert listing["outstanding"] == 1
        job = listing["items"][0]
        assert job["step"] == "Trackproof" and job["status"] == "mine"
        show(b"d", b"Evidence")
        show(b"\x1b[200~Handed over in person\x1b[201~", b"Handed")
        show(b"\x13", b"Recorded")
        assert brn("work")["outstanding"] == 0
        # My work also shows Next? in the draft preview. Wait for a
        # chat-only status before sending the next escape sequence.
        show(b"\x1b", b"Restored Plan one (1) v3")
        # Inspect a separate, verified copy without abandoning the question.
        show(b"\x1bOP", b"Reset")
        show(b"\x1b[17~", b"Suggested folder")
        show(b"\r", b"Verified")
        [snapshot] = (root / "BRN Backups").iterdir()
        show(b"\r", b"Recover")
        show(b"\x1b[18~", b"brn2.sqlite3")
        show(b"\x1b[200~" + os.fsencode(snapshot) + b"\x1b[201~\r", b"BRN Recovered")
        show(b"\r", b"Verified")
        [copy] = (root / "BRN Recovered").iterdir()
        assert brn("--data-dir", copy, "read", "email-Order-pdf-1")["revision"] == 2
        assert brn("--data-dir", copy, "work", "show", job["key"])["status"] == "done"
        show(b"\r", b"Copy")
        show(b"\x03", b"original")
        show(b"\x1b", b"Reset")
        show(b"\x1b", b"Next?")
        print("Recovered the email, PDF and task and returned to the unsent draft.")
        # A save in a second process must remain new after marking a frozen
        # list. The still-unsent question must survive the round trip.
        show(b"\x1bOR", b"Mark reviewed")  # F3
        assert brn("changes")["last_check"] is None
        subprocess.run([binary, "save", "Bulletin", "0"], env=env, cwd=root,
                       input=b"Later edition", check=True, stdout=subprocess.PIPE, timeout=10)
        show(b"\x1b[23~", b"Bulletin")  # F11
        assert [r["key"] for r in brn("changes")["items"]] == ["Bulletin"]
        show(b"\x1b[23~", b"caught up")
        checkpoint = brn("changes")["last_check"]
        show(b"\x1b[17~", b"Bulletin")  # F6
        # Enter must inspect the selected change despite the unsent draft.
        show(b"\r", b"Open v1")
        show(b"\x1b", b"Mark reviewed")
        assert brn("chats")["conversations"] == []
        assert brn("changes")["last_check"]["id"] != checkpoint["id"]
        # Library stays in the heading, so it needn't be redrawn here.
        show(b"\x1b", b"Restored Plan one (1) v3")
        show(b"\x03", b"Quit again")
        print("Review, a concurrent save, undo and the question draft passed.")
        show(b"\x15\x1b", b"History")
        print("Edited and undid a passage from chat. Draft and original file survived.")

        # A stuck processor must not hold the terminal open or lose the message.
        tool = tools / "pdftotext"
        tool.write_text('#!/bin/sh\necho $$ > "$HOME/started"\nexec /bin/sleep 45\n')
        tool.chmod(0o700)
        stalled = inbox / "Stall.eml"
        shutil.copyfile(sample, stalled)
        started = root / "started"
        wait_for("Processor did not start", lambda: started.exists() and started.stat().st_size)
        pid = int(started.read_text())
        quit_app()
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            pass
        else:
            raise RuntimeError("Extractor is still running after quit")
        tool.unlink()
        stalled.unlink()
        app = launch(package / "Open BRN 2.command" if package else binary)
        show(b"", b"Ask")
        saved = brn("work", "show", job["key"])
        assert "Bulletin" in [r["key"] for r in brn("changes")["items"]]
        assert saved["status"] == "done" and saved["completion"]["note"] == "Handed over in person"
        print("Tracked and closed a task from chat. Draft and completion survived.")
        show(b"\x1b", b"Library")
        wait_for("Unfinished PDF was not processed", lambda: brn("search", "email-Stall-pdf-1")["matches"])
        restored = brn("read", "email-Stall-pdf-1")
        assert restored["pdf"]["pages"] == 2 and restored["revision"] == 1
        quit_app()
        assert brn("process") == {}
        print("Quit cancelled extraction and restored the terminal. Relaunch completed the PDF offline.")
        if package:
            env["TMPDIR"] = str(root)
            [demo] = package.glob("Try BRN 2 *.command")
            app = launch(demo)
            show(b"", b"Lina")
            show(b"\x1bOQ", b"Waiting")
            [example] = root.glob("brn2.*/North Pier")
            assert brn("--data-dir", example, "work")["outstanding"] == 3
            sample_changes = brn("--data-dir", example, "changes")
            items = {r["key"]: r for r in sample_changes["items"]}
            assert items.keys() == {"Credits", "Supplier", "Port notice"}
            port = items["Port notice"]
            assert (port["previous"], port["revision"]) == (1, 2)
            # The ferry correction belongs ahead of the new supplier note.
            assert list(items).index("Port notice") < list(items).index("Supplier")
            assert brn("work")["outstanding"] == 0
            show(b"\x1b", b"Ask")
            show(b"\x1b", b"History")
            quit_app()
            print("Both Finder launchers opened the expected libraries.")

        # No client on PATH. The owner's first preference is saved locally,
        # survives a restart and comes back as a removable quotation.
        env.update(HOME=str(root / "Empty home"), PATH=str(tools))
        app = launch()
        show(b"", b"First note")
        show(b"\x1b[200~Take the Riga train.\x1b[201~", b"train.")
        show(b"\r", b"pin")
        os.write(master, b"\x1b[200~Travel\x1b[201~\x1b[15~")  # F5
        wait_for("Preference was not pinned", lambda: brn("pin")["pins"] == ["Travel"])
        show(b"\x1b", b"Sidebar")
        quit_app()
        app = launch()
        show(b"", b"Travel")
        show(b"\x1b[200~How do I get there?\x1b[201~", b"there?")
        show(b"\x1bOS", b"Exact")  # F4
        show(b"Riga\r", b"Matching")
        show(b"\r", b"Quote")
        show(b"J", b"Travel@1")
        show(b"\x12", b"there?")  # Ctrl+R removes the attached passage.
        assert brn("read", "Travel")["text"] == "Take the Riga train."
        assert brn("chats")["conversations"] == []
        show(b"\x15\x1b", b"Sidebar")
        show(b"a", b"Evidence")
        show(b"\x1b[200~Which train?\x1b[201~", b"train?")
        show(b"\x1b", b"Paused for this selection")
        show(b"q", b"Quit again")
        # A terminal diff can skip the unchanged blank between the words.
        show(b"a", b"train?")
        assert b"Which" in screen
        show(b"\x1b", b"Paused for this selection")
        show(b"q", b"Quit again")
        quit_app()
        print("Saved and pinned the first note, found it after restart and quoted it offline.")

        # Only the local stub is on PATH. Hold each phase open until the
        # terminal has rendered it, then check what survived a fresh read.
        if sys.platform == "darwin":
            home = Path(env["HOME"])
            stub = tools / "codex"
            fixture = Path(__file__).resolve().parents[1] / "tests/common/codex.sh"
            stub.write_text(fixture.read_text().replace(
                '/bin/cat "$HOME/answer"',
                '/bin/cat "$HOME/deltas"\n'
                'while [ -f "$HOME/writing" ]; do /bin/sleep 0.01; done\n'
                '/bin/cat "$HOME/answer"'))
            stub.chmod(0o700)

            def event(method, **params):
                return json.dumps(dict(method=method, params=params)) + "\n"

            (home / "read").write_text(
                event("item/started", item=dict(type="reasoning", id="r"))
                + event("item/reasoning/textDelta", delta="never-display")
                + event("item/reasoning/summaryTextDelta", delta="Checking routes")
                + json.dumps(dict(id=10, method="item/tool/call",
                                  params=dict(tool="read", arguments=dict(keys=["Travel"])))) + "\n")
            item = dict(type="agentMessage", phase="final_answer", id="a")
            (home / "deltas").write_text(
                event("item/started", item=item)
                + event("item/agentMessage/delta", itemId="a", delta="Preview only"))
            answer = "Take the train [[Travel@1]]."
            (home / "answer").write_text(event("item/completed", item=dict(item, text=answer)))
            (home / "pause").touch()
            (home / "writing").touch()
            app = launch()
            show(b"", b"All notes")
            show(b"Which route?\r", b"routes")
            # The summary can render before the read completes.
            wait_for("Missing read activity", lambda: b"Opened Travel" in screen)
            assert b"never-display" not in screen
            (home / "pause").unlink()
            show(b"", b"Preview")
            assert not brn("chats")["conversations"]
            (home / "writing").unlink()
            show(b"", b"Keep")
            history = brn("chats", "1")
            assert history["turns"][0]["answer"] == answer
            assert "Checking routes" not in str(history) and "Preview only" not in str(history)
            show(b"\x1b", b"History")
            quit_app()
            print("Streamed activity, public summary and preview. Only the final answer persisted.")
    finally:
        if app.poll() is None:
            os.killpg(app.pid, signal.SIGKILL)
            app.wait()
        os.close(slave)
        os.close(master)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="BRN home ") as home:
        package = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else None
        exercise(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(home), package)
