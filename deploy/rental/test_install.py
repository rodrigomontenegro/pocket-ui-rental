"""Exercise both installers against fake, disposable cards. Uses no system or real handheld paths."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

HERE = Path(__file__).resolve().parent
VERSION = "1.0.2"
ELF = b"\x7fELF\x02\x01" + bytes(12) + b"\xb7\x00"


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
        self.ledger = self.settings.with_name("rentals-v1.json")
        self.ledger.write_bytes(b"ledger")
        self.private = self.card / "storage/.config/pocket-ui-rental/screenscraper-dev"
        self.private.parent.mkdir(mode=0o700)
        self.private.write_bytes(b"fixture")
        self.private.chmod(0o600)
        self.save = self.card / "storage/roms/gba/test.sav"
        self.save.parent.mkdir(parents=True)
        self.save.write_bytes(b"saved")

    def tearDown(self):
        self.assertEqual(self.settings.read_bytes(), b"keep")
        self.assertEqual(self.save.read_bytes(), b"saved")
        self.assertEqual(self.ledger.read_bytes(), b"ledger")
        self.assertEqual(self.private.read_bytes(), b"fixture")
        self.assertEqual(self.private.stat().st_mode & 0o777, 0o600)

    def test_packages_target_the_same_release(self):
        binary = self.card / "payload"
        binary.write_bytes(ELF)
        for name in ["LICENSE", "NOTICE.md", "THIRD-PARTY-CRATES.md", "THIRD-PARTY-LICENSES.txt", "FONTS-OFL.txt"]:
            (self.card / name).write_text("fixture")
        for edition, scripts in [("rocknix", ["Install Pocket UI Rental.sh", "Restore Pocket UI Rental.sh"]),
                                 ("card", ["pocket-ui-rental/card.py"])]:
            dest = self.card / (edition + ".zip")
            subprocess.run([sys.executable, "-I", HERE / "pack.py", edition, binary, self.card, dest],
                           check=True, capture_output=True)
            with zipfile.ZipFile(dest) as package:
                for name in scripts:
                    data = package.read(name).decode()
                    self.assertIn(VERSION, data)
                    self.assertIn(sha(ELF), data)
                    self.assertNotIn("@VERSION@", data)
                    self.assertNotIn("@DIGEST@", data)

    def test_rocknix(self):
        app = self.card / "storage/pocket-ui"
        rel = app / "releases" / VERSION
        rel.mkdir(parents=True)
        (app / "current").symlink_to(rel.relative_to(app))
        legacy = app / "releases/1.0.1-rental-previous"
        legacy.mkdir()
        (legacy / "pocket-ui").write_bytes(b"older")
        (app / "previous").symlink_to(legacy.relative_to(app))
        for name in ("pocket-ui", "pocket-core"):
            (app / name).symlink_to("current/" + name)
            (rel / name).write_text(f"#!/bin/sh\necho {name} {VERSION}\n")
            (rel / name).chmod(0o755)
        ui = app / "pocket-ui"
        original = ui.read_bytes()
        new = original + b"# rental\n"
        package = self.card / "ports/pocket-ui-rental"
        package.mkdir(parents=True)
        payload = package / "frontend"
        installer = (HERE / "rocknix.sh").read_text().replace("@VERSION@", VERSION).replace("@DIGEST@", sha(new))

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
        for name in ("pocket-core", "pocket-ui"):
            local = rel / name
            current = local.read_bytes()
            for other in ("1.0.1", "1.0.3"):
                local.write_text(f"#!/bin/sh\necho {name} {other}\n")
                run("Install", False)
                self.assertEqual((app / "previous").resolve(), legacy)
                self.assertEqual((app / "current").resolve(), rel)
            local.write_bytes(current)
        (rel / ".frontend-new").symlink_to(self.settings)
        run("Install", False)
        (rel / ".frontend-new").unlink()
        run("Install", True)
        self.assertEqual(ui.read_bytes(), new)
        self.assertTrue((app / "current").resolve().name.startswith(f"{VERSION}-rental-"))
        self.assertEqual((app / "previous/pocket-ui").read_bytes(), original)
        run("Install", False)
        (app / "known-good").symlink_to(os.readlink(app / "current"))
        run("Restore", True)
        self.assertEqual((app / "known-good").resolve(), rel)
        self.assertEqual(ui.read_bytes(), original)
        self.assertEqual((app / "current").resolve(), rel)
        self.assertEqual((legacy / "pocket-ui").read_bytes(), b"older")
        run("Restore", False)

    def test_pc_card(self):
        root = self.card / "pocket-ui/app"
        (root / "bin").mkdir(parents=True)
        for name in ("pocket-core", "pocket-fb"):
            (root / "bin" / name).touch()
        ui = root / "bin/pocket-ui"
        before = ELF
        new = before + b"new"
        ui.write_bytes(before)
        script = self.card / "card.py"
        script.write_text((HERE / "card.py").read_text().replace("@VERSION@", VERSION).replace("@DIGEST@", sha(new)))
        (self.card / "frontend").write_bytes(new)
        cmd = [sys.executable, script, self.card]
        legacy = root.parent / "rental-backup-1.0.1/pocket-ui"
        legacy.parent.mkdir()
        legacy.write_bytes(b"older")
        for other in ("1.0.1", "1.0.3"):
            (root / "RELEASE").write_text(other)
            self.assertNotEqual(subprocess.run(cmd, capture_output=True).returncode, 0)
            self.assertEqual(ui.read_bytes(), before)
        (root / "RELEASE").write_text(VERSION)
        subprocess.run(cmd, check=True)
        self.assertEqual(ui.read_bytes(), new)
        original = root.parent / f"rental-backup-{VERSION}/pocket-ui"
        self.assertEqual(original.read_bytes(), before)
        original.write_bytes(b"bad")
        self.assertNotEqual(subprocess.run(cmd + ["--restore"], capture_output=True).returncode, 0)
        self.assertEqual(ui.read_bytes(), new)
        original.write_bytes(before)
        subprocess.run(cmd + ["--restore"], check=True)
        self.assertEqual(ui.read_bytes(), before)
        self.assertEqual(legacy.read_bytes(), b"older")


if __name__ == "__main__":
    unittest.main()
