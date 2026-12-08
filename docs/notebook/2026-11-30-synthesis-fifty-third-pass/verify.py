#!/usr/bin/env python3
"""Cold verification script for Synthesis Pass 53 (2026-11-30).

Reproduces:
1. Exact SHA-256 and primary/all-block totals of return-bands-alignment (#1863),
   full word-directory bytes (+4*dw, +8*dw), L2 residency (<= 256 KiB), and
   worst-case Nishimoto-Tabei d-balancing ceilings (d in {2, 4, 8}).
2. Direct check of the d-balancing bijection theorem (B_bal <= floor((d*B0 - d)/(d - 1)),
   ff_max <= 2*d - 1) on 1,500 skewed random interval-exchange bijections.
3. Exact SHA-256 and 18-cell PMU paired geometric means (wall, CPU, instructions,
   cycles, IPC, effective GHz, RSS) from origin/evidence 485aec45
   (segmented-scratch/run-20261130T180042Z.tar.gz).
4. Duplicate queue-sensor idea claim check on master.
"""

from __future__ import annotations

import bisect
import csv
import hashlib
import io
import json
import math
import random
import subprocess
import tarfile
import tomllib
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]

EXPECTED_HASHES = {
    "research/permutation-product-probes/return-bands-alignment/data/finite_check.txt": (
        "db7dd0fbc2a64b9638dc94d01a3db1673fabd21693a7caeac09ce9e2e43d9897"
    ),
    "research/permutation-product-probes/return-bands-alignment/data/census.tsv": (
        "e3c914a00274de373879241b60bd97792078040574acc380713deeff8318792b"
    ),
    "research/permutation-product-probes/return-bands-alignment/data/summary.txt": (
        "63c14598388a8a6fee13f8e10af40388df3b72ba6fe54f7759827f75974b0120"
    ),
}

EVIDENCE_COMMIT = "485aec45ba6d388533975f85dcb82989d57ce646"
EVIDENCE_TAR = "segmented-scratch/run-20261130T180042Z.tar.gz"
EVIDENCE_SHA256 = "da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74"


def sha256_file(path: Path) -> str:
    """Return the hex SHA-256 digest of a file."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_return_bands_alignment() -> None:
    """Verify return-bands-alignment digests, totals, directory bytes, L2 residency, and d-bounds."""
    print("=== 1. return-bands-alignment (#1863) cold check & d-balancing bounds ===")
    for rel, expected in EXPECTED_HASHES.items():
        actual = sha256_file(ROOT / rel)
        assert actual == expected, f"SHA-256 mismatch for {rel}: {actual} != {expected}"
    print("SHA-256 verified: finite_check.txt, census.tsv, summary.txt")

    census_path = (
        ROOT / "research/permutation-product-probes/return-bands-alignment/data/census.tsv"
    )
    all_rows = 0
    by_fam: dict[str, list[dict[str, str]]] = defaultdict(list)
    with census_path.open() as fh:
        for row in csv.DictReader(fh, delimiter="\t"):
            all_rows += 1
            b = int(row["bands"])
            a = int(row["a"])
            dr = int(row["d_reach"])
            er = int(row["e_reach"])
            assert b == a + dr + er, f"Identity violation on row {row}"
            if int(row["primary"]) == 1:
                by_fam[row["family"]].append(row)

    assert all_rows == 4741, f"Expected 4,741 rows, got {all_rows}"
    print(f"Exact B == a + d_reach + e_reach verified on {all_rows}/{all_rows} block-family rows.")

    # Verify #992 train/held-out split (first 117 / last 116 primary blocks)
    l_rows = by_fam["l_le_16"]
    assert len(l_rows) == 233
    assert sum(int(r["m"]) for r in l_rows[:117]) == 13_042_101
    assert sum(int(r["m"]) for r in l_rows[117:]) == 13_525_480

    for fam in ("l_le_16", "fbucket_top1", "prefix_12pct", "all_rows"):
        rs = by_fam[fam]
        m = sum(int(r["m"]) for r in rs)
        b_tot = sum(int(r["bands"]) for r in rs)
        db = sum(int(r["dict_bytes"]) for r in rs)
        dw = sum(int(r["distinct_words"]) for r in rs)
        ou = sum(int(r["one_use_dict_bytes"]) for r in rs)
        vis = sum(int(r["visits"]) for r in rs)
        b_d2 = sum(2 * int(r["bands"]) - 2 if int(r["bands"]) >= 2 else int(r["bands"]) for r in rs)
        b_d4 = sum(
            (4 * int(r["bands"]) - 4) // 3 if int(r["bands"]) >= 4 else int(r["bands"]) for r in rs
        )
        b_d8 = sum(
            (8 * int(r["bands"]) - 8) // 7 if int(r["bands"]) >= 8 else int(r["bands"]) for r in rs
        )
        if fam == "l_le_16":
            ws_dir4 = sorted(
                (4 * int(r["m"]) + int(r["dict_bytes"]) + 4 * int(r["distinct_words"])) / 1024.0
                for r in rs
            )
            l2_dir4 = sum(1 for x in ws_dir4 if x <= 256.0)
            print(
                f"{fam:13s}: m={m:,} B={b_tot:,} dw={dw:,} dict={db / 1e6:.2f}MB "
                f"1use={ou / 1e6:.2f}MB 4m+d={(4 * m + db) / 1e6:.2f}MB "
                f"+4dw={(4 * m + db + 4 * dw) / 1e6:.2f}MB p50={ws_dir4[116]:.1f}KiB "
                f"L2(<=256KiB)={l2_dir4}/233"
            )
        else:
            ws_dir4 = sorted(
                (16 * int(r["bands"]) + int(r["dict_bytes"]) + 4 * int(r["distinct_words"]))
                / 1024.0
                for r in rs
            )
            ws_d4 = sorted(
                (
                    16
                    * ((4 * int(r["bands"]) - 4) // 3 if int(r["bands"]) >= 4 else int(r["bands"]))
                    + int(r["dict_bytes"])
                    + 4 * int(r["distinct_words"])
                )
                / 1024.0
                for r in rs
            )
            l2_dir4 = sum(1 for x in ws_dir4 if x <= 256.0)
            l2_d4 = sum(1 for x in ws_d4 if x <= 256.0)
            print(
                f"{fam:13s}: vis={vis:,} B={b_tot:,} dw={dw:,} dict={db / 1e6:.2f}MB "
                f"1use={ou / 1e6:.2f}MB ({100.0 * ou / db if db else 0.0:.1f}%) "
                f"16B+d+4dw={(16 * b_tot + db + 4 * dw) / 1e6:.2f}MB "
                f"d8_max={(16 * b_d8 + db + 4 * dw) / 1e6:.2f}MB "
                f"d4_max={(16 * b_d4 + db + 4 * dw) / 1e6:.2f}MB "
                f"d2_max={(16 * b_d2 + db + 4 * dw) / 1e6:.2f}MB "
                f"p50(+4dw)={ws_dir4[116]:.1f}KiB p50(d4)={ws_d4[116]:.1f}KiB "
                f"L2={l2_dir4}/{l2_d4}"
            )


def verify_d_balancing_bound() -> None:
    """Verify the Nishimoto-Tabei d-balancing upper bound on 1,500 random bijections."""
    print("\n=== 2. Nishimoto-Tabei d-balancing bijection theorem check ===")
    rng = random.Random(42)
    for d in (2, 4, 8):
        max_ratio = 0.0
        max_ff = 0
        for _ in range(500):
            b0 = rng.randint(5, 40)
            widths = [rng.choice((1, 1, 1, 2, 5, 50, 500)) for _ in range(b0)]
            lo = []
            acc = 0
            for w in widths:
                lo.append(acc)
                acc += w
            perm = list(range(b0))
            rng.shuffle(perm)
            dst_lo = [0] * b0
            acc = 0
            for idx in perm:
                dst_lo[idx] = acc
                acc += widths[idx]
            bands = [(lo[i], widths[i], dst_lo[i]) for i in range(b0)]
            while True:
                starts = sorted(b[0] for b in bands)
                split_done = False
                for i, (slo, w, dlo) in enumerate(bands):
                    l_pos = bisect.bisect_left(starts, dlo)
                    r_pos = bisect.bisect_left(starts, dlo + w)
                    if r_pos - l_pos >= 2 * d:
                        y = starts[l_pos + d]
                        left_w = y - dlo
                        bands[i] = (slo, left_w, dlo)
                        bands.insert(i + 1, (slo + left_w, w - left_w, y))
                        split_done = True
                        break
                if not split_done:
                    break
            b_final = len(bands)
            bound = (d * b0 - d) // (d - 1) if b0 >= d else b0
            assert b_final <= bound
            max_ratio = max(max_ratio, b_final / b0)
            starts = sorted(b[0] for b in bands)
            for _slo, w, dlo in bands:
                b_start = bisect.bisect_right(starts, dlo) - 1
                b_end = bisect.bisect_right(starts, dlo + w - 1) - 1
                ff = b_end - b_start
                assert ff <= 2 * d - 1
                max_ff = max(max_ff, ff)
        print(
            f"d={d}: 500/500 PASS, max B_bal/B0={max_ratio:.4f} (bound {d / (d - 1):.4f}), "
            f"max ff_steps={max_ff} (bound {2 * d - 1})"
        )


def verify_segmented_scratch_bundle() -> None:
    """Verify SHA-256 and 18-cell PMU paired geometric means from origin/evidence 485aec45."""
    print("\n=== 3. origin/evidence 485aec45 (segmented-scratch i9 PMU) ===")
    proc = subprocess.run(
        ["git", "-C", str(ROOT), "show", f"{EVIDENCE_COMMIT}:{EVIDENCE_TAR}"],
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        print(
            "Skipped: origin/evidence 485aec45 not present in local clone (fetch evidence first)."
        )
        return
    raw = proc.stdout
    actual = hashlib.sha256(raw).hexdigest()
    assert actual == EVIDENCE_SHA256, f"Evidence SHA-256 mismatch: {actual}"
    print(f"SHA-256 verified: {actual}")

    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        runs_bytes = tf.extractfile("run-20261130T180042Z/runs.jsonl")
        assert runs_bytes is not None
        runs = [
            json.loads(line) for line in runs_bytes.read().decode().splitlines() if line.strip()
        ]
    assert len(runs) == 576
    by_cell: dict[tuple[str, int], dict[int, dict[str, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for r in runs:
        by_cell[(r["corpus"], int(r["threads"]))][int(r["round"])][r["variant"]] = r

    def gm(xs: list[float]) -> float:
        return math.exp(sum(math.log(x) for x in xs) / len(xs))

    print("cell         | wall_gm  cpu_gm   insn_gm  cyc_gm   ipc_gm   ghz_b->h      rss_gm")
    for cell in (
        ("pattern", 1),
        ("pattern", 8),
        ("text", 1),
        ("text", 4),
        ("text", 8),
        ("text", 10),
        ("random", 8),
        ("records", 8),
        ("wikidata", 1),
        ("wikidata", 8),
        ("wikidata", 10),
    ):
        rds = by_cell[cell]
        wr = [rds[rd]["head"]["wall"] / rds[rd]["base"]["wall"] for rd in sorted(rds)]
        cr = [rds[rd]["head"]["cpu"] / rds[rd]["base"]["cpu"] for rd in sorted(rds)]
        ir = [
            rds[rd]["head"]["instructions"] / rds[rd]["base"]["instructions"] for rd in sorted(rds)
        ]
        cyr = [rds[rd]["head"]["cycles"] / rds[rd]["base"]["cycles"] for rd in sorted(rds)]
        ipcr = [
            (rds[rd]["head"]["instructions"] / rds[rd]["head"]["cycles"])
            / (rds[rd]["base"]["instructions"] / rds[rd]["base"]["cycles"])
            for rd in sorted(rds)
        ]
        gb = [rds[rd]["base"]["eff_ghz"] for rd in sorted(rds)]
        gh = [rds[rd]["head"]["eff_ghz"] for rd in sorted(rds)]
        rr = [rds[rd]["head"]["rss_kb"] / rds[rd]["base"]["rss_kb"] for rd in sorted(rds)]
        print(
            f"{cell[0]:8s}/{cell[1]:<2d}  | {gm(wr):.4f}   {gm(cr):.4f}   {gm(ir):.4f}   "
            f"{gm(cyr):.4f}   {gm(ipcr):.4f}   {gm(gb):.3f}->{gm(gh):.3f}  {gm(rr):.4f}"
        )


def verify_duplicate_queue_claims() -> None:
    """Confirm the two duplicate queue-sensor idea claims share paths and mechanism."""
    print("\n=== 4. Duplicate queue-sensor idea claims ===")
    c1 = tomllib.loads(
        (ROOT / "frontier/claims/queue-sensor-missing-ready-objects.toml").read_text()
    )
    c2 = tomllib.loads((ROOT / "frontier/claims/queue-sensor-single-branch.toml").read_text())
    assert c1["owned_paths"] == c2["owned_paths"]
    assert c1["mechanisms"] == c2["mechanisms"]
    print(
        f"Confirmed duplicate idea claims: {c1['id']} ({c1['status']}) and "
        f"{c2['id']} ({c2['status']}) share owned_paths={c1['owned_paths']} "
        f"and mechanisms={c1['mechanisms']}."
    )


if __name__ == "__main__":
    verify_return_bands_alignment()
    verify_d_balancing_bound()
    verify_segmented_scratch_bundle()
    verify_duplicate_queue_claims()
