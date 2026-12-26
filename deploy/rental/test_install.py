"""Exercise both installers against fake, disposable cards. Uses no system or real handheld paths."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Install(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.card = Path(tmp.name)
        self.settings = self.card / "storage/.config/pocket-ui/settings.json"
        self.settings.parent.mkdir(parents=True)
        self.settings.write_bytes(b"keep")
        self.save = self.card / "storage/roms/gba/test.sav"
        self.save.parent.mkdir(parents=True)
        self.save.write_bytes(b"saved")

    def tearDown(self):
        self.assertEqual(self.settings.read_bytes(), b"keep")
        self.assertEqual(self.save.read_bytes(), b"saved")

    def test_rocknix(self):
        app = self.card / "storage/pocket-ui"
        rel = app / "releases/1.0.1"
        rel.mkdir(parents=True)
        (app / "current").symlink_to("releases/1.0.1")
        for name in ("pocket-ui", "pocket-core"):
            (app / name).symlink_to("current/" + name)
            (rel / name).write_text(f"#!/bin/sh\necho {name} 1.0.1\n")
            (rel / name).chmod(0o755)
        ui = app / "pocket-ui"
        original = ui.read_bytes()
        new = original + b"# rental\n"
        package = self.card / "ports/pocket-ui-rental"
        package.mkdir(parents=True)
        payload = package / "frontend"
        installer = (HERE / "rocknix.sh").read_text().replace("@DIGEST@", sha(new))

        def run(action, expected):
            script = package.parent / (action + " Pocket UI Rental.sh")
            script.write_text(installer)
            result = subprocess.run(["bash", script], env=dict(os.environ, POCKETUI_INSTALL_ROOT=str(self.card)), capture_output=True)
            self.assertEqual(result.returncode == 0, expected, result)

        payload.write_bytes(b"corrupt")
        run("Install", False)
        self.assertEqual(ui.read_bytes(), original)
        payload.write_bytes(new)
        (app / "update-pending").touch()
        run("Install", False)
        (app / "update-pending").unlink()
        (rel / "pocket-core").write_text("#!/bin/sh\necho pocket-core 0.9\n")
        run("Install", False)
        (rel / "pocket-core").write_text("#!/bin/sh\necho pocket-core 1.0.1\n")
        (rel / ".frontend-new").symlink_to(self.settings)
        run("Install", False)
        (rel / ".frontend-new").unlink()
        run("Install", True)
        self.assertEqual(ui.read_bytes(), new)
        self.assertEqual((app / "previous/pocket-ui").read_bytes(), original)
        run("Install", False)
        (app / "known-good").symlink_to(os.readlink(app / "current"))
        run("Restore", True)
        self.assertEqual((app / "known-good").resolve(), rel)
        self.assertEqual(ui.read_bytes(), original)
        self.assertEqual((app / "current").resolve(), rel)
        run("Restore", False)

    def test_pc_card(self):
        root = self.card / "pocket-ui/app"
        (root / "bin").mkdir(parents=True)
        for name in ("pocket-core", "pocket-fb"):
            (root / "bin" / name).touch()
        ui = root / "bin/pocket-ui"
        before = b"\x7fELF\x02\x01" + bytes(12) + b"\xb7\x00"
        new = before + b"new"
        ui.write_bytes(before)
        script = self.card / "card.py"
        script.write_text((HERE / "card.py").read_text().replace("@DIGEST@", sha(new)))
        (self.card / "frontend").write_bytes(new)
        cmd = [sys.executable, script, self.card]
        (root / "RELEASE").write_text("0.9")
        self.assertNotEqual(subprocess.run(cmd, capture_output=True).returncode, 0)
        self.assertEqual(ui.read_bytes(), before)
        (root / "RELEASE").write_text("1.0.1")
        subprocess.run(cmd, check=True)
        self.assertEqual(ui.read_bytes(), new)
        original = self.card / "pocket-ui/rental-backup-1.0.1/pocket-ui"
        self.assertEqual(original.read_bytes(), before)
        original.write_bytes(b"bad")
        self.assertNotEqual(subprocess.run(cmd + ["--restore"], capture_output=True).returncode, 0)
        self.assertEqual(ui.read_bytes(), new)
        original.write_bytes(before)
        subprocess.run(cmd + ["--restore"], check=True)
        self.assertEqual(ui.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
