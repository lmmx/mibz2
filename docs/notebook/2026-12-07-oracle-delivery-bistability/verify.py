#!/usr/bin/env python3
"""Recompute the oracle-delivery bistability table from the two i9 bundles on origin/evidence.

Reads each bundle with `git show`, checks its SHA-256 against the bundle's .sha256 file and the
receipt, and stratifies every arm's 12 rounds by the summed 425 MB edge-scratch copy time, a fixed
piece of work that every arm performs identically. Writes summary.json; `--check` recomputes and
compares instead. Standard library only; no network beyond `git`.
"""

import hashlib
import io
import json
import statistics as st
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUNDLES = [
    (
        "oracle-crossing-2x2/run-20261206T231245Z",
        "receipts/bench-oracle-crossing-2x2/20261206T231241Z-8133626c253d/evidence.json",
    ),
    (
        "oracle-crossing-composition/run-20261207T000427Z",
        "receipts/bench-oracle-crossing-composition/20261207T000423Z-dddc58079811/evidence.json",
    ),
]
# Supplied deliveries beyond the ideal-scanning/ideal-construction control SC.
EXTRA = {
    "SC": [],
    "SCv": [],
    "SCa": ["codes+order"],
    "SCb": ["spans"],
    "SCM": ["ideal MTF/RLE2"],
    "SCab": ["codes+order", "spans"],
    "SCMa": ["ideal MTF/RLE2", "codes+order"],
    "SCMab": ["ideal MTF/RLE2", "codes+order", "spans"],
}


def git_bytes(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True).stdout


def pearson(xs, ys):
    mx, my = st.mean(xs), st.mean(ys)
    sx, sy = st.pstdev(xs), st.pstdev(ys)
    if sx == 0 or sy == 0:
        return None
    return sum((a - mx) * (b - my) for a, b in zip(xs, ys)) / (len(xs) * sx * sy)


def summarise(path, receipt):
    blob = git_bytes("show", f"origin/evidence:{path}.tar.gz")
    digest = hashlib.sha256(blob).hexdigest()
    listed = git_bytes("show", f"origin/evidence:{path}.tar.gz.sha256").decode().split()[0]
    received = json.loads(git_bytes("show", f"origin/evidence:{receipt}"))
    rec_sha = received.get("sha256") or received.get("bundle_sha256")
    if digest != listed or (rec_sha and rec_sha != digest):
        raise SystemExit(f"SHA-256 mismatch for {path}: {digest} {listed} {rec_sha}")
    run = path.rsplit("/", 1)[1]
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tar:
        raw = tar.extractfile(f"{run}/raw_runs.jsonl").read().decode()
        outcome = tar.extractfile(f"{run}/outcome.txt").read().decode().strip()
    rows = [json.loads(line) for line in raw.splitlines() if line.strip()]
    arms = {}
    for arm in EXTRA:
        rs = sorted((r for r in rows if r["arm"] == arm), key=lambda r: r["round"])
        if not rs:
            continue
        wall = [r["child"]["wall"] * 1e3 for r in rs]
        copy = [r["child"]["c_timed"]["replay_edge_copy_ns"] / 1e6 for r in rs]
        walk = [r["child"]["c_timed"]["replay_walk_ns"] / 1e6 for r in rs]
        cpu = [r["user_s"] + r["sys_s"] for r in rs]
        # Largest gap in the sorted copy times: a data-chosen (post hoc) split, reported as such.
        sc = sorted(copy)
        gaps = [(sc[i + 1] - sc[i], i) for i in range(len(sc) - 1)]
        gap, at = max(gaps)
        cut = (sc[at] + sc[at + 1]) / 2
        lo = [w for w, c in zip(wall, copy) if c <= cut]
        hi = [w for w, c in zip(wall, copy) if c > cut]
        arms[arm] = {
            "deliveries": EXTRA[arm],
            "n": len(rs),
            "wall_ms_median": round(st.median(wall), 2),
            "wall_ms_min": round(min(wall), 2),
            "wall_ms_max": round(max(wall), 2),
            "wall_cv_pct": round(st.pstdev(wall) / st.mean(wall) * 100, 1),
            "cpu_s_median": round(st.median(cpu), 3),
            "walk_ms_summed_median": round(st.median(walk), 1),
            "copy_ms_summed_median": round(st.median(copy), 1),
            "copy_ms_sorted": [round(c, 1) for c in sc],
            "r_wall_copy": None if pearson(wall, copy) is None else round(pearson(wall, copy), 2),
            "largest_copy_gap_ms": round(gap, 1),
            "split_at_copy_ms": round(cut, 1),
            "low_copy_rounds": len(lo),
            "low_copy_wall_ms_median": round(st.median(lo), 2) if lo else None,
            "high_copy_rounds": len(hi),
            "high_copy_wall_ms_median": round(st.median(hi), 2) if hi else None,
        }
    return {"bundle": f"{path}.tar.gz", "sha256": digest, "outcome": outcome, "arms": arms}


def main():
    summary = {
        "note": (
            "Post hoc stratification of frozen bundles. Frozen verdicts are unchanged; "
            "the split is the largest gap in each arm's sorted copy times, chosen after "
            "seeing the data."
        ),
        "bundles": [summarise(p, r) for p, r in BUNDLES],
    }
    text = json.dumps(summary, indent=1, sort_keys=True) + "\n"
    out = HERE / "summary.json"
    if "--check" in sys.argv:
        if out.read_text() != text:
            raise SystemExit("summary.json differs from a fresh recomputation")
        print("ok: summary.json reproduces from origin/evidence")
    else:
        out.write_text(text)
        print(f"wrote {out}")


if __name__ == "__main__":
    main()
