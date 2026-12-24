"""From the repo root, python3 .../inputs.py OUT train|held. Build examples/windows first."""

import bz2
import csv
import hashlib
import random
import subprocess as sp
import sys
from pathlib import Path

out = Path(sys.argv[1])
out.mkdir(exist_ok=True, parents=True)
base = Path(__file__).resolve().parent.parent
host = "https://dumps.wikimedia.org/enwiki/20261201/enwiki-20261201-pages-articles.xml.bz2"


def checked(data, digest):
    """Check the pinned raw window or compressed corpus, when a digest is supplied."""
    h = hashlib.sha256(data).hexdigest()
    if digest and digest != h:
        raise ValueError((digest, h))
    return data


def save(name, data, digest=None):
    """Write a comparison input and print its exact size and hash."""
    (out / (name + ".bz2")).write_bytes(checked(data, digest))
    print(name, len(data), hashlib.sha256(data).hexdigest(), flush=True)


def windows(name, index):
    """Check both the range data and the re-framed block streams before concatenation."""
    rows = list(csv.DictReader((base / index).open(), delimiter="\t"))
    raws = []
    for row in rows:
        raw = out / row["window"]
        if not raw.exists():
            data = sp.check_output(
                [
                    "curl",
                    "-fsSL",
                    "--retry",
                    "3",
                    "--max-filesize",
                    "2000000",
                    "-r",
                    row["first_byte"] + "-" + row["last_byte"],
                    host,
                ]
            )
            raw.write_bytes(checked(data, row["raw_sha256"]))
        checked(raw.read_bytes(), row["raw_sha256"])
        raws.append(raw)
    sp.run(["target/release/examples/windows", out, *raws], check=True)
    save(
        name,
        b"".join(
            checked((out / (r["window"] + ".blocks.bz2")).read_bytes(), r["blocks_sha256"])
            for r in rows
        ),
    )


if sys.argv[2] in ("train", "pressure"):
    commit = "2d864b5a9e87aac31f36efa6333361f2b6b4a94a"
    names = (
        sp.check_output(["git", "ls-tree", "--name-only", commit + ":docs/journal"])
        .decode()
        .splitlines()
    )
    prose = b"".join(
        sp.check_output(["git", "show", commit + ":docs/journal/" + f])
        for f in sorted(names)
        if f.endswith(".md")
    )
    save(
        "text",
        bz2.compress(prose[:8_000_000]) * 8,
        "951ab61762d067e614294d248b269e256afdaf19127cfee8980de206b953833e",
    )
    save(
        "pattern",
        bz2.compress(bytes(range(251)) * 400_000),
        "c0d7a6d4cccdb34571d9bcd4bfd47527708d278aaaa0f2f3ce778a2292e29691",
    )
    if sys.argv[2] == "train":
        windows("wiki", "enwiki-fallback-route/results/windows.tsv")
    else:
        save("phase", bz2.compress((bytes(range(89, 238)) + bytes(range(89))) * 220_000, 6))
elif sys.argv[2] == "held":
    data = b"".join(p.read_bytes() for p in sorted(Path("src").rglob("*.rs")))
    save("source", bz2.compress(data) * max(1, 48_000_000 // len(data)))
    save("phase", bz2.compress((bytes(range(89, 238)) + bytes(range(89))) * 220_000, 6))
    save("random", bz2.compress(random.Random(0).randbytes(60_000_000)))
    windows("held", "front-written-rank-table/results/heldout-windows.tsv")
else:
    raise ValueError(sys.argv[2])
