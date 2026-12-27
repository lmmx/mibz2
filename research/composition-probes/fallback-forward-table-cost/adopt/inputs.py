"""The inputs bench-forward-fallback-adopt-i9 adds to the shared ones.

`inputs.py mixed OUT.bz2`, and `inputs.py enwiki DIR WINDOWS_EXE OUT.bz2`, which fetches the pinned ranges of the public dump
into DIR.
"""

import bz2
import csv
import hashlib
import random
import subprocess
import sys
from pathlib import Path

DUMP = "https://dumps.wikimedia.org/enwiki/20261201/enwiki-20261201-pages-articles.xml.bz2"
ENWIKI = "bcdff0eb50da0b998fa1abdab7e421163d818b96dd2902edce6a14ba3bb65bed"
# eight streams of eight blocks: ten workers each meet both sorts many times
REPEATS = 8


def sha(data: bytes) -> str:
    """Its SHA-256, in hex."""
    return hashlib.sha256(data).hexdigest()


def mixed(out: Path) -> None:
    """Whole blocks the forward table takes (a), refuses by shape (b) and by size (c), in turn."""
    rng = random.Random(42)
    a = rng.randbytes(179_990) * 5
    b = rng.randbytes(128_564) * 7
    c = b"ab" * 49_996
    blocks = [bz2.compress(x) for x in (a, b, a, c, b, a, b, a)]
    out.write_bytes(b"".join(blocks) * REPEATS)


def enwiki(work: Path, windows: str, out: Path) -> None:
    """The registered article blocks, from pinned ranges of the dump."""
    work.mkdir(parents=True, exist_ok=True)
    index = Path(__file__).with_name("enwiki-windows.tsv")
    raws = []
    for row in csv.DictReader(index.open(), delimiter="\t"):
        raw = work / row["window"]
        if not raw.exists() or sha(raw.read_bytes()) != row["raw_sha256"]:
            span = f"{row['first_byte']}-{row['last_byte']}"
            data = subprocess.check_output(
                ["curl", "-fsSL", "--retry", "3", "--max-time", "120"]
                + ["--max-filesize", "2000000", "-r", span, DUMP]
            )
            if sha(data) != row["raw_sha256"]:
                raise SystemExit(f"{row['window']}: not the pinned bytes")
            raw.write_bytes(data)
        raws.append(raw)
    subprocess.run([windows, work, *raws], check=True, stdout=subprocess.DEVNULL)
    data = b"".join((work / f"{r.name}.blocks.bz2").read_bytes() for r in raws)
    if sha(data) != ENWIKI:
        raise SystemExit("enwiki: the joined windows are not the registered input")
    out.write_bytes(data)


if __name__ == "__main__":
    if sys.argv[1] == "mixed":
        mixed(Path(sys.argv[2]))
    else:
        enwiki(Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]))
