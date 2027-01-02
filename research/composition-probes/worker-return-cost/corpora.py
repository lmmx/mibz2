"""Materialize the same inputs as the completed streaming comparison. Verify every pin."""

import bz2
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

# Fixture assembly from #4219, ae624fb3.
ROOT = Path(__file__).resolve().parents[3]

BENCH = "21f17ee6f953542e4b5af5fb3642739f47c90245"
H06 = "0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"


def sha(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def prepare(target):
    target.mkdir(parents=True, exist_ok=True)
    files = json.loads((ROOT / "bench/cooperative/bench-streaming-8gbs-i9.json").read_text())[
        "measure"
    ]["files"]
    for rel, expected in files.items():
        name = Path(rel).stem
        dest = target / (name + ".bz2")
        if name == "wikidata-h06":
            # Same first and last bits and combined CRC as #4199's frozen window.
            data = subprocess.check_output(
                ["git", "show", BENCH + ":prefix/wikidata-20261214/c06.bin"], cwd=ROOT
            )
            n = 100_075_896
            start = 147_976
            part = int.from_bytes(data[:12_582_912], "big") >> (12_582_912 * 8 - start - n)
            block_bits = (part & ((1 << n) - 1)).to_bytes(n // 8, "big")
            dest.write_bytes(b"BZh9" + block_bits + bytes.fromhex("17724538509084310fa9"))
            expected = H06
        elif name == "wikidata-x4":
            dest.write_bytes((ROOT / "corpora/wikidata.bz2").read_bytes() * 4)
            expected = X4
        else:
            shutil.copyfile(ROOT / rel, dest)
        if sha(dest) != expected:
            raise ValueError(f"wrong input {name}")
        raw = target / name
        with bz2.open(dest, "rb") as f, raw.open("wb") as g:
            shutil.copyfileobj(f, g, 1 << 20)
        print(name, expected, raw.stat().st_size, sha(raw), sep="\t", flush=True)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
