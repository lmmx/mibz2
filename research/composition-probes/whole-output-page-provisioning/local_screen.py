#!/usr/bin/env python3
"""Local VM engineering comparison of whole-output page provisioning and economical growth.

VM measurements are engineering diagnostics only (2 vCPU KVM); they never establish
physical i9 speedup verdicts. Measures shuffled paired rounds of complete API latency,
wall/consumed latency, user/system CPU time, minor/major page faults, VmHWM, VmPeak,
and live AnonHugePages on real corpora with full byte-hash verification on every run.
"""

from __future__ import annotations

import json
import math
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import coop_decoder  # noqa: E402


def run_child(
    ab_bin: Path,
    arm: str,
    threads: int,
    path: Path,
    hugetlb: bool,
    repeat4: bool,
    force_workers: int | None,
) -> dict:
    env = dict(os.environ)
    if hugetlb:
        env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
    else:
        env.pop("GLIBC_TUNABLES", None)
    if repeat4:
        env["WHOLE_REPEAT_4"] = "1"
    else:
        env.pop("WHOLE_REPEAT_4", None)
    if force_workers is not None:
        env["WHOLE_FORCE_WORKERS"] = str(force_workers)
    else:
        env.pop("WHOLE_FORCE_WORKERS", None)

    proc = subprocess.run(
        [str(ab_bin), "child", arm, str(threads), str(path)],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    rec = json.loads(proc.stdout.strip().splitlines()[-1])
    assert rec.get("err", "") == "", f"{arm} failed: {rec.get('err')}"
    return rec


def summarize_corpus(name: str, rows: list[dict], ref_label: str) -> dict:
    by_arm: dict[str, dict[int, dict]] = {}
    hashes = set()
    for r in rows:
        by_arm.setdefault(r["label"], {})[r["round"]] = r
        hashes.add(r["hash"])
    assert len(hashes) == 1, f"{name}: hash mismatch {hashes}"
    ref = by_arm[ref_label]

    print(f"\n=== {name} (n={len(ref)} paired rounds, ref={ref_label}, bytes={next(iter(ref.values()))['out']}) ===")
    print(
        f"{'arm':<20} {'api_ms':>7} {'wall_ms':>8} {'usr_ms':>7} {'sys_ms':>7} "
        f"{'minflt':>8} {'HWM_M':>6} {'PeakM':>7} {'HugeM':>6} "
        f"{'api_ratio [95% CI]':>24} {'wall_ratio [95% CI]':>24}"
    )
    summary = {}
    for label in sorted(by_arm.keys()):
        arm_map = by_arm[label]
        rounds = sorted(arm_map.keys())
        med = lambda k: statistics.median([arm_map[i][k] for i in rounds])
        api_ratios = [arm_map[i]["api_s"] / ref[i]["api_s"] for i in rounds]
        wall_ratios = [arm_map[i]["wall"] / ref[i]["wall"] for i in rounds]
        ag, alo, ahi = coop_decoder.geo_ci(api_ratios)
        wg, wlo, whi = coop_decoder.geo_ci(wall_ratios)
        print(
            f"{label:<20} {med('api_s')*1e3:7.1f} {med('wall')*1e3:8.1f} "
            f"{med('user_s')*1e3:7.1f} {med('sys_s')*1e3:7.1f} "
            f"{int(med('minflt')):8d} {med('vm_hwm_kib')/1024:6.1f} "
            f"{med('vm_peak_kib')/1024:7.1f} {med('anon_huge_kib')/1024:6.1f} "
            f"{ag:6.4f} [{alo:6.4f},{ahi:6.4f}] {wg:6.4f} [{wlo:6.4f},{whi:6.4f}]"
        )
        summary[label] = {
            "n": len(rounds),
            "median_api_ms": med("api_s") * 1e3,
            "median_wall_ms": med("wall") * 1e3,
            "median_user_ms": med("user_s") * 1e3,
            "median_sys_ms": med("sys_s") * 1e3,
            "median_minflt": med("minflt"),
            "median_rss_mib": med("rss_kb") / 1024.0,
            "median_vm_hwm_mib": med("vm_hwm_kib") / 1024.0,
            "median_vm_peak_mib": med("vm_peak_kib") / 1024.0,
            "median_anon_huge_mib": med("anon_huge_kib") / 1024.0,
            "api_ratio": [ag, alo, ahi],
            "wall_ratio": [wg, wlo, whi],
        }
    return summary


def main() -> None:
    ab_bin = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/wo-stage-target/release/examples/ab"
    out_dir = Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "data"
    out_dir.mkdir(parents=True, exist_ok=True)

    arms = [
        ("stock-plain", "mibz2-whole", False, None),
        ("stock-hugetlb", "mibz2-whole", True, None),
        ("stock-econ-hugetlb", "wo-stock-econ", True, None),
        ("pool-plain", "wo-pool", False, 2),
        ("pool-hugetlb", "wo-pool", True, 2),
        ("pool-econ-hugetlb", "wo-pool-econ", True, 2),
    ]

    corpora = [
        ("wikidata-x4", Path("/tmp/mibz2-corpora/wikidata.bz2"), True, 6),
        ("wikidata-x1", Path("/tmp/mibz2-corpora/wikidata.bz2"), False, 6),
        ("text-x8", ROOT / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2", False, 6),
        ("text", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", False, 6),
        ("random", ROOT / "research/pooled-division/corpora/random.bz2", False, 6),
    ]

    rng = random.Random(20261215)
    all_raw = []
    summaries = {}
    for cname, cpath, rep4, rounds in corpora:
        crows = []
        # One warmup round discarded
        for label, arm, hugetlb, fw in arms:
            run_child(ab_bin, arm, 2, cpath, hugetlb, rep4, fw)
        for r in range(rounds):
            order = list(arms)
            rng.shuffle(order)
            for label, arm, hugetlb, fw in order:
                rec = run_child(ab_bin, arm, 2, cpath, hugetlb, rep4, fw)
                rec["corpus_name"] = cname
                rec["round"] = r
                rec["label"] = label
                crows.append(rec)
                all_raw.append(rec)
        summaries[cname] = summarize_corpus(cname, crows, "stock-plain")

    (out_dir / "vm_screen_raw.jsonl").write_text(
        "\n".join(json.dumps(r) for r in all_raw) + "\n"
    )
    (out_dir / "vm_screen_summary.json").write_text(json.dumps(summaries, indent=2) + "\n")


if __name__ == "__main__":
    main()
