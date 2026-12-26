"""Drive the rental screen in separate processes with a disposable mock RG34XXSP library."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]


def run(folder, program):
    data = folder / "data"
    socket = folder / "wayland"
    env = dict(os.environ, POCKETUI_DEVICE="rg34xx-sp", POCKETUI_MOCK="1",
               POCKETUI_LANG="es", POCKETUI_DATA=str(data), WAYLAND_DISPLAY=str(socket),
               POCKETUI_ES_SYSTEMS=str(folder / "es_systems.cfg"), POCKETUI_MOCK_NOW="1782216000")
    subprocess.run([sys.executable, "-I", ROOT / "scripts/curator-fake-library.py", folder, "dark"],
                   env=env, check=True)
    ledger = data / "rentals-v1.json"

    visible = folder / "visible.tsv"
    env["POCKETUI_VISIBLE_TEXT"] = str(visible)

    # Keep any emulator and its flags while switching binaries on the same simulated card.
    previous = os.environ.get("POCKETUI_RENTAL_PREVIOUS")
    active = [*program[:-1], previous] if previous else program

    def snapshot(page):
        frame = folder / "screen.png"
        subprocess.run([*active, "--snapshot", page, frame],
                       env=env, check=True, timeout=90)
        assert struct.unpack(">II", frame.read_bytes()[16:24]) == (720, 480)

    def press(keys):
        snapshot("curator:rentals:" + keys)
        return json.loads(ledger.read_text())

    server = subprocess.Popen([sys.executable, "-I", ROOT / "scripts/wayland-stub.py", socket])
    try:
        for _ in range(200):
            if socket.exists():
                break
            time.sleep(0.02)
        snapshot("curator:hub:shelf:99")
        assert "Videoclub" in visible.read_text() and not ledger.exists()
        stock = press("daa")["stock"]
        assert "Alquilar" in visible.read_text()
        rented = press("daaa")
        assert len(rented["stock"]) == len(stock) - 1
        assert len(rented["loans"]) == 1
        game = rented["loans"][0]["game"]
        assert game in stock and game not in rented["stock"]
        active = program
        assert press("a") == rented
        if previous:
            print("OK: the previous build's active loan and shelf survived the upgrade")
        assert press("axb") == rented
        returned = press("axda")
        assert not returned["loans"]
        assert returned["history"][0]["outcome"] == "Completed"
        replay = press("ddaa")
        assert replay["progress"][game["id"]]["replay"]
        assert press("uarb") == replay
        assert press("uara")["rules"]["offers"] == 6
        env["POCKETUI_TEXT_SIZE"] = "large"
        assert press("ua" + "d" * 7 + "ra")["rules"]["per_system"]
        print("OK: rental, restart, cancel, return, replay and rules at 720x480")
    finally:
        server.terminate()
        server.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(tmp), sys.argv[1:] or [ROOT / "target/debug/pocket-ui"])
