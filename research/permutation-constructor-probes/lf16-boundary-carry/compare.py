"""Run whole-stream, per-link and error transcript checks without scoring any timings."""

import hashlib
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from build import harness

TRAIN = ["text", "wiki", "pattern"]
GUARD = ["docs", "articles", "source", "held", "phase", "random", "wikidata"]


def check(scratch, mode, variants):
    """Check every product against an independent fill and a plain primary-cycle walk."""
    if mode == "corrupt":
        damage(scratch, variants)
        return
    assert mode in ("train", "held")
    for name in TRAIN if mode == "train" else GUARD:
        ref = scratch / "data" / (name + ".out")
        for worker in ["0"] if mode == "train" else ["0", "w10"]:
            prior = None
            for arm in variants:
                result = sp.run(
                    [
                        scratch / (arm + "-check"),
                        ref.with_suffix(".bz2"),
                        worker,
                        str(ref.stat().st_size),
                        ref,
                    ],
                    text=True,
                    capture_output=True,
                )
                if result.returncode:
                    print(result.stderr[-1200:])
                    result.check_returncode()
                values = list(map(int, result.stdout.split()))
                assert len(values) == 6 and values[1:3] == [
                    int(worker.strip("w")),
                    ref.stat().st_size,
                ]
                records = result.stderr.splitlines()
                assert all(s.startswith("OK ") and len(s.split()) == 4 for s in records)
                keys = sorted(records) if worker != "0" else records
                if prior is not None:
                    assert keys == prior
                prior = keys
                rows = sum(int(r.split()[1]) for r in keys)
                print(
                    name,
                    worker,
                    arm,
                    "checked",
                    len(keys),
                    rows,
                    "delivered",
                    values[2],
                    "keys",
                    hashlib.sha256("\n".join(keys).encode()).hexdigest(),
                    flush=True,
                )


def damage(scratch, variants):
    """Compare exact bytes, errors and retries on the original 150 compressed inputs."""
    with tempfile.TemporaryDirectory(dir=scratch) as tmp:
        folder = Path(tmp)
        sp.run([sys.executable, "-c", harness("corrupt.py"), folder], check=True)
        sources = sorted(folder.glob("*.bz2"))
        assert len(sources) == 150
        ref = folder / "base-clock.log"
        for arm in ["base-clock", *(v + "-check" for v in variants)]:
            dest = folder / (arm + ".log")
            with dest.open("wb") as f:
                p = sp.run([scratch / (arm + "-errors"), *sources], stdout=f, stderr=sp.PIPE)
            if p.returncode:
                print(p.stderr[-1200:])
                p.check_returncode()
            if dest != ref:
                sp.run(["cmp", ref, dest], check=True)
            with dest.open("rb") as f:
                print(
                    arm,
                    "streams",
                    len(sources),
                    "delivered transcript",
                    dest.stat().st_size,
                    hashlib.file_digest(f, "sha256").hexdigest(),
                    "validated calls",
                    sum(line.startswith(b"OK ") for line in p.stderr.splitlines()),
                    flush=True,
                )


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3:])
