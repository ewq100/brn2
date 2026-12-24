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


def exercise(binary, sample, root):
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
    def launch():
        return subprocess.Popen([binary], stdin=slave, stdout=slave, stderr=slave,
                                env=env, cwd=root, start_new_session=True)

    app = launch()
    screen = bytearray()

    def wait_for(reason, condition):
        end = time.monotonic() + 10
        while not condition():
            if time.monotonic() >= end or app.poll() is not None:
                raise RuntimeError(f"{reason}: {screen[-500:]!r}")
            if select.select([master], [], [], 0.05)[0]:
                screen.extend(os.read(master, 16384))

    def show(keys, phrase):
        screen.clear()
        if keys:
            os.write(master, keys)
        wait_for(f"Expected {phrase!r}", lambda: phrase in screen)

    try:
        show(b"", b"Welcome")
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
        show(b"I", b"Order")
        show(b"\x1b", b"email-Order")
        note = root / "Plan one (1).txt"
        note.write_text("Emergency stock 41")
        show(b"i", b"Paste a path")
        escaped = str(note).replace("(", "\\(").replace(")", "\\)").replace(" ", "\\ ").encode()
        show(b"\x1b[200~" + escaped + b"\x1b[201~\r", b"Plan one")
        assert brn("search", "Emergency stock 41")["matches"]
        print("Watched email, searchable attachment and pasted path passed.")

        # A stuck processor must not hold the terminal open or lose the message.
        tool = tools / "pdftotext"
        tool.write_text('#!/bin/sh\necho $$ > "$HOME/started"\nexec /bin/sleep 45\n')
        tool.chmod(0o700)
        stalled = inbox / "Stall.eml"
        shutil.copyfile(sample, stalled)
        started = root / "started"
        wait_for("Processor did not start", lambda: started.exists() and started.stat().st_size)
        pid = int(started.read_text())
        os.write(master, b"q")
        assert app.wait(timeout=3) == 0
        assert termios.tcgetattr(slave) == before, "Terminal settings changed"
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            pass
        else:
            raise RuntimeError("Extractor is still running after quit")
        tool.unlink()
        stalled.unlink()
        app = launch()
        show(b"", b"email-Stall-pdf-1")
        restored = brn("read", "email-Stall-pdf-1")
        assert restored["pdf"]["pages"] == 2 and restored["revision"] == 1
        os.write(master, b"q")
        assert app.wait(timeout=3) == 0 and termios.tcgetattr(slave) == before
        assert brn("process") == {}
        print("Quit cancelled extraction and restored the terminal. Relaunch completed the PDF offline.")
    finally:
        if app.poll() is None:
            os.killpg(app.pid, signal.SIGKILL)
            app.wait()
        os.close(slave)
        os.close(master)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="BRN home ") as home:
        exercise(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(home))
