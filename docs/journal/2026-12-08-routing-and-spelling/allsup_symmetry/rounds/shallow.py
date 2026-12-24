"""Reuse the isolated Callgrind harness and reducer for the bounded reader at 1 and 2."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys

base = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(base))
import price


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("columns", type=Path)
    cli.add_argument("work", type=Path)
    cli.add_argument("--workers", type=int, default=3)
    cli.add_argument("--read", action="store_true")
    args = cli.parse_args()
    data, work = args.columns.resolve(), args.work.resolve()
    if not args.read:
        work.mkdir()
        (work / "profiles").mkdir()
        price.build(work)
    with (base / "pair_transport/followup/blocks.csv").open() as f:
        old = {
            (r["file"], int(r["depth"])): {k: int(v) for k, v in r.items() if k != "file"}
            for r in csv.DictReader(f)
        }
    infos = sorted(
        json.loads((data / "manifest.json").read_text())["blocks"],
        key=lambda r: r["provenance"]["large_block_index"],
    )
    for info in infos:
        n = info["provenance"]["large_block_index"]
        raw = (data / info["file"]).read_bytes()
        assert len(raw) == info["n"] and sha256(raw).hexdigest() == info["sha256"]
        reference = price.reference(raw, info["primary_index"])
        (work / f"block-{n}.raw").write_bytes(reference)
    trials = [(b, d, "bounded") for d in (1, 2) for b in infos]
    assert len(trials) == 12
    if not args.read:
        with ThreadPoolExecutor(args.workers) as pool:
            list(pool.map(price.profile, [(t, work, data) for t in trials]))
    rows, phases = [], []
    for b, d, k in trials:
        row, detail = price.reduce_one(work, (b, d, k), old[b["file"], d])
        rows.append(row)
        phases.extend(detail)
    price.save(work / "prices.csv", rows)
    price.save(work / "phases.csv", phases)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    main()
