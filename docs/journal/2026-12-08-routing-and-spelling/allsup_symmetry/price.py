#!/usr/bin/env python3
"""Isolated consumer prices for weave.cpp. Requires g++, Valgrind and its headers."""

import argparse
import csv
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys
from instrument import generate, here
from reference import reference

events = ("Ir", "Dr", "Dw", "DLmr", "DLmw")
counts = (
    "batches",
    "parts",
    "roots",
    "children",
    "literal_bytes",
    "external_ranges",
    "external_bytes",
    "peak_work_bytes",
    "input_bytes",
)
common = [
    "geometry",
    "refine",
    "phase",
    "scan",
    "fringes",
    "patch",
    "eliminate",
    "routes",
    "jobs",
    "probes",
    "schedule_check",
]


def build(work):
    generate(work / "one.cpp")
    for binary, flags in [("count", []), ("measure", ["-g", "-DPROFILE"])]:
        subprocess.run(
            ["g++", "-std=c++17", "-O3", *flags, "one.cpp", "-o", binary], cwd=work, check=True
        )


def profile(item):
    trial, work, data = item
    info, d, kind = trial
    n = info["provenance"]["large_block_index"]
    pref = Path("profiles") / f"{n}-{d}-{kind}"
    args = [data / info["file"], str(info["primary_index"]), str(d), kind, str(pref) + ".raw"]
    dest = work / args[-1]
    expected = (work / f"block-{n}.raw").read_bytes()
    with (work / pref).with_suffix(".txt").open("w") as f:
        subprocess.run(["./count", *args], cwd=work, stdout=f, check=True)
    assert dest.read_bytes() == expected
    dest.unlink()
    with (work / pref).with_suffix(".log").open("w") as f:
        subprocess.run(
            [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--D1=32768,8,64",
                "--LL=262144,4,64",
                "--callgrind-out-file=" + str(pref) + ".cg",
                "./measure",
                *args,
            ],
            cwd=work,
            stdout=f,
            stderr=subprocess.STDOUT,
            check=True,
        )
    assert dest.read_bytes() == expected
    print(n, d, kind, "verified", file=sys.stderr, flush=True)


def reduce_one(work, trial, old):
    info, d, kind = trial
    n = info["provenance"]["large_block_index"]
    pref = work / "profiles" / f"{n}-{d}-{kind}"
    assert pref.with_suffix(".raw").read_bytes() == (work / f"block-{n}.raw").read_bytes()
    row = dict(block=n, depth=d, reader=kind)
    stats = list(map(int, pref.with_suffix(".txt").read_text().split()))
    assert len(stats) == len(counts)
    row.update(zip(counts, stats))
    row["peak_with_input"] = row["peak_work_bytes"] + row["input_bytes"]
    b = row["batches"]
    bounded = kind == "bounded"
    assert b == (old["visits"] if bounded else 2 * old["routed_pairs"])
    assert row["parts"] == (old["residual"] if bounded else 0)
    assert row["literal_bytes"] == old["literal_bytes" if bounded else "tail_bytes"]
    assert (row["literal_bytes"] + row["roots"] + row["children"] + (0 if bounded else b)) == old[
        "n"
    ]
    # One array element per indexed table access, even if split into several
    # fields. Tail descriptors are internal to Step in the bounded reader.
    row["head_reads"] = row["tail_reads"] = row["shared_reads"] = 0 if bounded else b
    row["logical_reads"] = (
        b
        + row["parts"]
        + row["head_reads"]
        + row["tail_reads"]
        + row["shared_reads"]
        + row["children"]
        + row["external_ranges"]
    )
    row["logical_dependent"] = row["logical_reads"] - (1 if bounded else 3)
    row["refined_arcs"] = old["refined_arcs"]
    row["last_arcs"] = old["last_arcs"]
    row["probes"] = old["probes"]
    row["pair_steps"] = old["pair_steps"]
    phases = {}
    expected = common + ["select" if bounded else "pack", "read_" + kind, "release"]
    for i, name in enumerate(expected, 1):
        text = Path(str(pref) + f".cg.{i}").read_text()
        assert "desc: Trigger: Client Request: " + name + "\n" in text
        assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in text
        ev = re.search(r"^events: (.+)$", text, re.M)[1].split()
        nums = list(map(int, re.search(r"^totals: (.+)$", text, re.M)[1].split()))
        assert len(ev) == len(nums)
        costs = dict(zip(ev, nums))
        phases[name] = {key: costs[key] for key in events}
    for section, names in [
        ("build", expected[:-2]),
        ("walk", expected[-2:-1]),
        ("release", expected[-1:]),
    ]:
        for key in events:
            row[section + "_" + key] = sum(phases[name][key] for name in names)
    return row, [dict(block=n, depth=d, reader=kind, phase=k, **v) for k, v in phases.items()]


def save(path, rows):
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("columns", type=Path)
    ap.add_argument("work", type=Path, help="new scratch dir, or existing profiles for --read")
    ap.add_argument("--read", action="store_true")
    ap.add_argument("--workers", type=int, default=2)
    args = ap.parse_args()
    data, work = args.columns.resolve(), args.work.resolve()
    if not args.read:
        work.mkdir()
        (work / "profiles").mkdir()
        build(work)
    with (here / "pair_transport/followup/blocks.csv").open() as f:
        old = {
            (r["file"], int(r["depth"])): {k: int(v) for k, v in r.items() if k != "file"}
            for r in csv.DictReader(f)
        }
    manifest = json.loads((data / "manifest.json").read_text())
    infos = sorted(manifest["blocks"], key=lambda r: r["provenance"]["large_block_index"])
    for info in infos:
        n = info["provenance"]["large_block_index"]
        raw = (data / info["file"]).read_bytes()
        assert len(raw) == info["n"] and sha256(raw).hexdigest() == info["sha256"]
        expected = reference(raw, info["primary_index"])
        (work / f"block-{n}.raw").write_bytes(expected)
    cases = [(info, d, k) for d in (3, 7) for k in ("bounded", "compact") for info in infos]
    assert len(cases) == 24
    if not args.read:
        with ThreadPoolExecutor(args.workers) as pool:
            list(pool.map(profile, [(t, work, data) for t in cases]))
    rows, phases = [], []
    for info, d, k in cases:
        row, detail = reduce_one(work, (info, d, k), old[info["file"], d])
        rows.append(row)
        phases.extend(detail)
    save(work / "prices.csv", rows)
    save(work / "phases.csv", phases)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    main()
