#!/usr/bin/env python3
"""Constrained-allocation (RLIMIT_AS) verification suite for whole-output page provisioning.

Reproduces the #3294 review 6323285680 and #3430 pressure cases (80 MiB outputs under
680 MiB RLIMIT_AS across 1 MiB BZh9, 1 MiB BZh1, and 64 KiB BZh9 streams) plus real
corpora (random, text, text-x8, wikidata) under tight RLIMIT_AS. Verifies exact output
hashes and records VmPeak, VmHWM, AnonHugePages, minflt, and sys_s for every arm.
"""

from __future__ import annotations

import bz2
import json
import os
import resource
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def make_pressure_fixtures(work: Path) -> dict[str, tuple[Path, int]]:
    work.mkdir(parents=True, exist_ok=True)
    # 1 MiB semi-structured payload repeated to 80 MiB total output
    unit_1m = (b"wikidata entity Q1234567890 label description alias 2026-12-15\n" * 17000)[: (1 << 20)]
    c_9_1m = bz2.compress(unit_1m, compresslevel=9)
    c_1_1m = bz2.compress(unit_1m, compresslevel=1)
    unit_64k = unit_1m[: (64 << 10)]
    c_9_64k = bz2.compress(unit_64k, compresslevel=9)

    f_9_1m = work / "bzh9-1m-80m.bz2"
    f_1_1m = work / "bzh1-1m-80m.bz2"
    f_9_64k = work / "bzh9-64k-80m.bz2"
    if not f_9_1m.exists():
        f_9_1m.write_bytes(c_9_1m * 80)
    if not f_1_1m.exists():
        f_1_1m.write_bytes(c_1_1m * 80)
    if not f_9_64k.exists():
        f_9_64k.write_bytes(c_9_64k * 1280)

    fixtures = {
        "bzh9-1m-80m": (f_9_1m, 680 << 20),
        "bzh1-1m-80m": (f_1_1m, 680 << 20),
        "bzh9-64k-80m": (f_9_64k, 680 << 20),
        "random": (ROOT / "research/pooled-division/corpora/random.bz2", 256 << 20),
        "text": (ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 256 << 20),
        "text-x8": (ROOT / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2", 384 << 20),
    }
    wiki = Path("/tmp/mibz2-corpora/wikidata.bz2")
    if wiki.exists():
        fixtures["wikidata-x1"] = (wiki, 680 << 20)
    return fixtures


def run_under_rlimit(
    ab_bin: Path,
    arm: str,
    threads: int,
    path: Path,
    rlimit_as: int,
    hugetlb: bool,
    force_workers: int | None,
) -> dict:
    env = dict(os.environ)
    if hugetlb:
        env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
    else:
        env.pop("GLIBC_TUNABLES", None)
    if force_workers is not None:
        env["WHOLE_FORCE_WORKERS"] = str(force_workers)
    else:
        env.pop("WHOLE_FORCE_WORKERS", None)
    env.pop("WHOLE_REPEAT_4", None)

    def set_lim() -> None:
        resource.setrlimit(resource.RLIMIT_AS, (rlimit_as, rlimit_as))

    proc = subprocess.run(
        [str(ab_bin), "child", arm, str(threads), str(path)],
        env=env,
        capture_output=True,
        text=True,
        preexec_fn=set_lim,
    )
    if proc.returncode != 0:
        return {
            "ok": False,
            "rc": proc.returncode,
            "stderr": proc.stderr.strip()[-200:],
        }
    rec = json.loads(proc.stdout.strip().splitlines()[-1])
    rec["ok"] = rec.get("err", "") == ""
    rec["rc"] = proc.returncode
    return rec


def main() -> None:
    ab_bin = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/wo-stage-target/release/examples/ab"
    out_path = Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "data/rlimit_results.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)

    fixtures = make_pressure_fixtures(Path("/tmp/mibz2-corpora/pressure"))
    arms = [
        ("stock-plain", "mibz2-whole", False, None),
        ("stock-hugetlb", "mibz2-whole", True, None),
        ("stock-econ-plain", "wo-stock-econ", False, None),
        ("stock-econ-hugetlb", "wo-stock-econ", True, None),
        ("pool-plain", "wo-pool", False, 2),
        ("pool-hugetlb", "wo-pool", True, 2),
        ("pool-econ-plain", "wo-pool-econ", False, 2),
        ("pool-econ-hugetlb", "wo-pool-econ", True, 2),
    ]

    all_rows = []
    print(
        f"{'fixture':<14} {'limM':>4} {'arm':<20} {'ok':>4} {'api_ms':>7} "
        f"{'sys_ms':>7} {'minflt':>7} {'VmPeakM':>8} {'VmHwmM':>7} {'HugeM':>6} {'pool':>5}"
    )
    for fname, (fpath, lim) in fixtures.items():
        ref_hash = None
        for label, arm, hugetlb, fw in arms:
            r = run_under_rlimit(ab_bin, arm, 2, fpath, lim, hugetlb, fw)
            r["fixture"] = fname
            r["limit_mib"] = lim // (1 << 20)
            r["label"] = label
            if r["ok"]:
                if ref_hash is None:
                    ref_hash = r["hash"]
                else:
                    assert r["hash"] == ref_hash, f"hash mismatch on {fname} {label}"
                print(
                    f"{fname:<14} {lim>>20:4d} {label:<20} {'PASS':>4} "
                    f"{r.get('api_s', 0)*1e3:7.1f} {r.get('sys_s', 0)*1e3:7.1f} "
                    f"{r.get('minflt', 0):7d} {r.get('vm_peak_kib', 0)/1024:8.1f} "
                    f"{r.get('vm_hwm_kib', 0)/1024:7.1f} {r.get('anon_huge_kib', 0)/1024:6.1f} "
                    f"{str(r.get('used_pool')):>5}"
                )
            else:
                print(
                    f"{fname:<14} {lim>>20:4d} {label:<20} {'FAIL':>4} rc={r['rc']} {r.get('stderr', '')}"
                )
            all_rows.append(r)

    out_path.write_text(json.dumps(all_rows, indent=2) + "\n")
    failures = [r for r in all_rows if not r["ok"]]
    print(f"\nTotal cases: {len(all_rows)}, failures: {len(failures)}")
    if failures:
        sys.exit(1)


if __name__ == "__main__":
    main()
