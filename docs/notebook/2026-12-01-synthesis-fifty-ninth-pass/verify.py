#!/usr/bin/env python3
"""Cold verification of the four v0.5.23 physical i9-10900K evidence bundles.

Reads the archived tarballs directly from pinned `origin/evidence` commits,
verifies every archive SHA-256 against its sidecar and expected digest, checks
row integrity (termination, errors, single output length and hash per corpus),
and emits deterministic station-balance and paired-comparison CSV ledgers.

Run with `--write` to regenerate `summary.csv` and `verification.txt`, or with
`--check` (default) to assert byte-identical reproduction against the tracked
files.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import math
import re
import statistics
import subprocess
import sys
import tarfile
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent

BUNDLES = [
    (
        "recalibrate-0523-r3",
        "9b1d9dc2d2042e2f6c4fe0015edbe8ba536cffc8",
        "recalibrate-0523-r3/run-20261130T232347Z.tar.gz",
        "recalibrate-0523-r3/run-20261130T232347Z.tar.gz.sha256",
        "9aab8b80838849043c43bddd4fbcc9fab746b1efacd6940575d0a6bab975b5f1",
    ),
    (
        "release-preflight",
        "3f8664f91f95fc5d359ff3fce7f4b89cfcbf0b64",
        "release-preflight/20261201T002940Z.tar.gz",
        "release-preflight/20261201T002940Z.tar.gz.sha256",
        "e3f5abab9eafe1cb4e24b7d3af57d66ea9514727068abf0f3307a2d27483ce7b",
    ),
    (
        "release-scaling",
        "395151e93011c659de75c48bec731df062ebf059",
        "release-scaling/run-20261201T101756Z.tar.gz",
        "release-scaling/run-20261201T101756Z.tar.gz.sha256",
        "2205be53c6896081f97118a5b26848c2128c1c27dc63d5e361443703dddd4509",
    ),
    (
        "crossover",
        "716821bef978e81ffb56cf96beae63297eb7b844",
        "crossover/run-20261201T102859Z.tar.gz",
        "crossover/run-20261201T102859Z.tar.gz.sha256",
        "c83f3fe58c169f3c457414c526b9949f552aaa517e247b31adf973411ab99d52",
    ),
]

# Two-sided 95% t critical values for df = 1..15 (exact to 4 decimal places).
T_CRIT_95 = {
    1: 12.7062,
    2: 4.3027,
    3: 3.1824,
    4: 2.7764,
    5: 2.5706,
    6: 2.4469,
    7: 2.3646,
    8: 2.3060,
    9: 2.2622,
    10: 2.2281,
    11: 2.2010,
    12: 2.1788,
    13: 2.1604,
    14: 2.1448,
    15: 2.1314,
}


def git_show(rev: str, path: str) -> bytes:
    """Read raw blob bytes at `rev:path` from git."""
    return subprocess.check_output(["git", "show", f"{rev}:{path}"])


def parse_thread_cpu(raw: str | None) -> dict[str, float]:
    """Parse space-separated `name=seconds` procfs thread CPU totals into milliseconds."""
    out: dict[str, float] = {}
    if not raw:
        return out
    for tok in raw.split():
        if "=" in tok:
            name, val = tok.split("=", 1)
            out[name] = float(val) * 1000.0
    return out


def paired_gm_ci95(ratios: list[float]) -> tuple[float, float, float]:
    """Return geometric mean and two-sided 95% t-interval of paired positive ratios."""
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mean = sum(logs) / n
    if n < 2:
        val = math.exp(mean)
        return val, val, val
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t_val = T_CRIT_95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t_val * se), math.exp(mean + t_val * se)


def load_verified_bundles() -> tuple[dict[str, bytes], list[str]]:
    """Load all four archived tarballs and assert exact SHA-256 matches."""
    blobs: dict[str, bytes] = {}
    log: list[str] = []
    for name, rev, tar_path, sha_path, expected_sha in BUNDLES:
        blob = git_show(rev, tar_path)
        sidecar = git_show(rev, sha_path).decode().strip().split()[0]
        got = hashlib.sha256(blob).hexdigest()
        if got != sidecar:
            raise RuntimeError(f"{name}: sha256 mismatch vs sidecar ({got} != {sidecar})")
        if got != expected_sha:
            raise RuntimeError(f"{name}: sha256 mismatch vs pinned ({got} != {expected_sha})")
        blobs[name] = blob
        log.append(f"sha256_ok {name} {rev[:10]} {got}")
    return blobs, log


def load_jsonl(blob: bytes, member: str) -> list[dict]:
    """Extract and parse a JSONL member from an in-memory `.tar.gz` archive."""
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tf:
        raw = tf.extractfile(member)
        if raw is None:
            raise RuntimeError(f"missing member {member}")
        return [json.loads(line) for line in raw.read().decode().splitlines() if line.strip()]


def verify_rows(label: str, rows: list[dict], log: list[str]) -> None:
    """Assert clean termination, zero errors, and a single hash per corpus."""
    bad_term = [r for r in rows if r.get("termination") != "success" or r.get("err")]
    if bad_term:
        raise RuntimeError(f"{label}: {len(bad_term)} non-success rows")
    hashes: dict[str, set[tuple[int, str]]] = defaultdict(set)
    for r in rows:
        hashes[r["corpus"]].add((r["out"], str(r.get("sha256") or r.get("hash"))))
    bad_hash = {c: len(v) for c, v in hashes.items() if len(v) != 1}
    if bad_hash:
        raise RuntimeError(f"{label}: inconsistent corpus hashes {bad_hash}")
    log.append(f"rows_ok {label} n={len(rows)} corpora={len(hashes)} errs=0")


def pin_label(cpus: object) -> str:
    """Format a CPU affinity specification as a compact range label."""
    s = str(cpus)
    if s == "all":
        return "all"
    parts = s.split(",")
    return f"{parts[0]}..{parts[-1]}" if len(parts) > 1 else s


def summarize_station(dataset: str, rows: list[dict]) -> list[dict[str, str]]:
    """Aggregate median wall, CPU, scanner S, worker W/k, overhead, and RSS by cell."""
    groups: dict[tuple[str, str, int, str, int], list[dict]] = defaultdict(list)
    for r in rows:
        arm = r["arm"]
        if "ab-base" in arm:
            arm = "v0.5.22-base"
        elif "build-v0.5.22" in arm:
            arm = "v0.5.22"
        groups[(r["corpus"], arm, int(r["threads"]), pin_label(r["cpus"]), int(r["out"]))].append(r)

    out_rows: list[dict[str, str]] = []
    for corpus, arm, threads, pin, out_bytes in sorted(groups):
        rs = groups[(corpus, arm, threads, pin, out_bytes)]
        walls = [r["wall"] * 1000.0 for r in rs]
        cpus_ms = [r["cpu"] * 1000.0 for r in rs]
        rss_mib = [r["rss_kb"] / 1024.0 for r in rs]
        s_vals, w_vals, k_vals, wk_vals = [], [], [], []
        for r in rs:
            tc = parse_thread_cpu(r.get("thread_cpu"))
            obs = (r.get("observed_threads") or "").split()
            obs_k = sum(1 for name in obs if re.fullmatch(r"mibz2-\d+", name))
            if obs_k > 0:
                wkrs = [v for name, v in tc.items() if re.fullmatch(r"mibz2-\d+", name)]
                s_vals.append(tc.get("mibz2-scan", 0.0))
                w_vals.append(sum(wkrs))
                k_vals.append(obs_k)
                wk_vals.append(sum(wkrs) / obs_k)
        med_wall = statistics.median(walls)
        med_cpu = statistics.median(cpus_ms)
        med_rss = statistics.median(rss_mib)
        if s_vals:
            med_s = statistics.median(s_vals)
            med_w = statistics.median(w_vals)
            med_k = statistics.median(k_vals)
            med_wk = statistics.median(wk_vals)
            diff = med_wk - med_s
            kstar = med_w / med_s if med_s > 0 else 0.0
            ovh = med_wall - max(med_s, med_wk)
            out_rows.append(
                {
                    "dataset": dataset,
                    "corpus": corpus,
                    "arm": arm,
                    "threads": str(threads),
                    "cpus": pin,
                    "n": str(len(rs)),
                    "out_mib": f"{out_bytes / (1024 * 1024):.1f}",
                    "wall_ms": f"{med_wall:.2f}",
                    "cpu_ms": f"{med_cpu:.2f}",
                    "s_ms": f"{med_s:.1f}",
                    "w_ms": f"{med_w:.1f}",
                    "k": f"{med_k:.0f}",
                    "w_per_k_ms": f"{med_wk:.2f}",
                    "w_per_k_minus_s_ms": f"{diff:+.2f}",
                    "kstar": f"{kstar:.2f}",
                    "ovh_ms": f"{ovh:+.2f}",
                    "rss_mib": f"{med_rss:.2f}",
                }
            )
        else:
            out_rows.append(
                {
                    "dataset": dataset,
                    "corpus": corpus,
                    "arm": arm,
                    "threads": str(threads),
                    "cpus": pin,
                    "n": str(len(rs)),
                    "out_mib": f"{out_bytes / (1024 * 1024):.1f}",
                    "wall_ms": f"{med_wall:.2f}",
                    "cpu_ms": f"{med_cpu:.2f}",
                    "s_ms": "",
                    "w_ms": "",
                    "k": "0",
                    "w_per_k_ms": "",
                    "w_per_k_minus_s_ms": "",
                    "kstar": "",
                    "ovh_ms": "",
                    "rss_mib": f"{med_rss:.2f}",
                }
            )
    return out_rows


def paired_report(
    p_recal: list[dict],
    pref: list[dict],
    scal: list[dict],
) -> list[str]:
    """Compute paired wall, CPU, and RSS ratios across preflight, recalibration, and scaling."""
    lines: list[str] = []

    lines.append("# Paired release-preflight (3f8664f9): v0.5.23 / v0.5.22 on wikidata & text")
    by_cell: dict[tuple[str, int, str], dict[str, dict[int, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for r in pref:
        if r["corpus"] not in ("wikidata", "text"):
            continue
        arm = "base" if "ab-base" in r["arm"] else "cand"
        by_cell[(r["corpus"], int(r["threads"]), pin_label(r["cpus"]))][arm][int(r["round"])] = r
    for key in sorted(by_cell):
        base = by_cell[key]["base"]
        cand = by_cell[key]["cand"]
        rounds = sorted(set(base) & set(cand))
        wg, wlo, whi = paired_gm_ci95([cand[i]["wall"] / base[i]["wall"] for i in rounds])
        cg, clo, chi = paired_gm_ci95([cand[i]["cpu"] / base[i]["cpu"] for i in rounds])
        rg, _, _ = paired_gm_ci95([cand[i]["rss_kb"] / base[i]["rss_kb"] for i in rounds])
        lines.append(
            f"preflight {key[0]:8s} T={key[1]:2d} ({key[2]:4s}) n={len(rounds)}: "
            f"wall={wg:.4f}[{wlo:.4f},{whi:.4f}] cpu={cg:.4f}[{clo:.4f},{chi:.4f}] rss={rg:.4f}"
        )

    lines.append("# Paired recalibrate-0523-r3 pinned findings (9b1d9dc2)")
    pairs = [
        ("pinned-10T occ-8-32 vs occ-7-28", 10, "mibz2-occ-8-32", "mibz2-occ-7-28"),
        ("pinned-4T occ-3-12 vs oce-3-12", 4, "mibz2-occ-3-12", "mibz2-oce-3-12"),
    ]
    idx: dict[tuple[str, int, str, int], dict] = {}
    for r in p_recal:
        idx[(r["corpus"], int(r["threads"]), r["arm"], int(r["round"]))] = r
    for label, th, cand_arm, ref_arm in pairs:
        for corpus in ("wikidata-x4", "text", "random"):
            rounds = [
                rd
                for rd in range(12)
                if (corpus, th, cand_arm, rd) in idx and (corpus, th, ref_arm, rd) in idx
            ]
            wg, wlo, whi = paired_gm_ci95(
                [
                    idx[(corpus, th, cand_arm, rd)]["wall"] / idx[(corpus, th, ref_arm, rd)]["wall"]
                    for rd in rounds
                ]
            )
            cg, clo, chi = paired_gm_ci95(
                [
                    idx[(corpus, th, cand_arm, rd)]["cpu"] / idx[(corpus, th, ref_arm, rd)]["cpu"]
                    for rd in rounds
                ]
            )
            c_rss = statistics.median(
                idx[(corpus, th, cand_arm, rd)]["rss_kb"] / 1024.0 for rd in rounds
            )
            r_rss = statistics.median(
                idx[(corpus, th, ref_arm, rd)]["rss_kb"] / 1024.0 for rd in rounds
            )
            lines.append(
                f"recal {label} {corpus:11s} n={len(rounds)}: "
                f"wall={wg:.4f}[{wlo:.4f},{whi:.4f}] cpu={cg:.4f}[{clo:.4f},{chi:.4f}] "
                f"rss_med_ratio={c_rss / r_rss:.4f}"
            )

    lines.append("# Paired release-scaling (395151e9): v0.5.23 / v0.5.22 on wikidata")
    s_cell: dict[tuple[int, str], dict[str, dict[int, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for r in scal:
        if r["arm"] == "lbzip2":
            continue
        arm = "base" if "build-v0.5.22" in r["arm"] else "cand"
        s_cell[(int(r["threads"]), pin_label(r["cpus"]))][arm][int(r["round"])] = r
    for key in sorted(s_cell):
        base = s_cell[key]["base"]
        cand = s_cell[key]["cand"]
        rounds = sorted(set(base) & set(cand))
        wg, wlo, whi = paired_gm_ci95([cand[i]["wall"] / base[i]["wall"] for i in rounds])
        cg, clo, chi = paired_gm_ci95([cand[i]["cpu"] / base[i]["cpu"] for i in rounds])
        lines.append(
            f"scaling wikidata T={key[0]:2d} ({key[1]:4s}) n={len(rounds)}: "
            f"wall={wg:.4f}[{wlo:.4f},{whi:.4f}] cpu={cg:.4f}[{clo:.4f},{chi:.4f}]"
        )

    return lines


def build_artifacts() -> tuple[str, str]:
    """Verify all four bundles and generate deterministic CSV and verification outputs."""
    blobs, log = load_verified_bundles()
    p_recal = load_jsonl(blobs["recalibrate-0523-r3"], "run-20261130T232347Z/pinned.jsonl")
    u_recal = load_jsonl(blobs["recalibrate-0523-r3"], "run-20261130T232347Z/unpinned.jsonl")
    pref = load_jsonl(blobs["release-preflight"], "20261201T002940Z/runs.jsonl")
    scal = load_jsonl(blobs["release-scaling"], "run-20261201T101756Z/runs.jsonl")
    cross = load_jsonl(blobs["crossover"], "run-20261201T102859Z/runs.jsonl")

    verify_rows("recal-pinned", p_recal, log)
    verify_rows("recal-unpinned", u_recal, log)
    verify_rows("release-preflight", pref, log)
    verify_rows("release-scaling", scal, log)
    verify_rows("crossover", cross, log)

    csv_rows: list[dict[str, str]] = []
    csv_rows.extend(summarize_station("recal-pinned", p_recal))
    csv_rows.extend(summarize_station("recal-unpinned", u_recal))
    csv_rows.extend(summarize_station("release-preflight", pref))
    csv_rows.extend(summarize_station("release-scaling", scal))
    csv_rows.extend(summarize_station("crossover", cross))

    fieldnames = [
        "dataset",
        "corpus",
        "arm",
        "threads",
        "cpus",
        "n",
        "out_mib",
        "wall_ms",
        "cpu_ms",
        "s_ms",
        "w_ms",
        "k",
        "w_per_k_ms",
        "w_per_k_minus_s_ms",
        "kstar",
        "ovh_ms",
        "rss_mib",
    ]
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=fieldnames, lineterminator="\n")
    writer.writeheader()
    writer.writerows(csv_rows)
    csv_text = buf.getvalue()
    csv_sha = hashlib.sha256(csv_text.encode()).hexdigest()

    ver_lines = [
        *log,
        f"total_rows {len(p_recal) + len(u_recal) + len(pref) + len(scal) + len(cross)}",
        f"summary_csv_rows {len(csv_rows)}",
        f"summary_csv_sha256 {csv_sha}",
        *paired_report(p_recal, pref, scal),
    ]
    return csv_text, "\n".join(ver_lines) + "\n"


def main() -> int:
    """CLI entry point supporting `--write` and `--check`."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--write", action="store_true", help="Write summary.csv and verification.txt"
    )
    parser.add_argument("--check", action="store_true", help="Assert tracked outputs match")
    args = parser.parse_args()

    csv_text, ver_text = build_artifacts()
    csv_path = HERE / "summary.csv"
    ver_path = HERE / "verification.txt"

    if args.write:
        csv_path.write_text(csv_text, encoding="utf-8")
        ver_path.write_text(ver_text, encoding="utf-8")
        print(f"wrote {csv_path.name} and {ver_path.name}")
        return 0

    for path, expected in ((csv_path, csv_text), (ver_path, ver_text)):
        if not path.exists():
            print(f"MISSING: {path}", file=sys.stderr)
            return 1
        actual = path.read_text(encoding="utf-8")
        if actual != expected:
            print(f"MISMATCH: {path}", file=sys.stderr)
            return 1
    print("OK: all four evidence digests, 3184 rows, summary.csv, and verification.txt verified")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
