"""Build local, reversible overlays. Never publish to the upstream signed update channel."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tomllib
import zipfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("edition", choices=["rocknix", "card"])
parser.add_argument("binary", type=Path)
parser.add_argument("licences", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
here = Path(__file__).resolve().parent
version = tomllib.loads((here.parents[1] / "Cargo.toml").read_text())["package"]["version"]
if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
    raise SystemExit("Expected an X.Y.Z release version")
data = args.binary.read_bytes()
if data[:6] != b"\x7fELF\x02\x01" or data[18:20] != b"\xb7\x00":
    raise SystemExit("Expected a little-endian AArch64 ELF")
sha = hashlib.sha256(data).hexdigest()
commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=here, text=True).strip()
source = f"https://github.com/rodrigomontenegro/pocket-ui-rental/archive/{commit}.tar.gz"
rock = args.edition == "rocknix"
prefix = "pocket-ui-rental/"
script = (here / ("rocknix.sh" if rock else "card.py")).read_text()
script = script.replace("@VERSION@", version).replace("@DIGEST@", sha)
with zipfile.ZipFile(args.output, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as package:
    def add(path, content, executable=False):
        info = zipfile.ZipInfo(path)
        info.external_attr = (0o100755 if executable else 0o100644) << 16
        package.writestr(info, content, compress_type=zipfile.ZIP_DEFLATED)

    add(prefix + "frontend", data, True)
    add(prefix + "SOURCE.txt", f"Pocket UI Rental fork {version} / GPL-2.0-or-later\n{source}\nSHA256 frontend: {sha}\n")
    for name in ["LICENSE", "NOTICE.md", "THIRD-PARTY-CRATES.md", "THIRD-PARTY-LICENSES.txt", "FONTS-OFL.txt"]:
        add(prefix + "licences/" + name, (args.licences / name).read_bytes())
    add(prefix + "README.md", (here / "README.md").read_bytes())
    if rock:
        for name in ["Install", "Restore"]:
            add(name + " Pocket UI Rental.sh", script, True)
    else:
        add(prefix + "card.py", script)
print(args.output, sha)
