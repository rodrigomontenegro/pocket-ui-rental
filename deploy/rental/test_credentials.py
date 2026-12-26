"""Smoke-test the terminal prompts without writing credentials or contacting ScreenScraper."""
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import termios
import time

program = sys.argv[1:] or [Path(__file__).resolve().parents[2] / "target/debug/pocket-ui"]
cli = [*program, "--screenscraper-dev"]
env = dict(os.environ, POCKETUI_MOCK="1")

# A pipe must never be mistaken for a terminal, and extra arguments cannot become secrets.
for args, code in [(["set"], 1), (["status"], 1), (["check"], 1), (["set", "example-marker"], 2)]:
    out = subprocess.run([*cli, *args], env=env, input=b"", capture_output=True, timeout=20)
    assert out.returncode == code and b"example-marker" not in out.stderr + out.stdout

master, slave = pty.openpty()
try:
    with subprocess.Popen([*cli, "set"], env=env, stdin=slave, stdout=slave, stderr=slave) as proc:
        transcript = bytearray()
        try:
            # The empty final field forces rejection before any filesystem access.
            for field, answer in [(b"DEVID", b"example-marker-id"), (b"DEVPASSWORD", b"example-marker-password"),
                                  (b"SOFTNAME", b"")]:
                deadline = time.monotonic() + 20
                while field not in transcript or termios.tcgetattr(slave)[3] & termios.ECHO:
                    assert time.monotonic() < deadline and proc.poll() is None, "missing hidden prompt"
                    if select.select([master], [], [], 0.02)[0]:
                        transcript.extend(os.read(master, 4096))
                os.write(master, answer + b"\n")
            assert proc.wait(timeout=15) == 1
            while select.select([master], [], [], 0.05)[0]:
                transcript.extend(os.read(master, 4096))
            assert b"example-marker" not in transcript
            assert b"Not saved" in transcript
            assert termios.tcgetattr(slave)[3] & termios.ECHO
        finally:
            if proc.poll() is None:
                proc.terminate()
finally:
    os.close(master)
    os.close(slave)
print("OK: no command-line credentials, hidden prompts, echo restored, incomplete input rejected")
