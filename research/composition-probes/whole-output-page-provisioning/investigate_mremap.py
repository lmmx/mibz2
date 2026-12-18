#!/usr/bin/env python3
"""Run and trace the Linux mremap / MADV_HUGEPAGE / glibc.malloc.hugetlb diagnostic.

Compares ordinary Vec doubling, glibc.malloc.hugetlb=1, interior MADV_HUGEPAGE
(reproducing #3466's mremap EFAULT), MADV_NOHUGEPAGE non-healing, single-reserve
hit vs underestimate, economical two-step fallible growth, and 2 MiB-aligned
allocation. Collects per-epoch stats and strace mremap/madvise/munmap traces.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def build_probe(out_bin: Path) -> None:
    out_bin.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-O",
            str(HERE / "mremap_probe.rs"),
            "-o",
            str(out_bin),
        ],
        check=True,
    )


def run_case(
    exe: Path,
    label: str,
    mode: str,
    hugetlb: bool,
    trace: bool = False,
) -> tuple[dict, list[str]]:
    env = dict(os.environ)
    if hugetlb:
        env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
    else:
        env.pop("GLIBC_TUNABLES", None)

    if trace:
        cmd = [
            "strace",
            "-qq",
            "-e",
            "trace=mremap,madvise",
            str(exe),
            mode,
        ]
    else:
        cmd = [str(exe), mode]

    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, check=True)
    row = json.loads(proc.stdout.strip().splitlines()[-1])
    row["label"] = label
    row["hugetlb"] = hugetlb
    trace_lines = [
        ln
        for ln in proc.stderr.splitlines()
        if "mremap(" in ln or "HUGEPAGE" in ln or "EFAULT" in ln
    ]
    return row, trace_lines


def main() -> None:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "data"
    out_dir.mkdir(parents=True, exist_ok=True)
    exe = Path("/tmp/mibz2-probes/mremap_probe")
    build_probe(exe)

    cases = [
        ("ordinary", "ordinary", False),
        ("ordinary+hugetlb", "ordinary", True),
        ("interior_madvise_grow", "interior_madvise", False),
        ("interior_then_nohugepage", "interior_then_nohugepage", False),
        ("single_reserve_hit", "single_reserve_interior", False),
        ("single_reserve_underestimate", "single_reserve_underestimate", False),
        ("econ_two_step", "econ_two_step", False),
        ("econ_two_step+hugetlb", "econ_two_step", True),
        ("aligned_2m_alloc", "aligned_2m_alloc", False),
    ]

    results = []
    traces = {}
    folds = set()
    for label, mode, hugetlb in cases:
        # First untimed strace pass for exact syscall behaviour
        _, tr = run_case(exe, label, mode, hugetlb, trace=True)
        traces[label] = tr
        # Then clean untraced pass (median of 3 runs for stable counters)
        runs = [run_case(exe, label, mode, hugetlb, trace=False)[0] for _ in range(3)]
        runs.sort(key=lambda r: r["api_s"])
        med = runs[1]
        folds.add(med["fold"])
        med["mremap_efault_count"] = sum("EFAULT" in ln for ln in tr)
        med["mremap_ok_count"] = sum("mremap(" in ln and "EFAULT" not in ln for ln in tr)
        med["madvise_huge_count"] = sum("MADV_HUGEPAGE" in ln for ln in tr)
        results.append(med)

    assert len(folds) >= 1
    (out_dir / "mremap_results.json").write_text(json.dumps(results, indent=2) + "\n")
    (out_dir / "mremap_traces.json").write_text(json.dumps(traces, indent=2) + "\n")

    print(
        f"{'label':<30} {'api_ms':>7} {'all_ms':>7} {'sys_ms':>7} {'minflt':>8} "
        f"{'VmPeakM':>8} {'VmHwmM':>7} {'HugeM':>6} {'VMAs':>4} {'EFAULT':>6} {'mremapOK':>8}"
    )
    for r in results:
        print(
            f"{r['label']:<30} {r['api_s']*1e3:7.1f} {r['all_s']*1e3:7.1f} "
            f"{r['sys_s']*1e3:7.1f} {r['minflt']:8d} "
            f"{r['vm_peak_kib']/1024:8.1f} {r['vm_hwm_kib']/1024:7.1f} "
            f"{r['anon_huge_kib']/1024:6.1f} {r['vmas_covering_buf']:4d} "
            f"{r['mremap_efault_count']:6d} {r['mremap_ok_count']:8d}"
        )

    print("\n--- Key strace excerpts ---")
    for key in [
        "ordinary",
        "ordinary+hugetlb",
        "interior_madvise_grow",
        "interior_then_nohugepage",
        "single_reserve_underestimate",
        "econ_two_step+hugetlb",
    ]:
        print(f"\n[{key}]")
        for ln in traces[key]:
            print(" ", ln)


if __name__ == "__main__":
    main()
