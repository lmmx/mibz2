"""Cold verification script for Synthesis Pass 52.

Run from the repository root after fetching `origin/evidence`:
    git fetch -q origin evidence
    python3 docs/notebook/2026-11-30-synthesis-fifty-second-pass/verify.py
"""

from collections import defaultdict
import csv
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
from statistics import geometric_mean, median
import subprocess
import tarfile

EVIDENCE_PREFLIGHT = "d82e1a34b9f585a8873306fcd06397b03f9111a7"
EVIDENCE_R2 = "17e598414d70565e7c7725bd3b4487c157d94586"
EVIDENCE_A6B = "811ca233b000009907c3cca6bcd1341801f6a153"


def git(*args: str) -> bytes:
    """Run a git subcommand and return raw stdout bytes."""
    return subprocess.check_output(["git", *args])


def verify_bundle(commit: str, relpath: str) -> bytes:
    """Read an evidence tarball from git and verify its SHA-256 sidecar."""
    blob = git("show", f"{commit}:{relpath}")
    expected = git("show", f"{commit}:{relpath}.sha256").decode().split()[0]
    actual = hashlib.sha256(blob).hexdigest()
    if actual != expected:
        raise ValueError(f"SHA-256 mismatch for {commit}:{relpath}: {actual} != {expected}")
    print(f"OK {commit[:8]}:{relpath} sha256={actual}")
    return blob


def check_preflight_text_10t() -> None:
    """Verify per-round and per-order text 10T ratios from preflight 20261130T141350Z."""
    print("\n== 1. Preflight 20261130T141350Z text 10T per-round check ==")
    blob = verify_bundle(EVIDENCE_PREFLIGHT, "release-preflight/20261130T141350Z.tar.gz")
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tf:
        (name,) = [m for m in tf.getnames() if PurePosixPath(m).name == "runs.jsonl"]
        rows = [json.loads(line) for line in tf.extractfile(name)]
    rounds = defaultdict(list)
    for r in rows:
        if r["corpus"] == "text" and r["threads"] == 10:
            rounds[r["round"]].append(r)
    cf, bf = [], []
    for rd in sorted(rounds):
        pair = rounds[rd]
        (cand,) = [x for x in pair if x["arm"] == "mibz2"]
        (base,) = [x for x in pair if x["arm"].startswith("mibz2@")]
        order = "cand-first" if pair[0] is cand else "base-first"
        ratio = cand["wall"] / base["wall"]
        (cf if order == "cand-first" else bf).append(ratio)
        print(
            f"  round {rd:2d} ({order}): cand={cand['wall'] * 1000:6.2f} ms"
            f" base={base['wall'] * 1000:6.2f} ms ratio={ratio:.4f}"
        )
    all_r = cf + bf
    without_worst = [x for x in all_r if x != max(all_r)]
    print(
        f"  cand-first gm={geometric_mean(cf):.4f} med={median(cf):.4f}"
        f" (>1: {sum(x > 1 for x in cf)}/{len(cf)})"
    )
    print(
        f"  base-first gm={geometric_mean(bf):.4f} med={median(bf):.4f}"
        f" (>1: {sum(x > 1 for x in bf)}/{len(bf)})"
    )
    print(
        f"  pooled gm={geometric_mean(all_r):.4f},"
        f" leave-worst-out={geometric_mean(without_worst):.4f},"
        f" >1: {sum(x > 1 for x in all_r)}/{len(all_r)}"
    )


def check_r2_recalibration() -> None:
    """Verify recalibrate-0523-r2 pin, Holm verdicts, and counters.py --events imc errors."""
    print("\n== 2. Recalibrate-0523-r2 bundle check ==")
    blob = verify_bundle(EVIDENCE_R2, "recalibrate-0523-r2/run-20261130T170042Z.tar.gz")
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tf:
        for fname in ("commit.txt", "pin.txt"):
            (m,) = [n for n in tf.getnames() if PurePosixPath(n).name == fname]
            print(f"  {fname}: {tf.extractfile(m).read().decode().strip()}")
        (pm,) = [n for n in tf.getnames() if PurePosixPath(n).name == "pinned-verdict.txt"]
        ptxt = tf.extractfile(pm).read().decode()
        for line in ptxt.splitlines():
            if "A FINDING" in line or "THE CHOICE" in line:
                print(" ", line.strip())
        (cm,) = [n for n in tf.getnames() if PurePosixPath(n).name == "console.log"]
        clog = tf.extractfile(cm).read().decode()
        imc_errs = [line for line in clog.splitlines() if "invalid choice: 'imc'" in line]
        print(f"  console.log `--events imc` errors: {len(imc_errs)}")


def check_a6b_digest() -> None:
    """Verify the archived a6b-overlay-dict bundle digest."""
    print("\n== 3. A6b overlay-dict bundle digest check ==")
    verify_bundle(EVIDENCE_A6B, "a6b-overlay-dict/run-20261130T150015Z.tar.gz")


def check_permutation_atlas() -> None:
    """Recompute pass 51 byte bounds and move-structure FL byte-per-row crossover."""
    print("\n== 4. Permutation atlas cold check (synthesise-51 + move-structure FL crossover) ==")
    census_p = Path("research/permutation-product-probes/return-bands-census/data/census.tsv")
    summary_p = Path("research/permutation-product-probes/return-bands-census/data/summary.txt")
    v3_p = Path(
        "research/permutation-constructor-probes/band-bipartite-f1a/data/heldout_v3_container.txt"
    )
    for p in (census_p, summary_p, v3_p):
        print(f"  {p} sha256={hashlib.sha256(p.read_bytes()).hexdigest()}")
    with census_p.open() as f:
        rows = [r for r in csv.DictReader(f, delimiter="\t") if r["width"] == "16"]
    prim = [r for r in rows if r["primary"] == "1"]
    nonp = [r for r in rows if r["primary"] == "0"]
    sum_n = sum(int(r["n"]) for r in prim)
    sum_r = sum(int(r["r"]) for r in prim)
    sum_m = sum(int(r["m"]) for r in prim)
    sum_B = sum(int(r["bands"]) for r in prim)
    bmp_n = sum((int(r["n"]) + 7) // 8 for r in prim)
    bmp_m = sum((int(r["m"]) + 7) // 8 for r in prim)
    b1, b2, b34, b5p = 10_893_816, 1_607_704, 881_274, 1_055_844
    assert b1 + b2 + b34 + b5p == sum_B
    a5_lo = sum_m - (b1 + 2 * b2 + 4 * b34)
    a5_hi = sum_m - (b1 + 2 * b2 + 3 * b34)
    save_lo = 4 * a5_lo - 16 * b5p
    save_hi = 4 * a5_hi - 16 * b5p
    print(
        f"  primary ({len(prim)} blks): n={sum_n} r={sum_r} ({sum_r / sum_n:.4f}) m={sum_m} B={sum_B} (B/r={sum_B / sum_r:.4f})"
    )
    print(
        f"  4m={4 * sum_m} B ({4 * sum_m / sum_n:.3f} B/row), 16r={16 * sum_r} B ({16 * sum_r / sum_n:.3f} B/row)"
    )
    print(
        f"  w>=5 gross saving=[{save_lo}, {save_hi}] B ({save_lo / (4 * sum_m) * 100:.2f}%..{save_hi / (4 * sum_m) * 100:.2f}%), bmp_n={bmp_n} B, bmp_m={bmp_m} B"
    )
    np_n = sum(int(r["n"]) for r in nonp)
    np_r = sum(int(r["r"]) for r in nonp)
    print(
        f"  non-primary ({len(nonp)} blks): n={np_n} r={np_r} ({np_r / np_n:.4f}), 16r/n={16 * np_r / np_n:.2f} B/row"
    )


if __name__ == "__main__":
    check_preflight_text_10t()
    check_r2_recalibration()
    check_a6b_digest()
    check_permutation_atlas()
