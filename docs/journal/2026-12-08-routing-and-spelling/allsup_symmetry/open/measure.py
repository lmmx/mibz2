#!/usr/bin/env python3
"""Profile Open from capped u16 runs in an isolated copy of the Rust crate."""

from pathlib import Path
import argparse
import array
import csv
import hashlib
import json
import os
import re
import shutil
import subprocess as sp
import sys

here = Path(__file__).resolve().parent
blocks = (0, 2, 85, 143, 207, 210)
stats = (
    "records",
    "visits",
    "rejected",
    "hit_probes",
    "long",
    "long_bytes",
    "slot_reloads",
    "slots",
    "spelling_bytes",
    "out_capacity",
)


def build(src, work):
    for f in ("src", "examples", "benches", "tests"):
        shutil.copytree(src / f, work / f)
    for f in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"):
        shutil.copyfile(src / f, work / f)
    lib = work / "src/lib.rs"
    text = lib.read_text()
    assert text.count("\nmod open;") == 1
    lib.write_text(text.replace("\nmod open;", "\npub mod open;"))
    with (work / "src/open.rs").open("a") as f:
        f.write("\n" + (here / "harness.rs").read_text())
    shutil.copyfile(here / "driver.rs", work / "examples/price_open.rs")
    assert sp.check_output(["rustc", "-V"], cwd=work, text=True).startswith("rustc 1.99.1 ")
    sp.run(
        ["cargo", "build", "--release", "--locked", "--example", "price_open"], cwd=work, check=True
    )


def prepare(data, p):
    # Independent LF oracle and the 127-capped runs::front representation.
    n = len(data)
    counts = [0] * 256
    records = array.array("H")
    for c in data:
        counts[c] += 1
        if records and records[-1] >> 8 == c and records[-1] & 255 < 127:
            records[-1] += 1
        else:
            records.append(256 * c + 1)
    if sys.byteorder == "big":
        records.byteswap()
    offsets = [0]
    for h in counts:
        offsets.append(offsets[-1] + h)
    lf = array.array("I")
    for c in data:
        lf.append(offsets[c])
        offsets[c] += 1
    out = bytearray(n)
    j = p
    for i in range(n - 1, -1, -1):
        out[i] = data[j]
        j = lf[j]
        assert j != p or i == 0
    assert j == p
    return records.tobytes(), out


def price(work, info, data, read):
    b = info["provenance"]["large_block_index"]
    raw = (data / info["file"]).read_bytes()
    n, p = len(raw), info["primary_index"]
    assert n == info["n"] and hashlib.sha256(raw).hexdigest() == info["sha256"]
    rec, out = prepare(raw, p)
    src, dst = work / f"{b}.records", work / f"block-{b}.raw"
    binary = work / "target/release/examples/price_open"
    row = {"block": b, "n": n}
    src.write_bytes(rec)
    for phase in ("build", "walk", "massif"):
        prefix = work / f"{b}-{phase}"
        profile, log = prefix.with_suffix(".out"), prefix.with_suffix(".log")
        if not read:
            if phase == "massif":
                vg = [
                    "--tool=massif",
                    "--time-unit=B",
                    "--peak-inaccuracy=0.0",
                    "--max-snapshots=500",
                    "--massif-out-file=" + str(profile),
                ]
            else:
                vg = [
                    "--tool=callgrind",
                    "--cache-sim=yes",
                    "--D1=32768,8,64",
                    "--LL=262144,4,64",
                    "--toggle-collect=*price_open_" + phase + "*",
                    "--callgrind-out-file=" + str(profile),
                ]
            with log.open("w") as f:
                sp.run(
                    ["valgrind", *vg, binary, src, str(n), str(p), dst],
                    check=True,
                    stdout=f,
                    stderr=sp.STDOUT,
                )
            assert dst.read_bytes() == out
        result = profile.read_text()
        vals = json.loads(re.search(r"^\[[0-9, ]+\]$", log.read_text(), re.M)[0])
        if phase == "build":
            assert len(vals) == len(stats) and len(rec) == 2 * vals[0]
            row.update(zip(stats, vals))
        else:
            assert all(row[k] == v for k, v in zip(stats, vals))
        if phase == "massif":
            heaps = list(map(int, re.findall(r"^mem_heap_B=(\d+)$", result, re.M)))
            row["peak_heap"] = max(heaps)
            # Fresh output starts at zero and grows by n+INLINE on the first
            # constructor line. Subtract the previous live heap (including
            # capped run records and argv). Require the matching input drop.
            bases = [
                v
                for i, (v, w) in enumerate(zip(heaps, heaps[1:]))
                if i and w - v == n + 16 and heaps[i - 1] - v == len(rec)
            ]
            assert len(bases) == 1 and bases[0] >= len(rec)
            row["peak_work_bytes"] = max(heaps) - bases[0]
            row["peak_work_with_records"] = row["peak_work_bytes"] + len(rec)
            continue
        assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in result
        labels = re.search(r"^events: (.+)$", result, re.M)[1].split()
        counts = list(map(int, re.search(r"^totals: (.+)$", result, re.M)[1].split()))
        assert len(labels) == len(counts)
        ev = dict(zip(labels, counts))
        assert ev["Ir"] > 0 and "price_open_" + phase in result
        for field in ["Ir", "Dr", "Dw", "DLmr", "DLmw"]:
            row[phase + "_" + field] = ev[field]
        if phase == "build":
            # Inclusive call arcs into disjoint immediate children of build.
            names = dict(re.findall(r"^c?fn=\((\d+)\) (.+)$", result, re.M))
            arcs = re.findall(r"^cfn=\((\d+)\).*\ncalls=\d+ .*\n\S+ (\d+)", result, re.M)
            remaining = ev["Ir"]
            for name in ("construct_first_slot8", "induced_with", "wire_fwd_edges"):
                ir = [int(v) for key, v in arcs if name in names[key]]
                assert len(ir) == 1 and 0 < ir[0] <= remaining
                remaining -= ir[0]
                row[name + "_Ir"] = ir[0]
            row["build_other_Ir"] = remaining
    assert dst.read_bytes() == out
    row["output_sha256"] = hashlib.sha256(out).hexdigest()
    m = row["visits"]
    row["edge_reads"] = m + row["rejected"] + row["hit_probes"]
    row["tag_rmw"] = 32
    row["length_reads"] = m
    row["slot_reads"] = m + row["slot_reloads"]
    row["spelling_ranges"] = row["long"]
    row["logical_reads"] = sum(
        row[x] for x in ("edge_reads", "tag_rmw", "length_reads", "slot_reads", "spelling_ranges")
    )
    row["logical_dependent"] = row["logical_reads"] - row["tag_rmw"] - 16
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("columns", type=Path)
    p.add_argument("work", type=Path, help="new work directory outside the checkout")
    p.add_argument("--repo", type=Path, default=Path.cwd())
    action = p.add_mutually_exclusive_group()
    action.add_argument("--read", action="store_true", help="read existing profiles")
    action.add_argument("--built", action="store_true", help="use an existing scratch build")
    args = p.parse_args()
    data, work = args.columns.resolve(), args.work.resolve()
    if not args.read and not args.built:
        for key in ("CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
            os.environ.pop(key, None)
        work.mkdir()
        build(args.repo.resolve(), work)
    manifest = json.loads((data / "manifest.json").read_text())
    infos = {b["provenance"]["large_block_index"]: b for b in manifest["blocks"]}
    for i, b in enumerate(blocks):
        row = price(work, infos[b], data, args.read)
        if i == 0:
            writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
        sys.stdout.flush()


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
