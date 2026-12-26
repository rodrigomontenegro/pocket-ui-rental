"""Install or restore the Rental frontend on a mounted handheld card, from a PC."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import tempfile

VERSION = "@VERSION@"
DIGEST = "@DIGEST@"


def check(ok, message):
    if not ok:
        raise SystemExit(message)


def digest(path):
    with path.open("rb") as stream:
        h = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
        return h.hexdigest()


def replace(source, target, expected):
    with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as out:
        tmp = Path(out.name)
        with source.open("rb") as stream:
            shutil.copyfileobj(stream, out)
        out.flush()
        os.fsync(out.fileno())
    try:
        tmp.chmod(0o755)
    except PermissionError:
        # FAT may use one mount-wide mode for every file.
        if tmp.stat().st_mode & 0o111 != target.parent.stat().st_mode & 0o111:
            raise
    check(digest(tmp) == expected, "Copy failed. Check available space.")
    tmp.replace(target)
    if hasattr(os, "sync"):
        os.sync()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("card", type=Path, help="Mounted first card, not the games-only card")
    parser.add_argument("--restore", action="store_true")
    args = parser.parse_args()
    roots = [args.card / "pocket-ui", args.card / "ports/pocket-ui"]
    matches = [p for p in roots if (p / "app/bin/pocket-ui").is_file()]
    check(len(matches) == 1, "Expected a single BaseOS, TrimUI or dArkOS Pocket UI install.")
    root = matches[0]
    app = root / "app"
    ui = app / "bin/pocket-ui"
    check(not ui.is_symlink() and ui.resolve().is_relative_to(args.card.resolve()), "Unexpected link.")
    check((app / "RELEASE").is_file() and (app / "RELEASE").read_text().strip() == VERSION, f"Requires Pocket UI {VERSION}.")
    check((app / "bin/pocket-core").is_file() and (app / "bin/pocket-fb").is_file(), "Incomplete installation.")
    check(not (root / "storage/pocket-ui/update-pending").exists(), "Finish the pending update first.")
    with ui.open("rb") as stream:
        header = stream.read(20)
    check(header[:6] == b"\x7fELF\x02\x01" and header[18:] == b"\xb7\x00", "Expected AArch64.")
    backup = root / f"rental-backup-{VERSION}"
    original = backup / "pocket-ui"
    checksum = backup / "original.sha256"
    check(not any(p.is_symlink() for p in (backup, original, checksum)), "Unexpected backup link.")
    old = digest(ui)
    if args.restore:
        check(old == DIGEST, "Another version is active. No changes.")
        check(original.is_file() and checksum.is_file() and digest(original) == checksum.read_text(), "Backup unavailable.")
        replace(original, ui, checksum.read_text())
        print("Restored. Eject the card safely.")
    else:
        payload = Path(__file__).with_name("frontend")
        check(digest(payload) == DIGEST, "Package checksum mismatch.")
        check(old != DIGEST, "Already installed.")
        if not backup.exists():
            backup.mkdir()
            replace(ui, original, old)
            with checksum.open("x") as stream:
                stream.write(old)
                stream.flush()
                os.fsync(stream.fileno())
        check(original.is_file() and checksum.is_file() and old == checksum.read_text() == digest(original), "Preserving an earlier backup. No changes.")
        replace(payload, ui, DIGEST)
        print("Installed. Eject the card safely.")


if __name__ == "__main__":
    main()
