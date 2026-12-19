#!/usr/bin/env python3
"""Focused 7-round dual-build paired confirmation of B1_worker_mpw_16m vs B0_direct."""

from __future__ import annotations

import json
import random
import statistics
from pathlib import Path
from run_screen import DATA, invoke, paired_ratio_ci


def main() -> None:
    DATA.mkdir(parents=True, exist_ok=True)
    exe_default = Path("/tmp/wop-target-default/release/examples/wop_probe")
    exe_jcc32 = Path("/tmp/wop-target-jcc32/release/examples/wop_probe")
    cdir = Path("/tmp/wop-corpora")
    corpora = {
        "wikidata-x4": cdir / "wikidata-x4.bz2",
        "text-x8": cdir / "text-x8.bz2",
        "random": cdir / "random.bz2",
    }
    rounds = 7
    rng = random.Random(2026121802)
    raw = []
    expected: dict[str, tuple[int, str]] = {}

    for bname, exe in (("default", exe_default), ("jcc32", exe_jcc32)):
        for regime, cname, w in (
            ("W4", "wikidata-x4", 4),
            ("W2", "wikidata-x4", 2),
            ("W4", "text-x8", 4),
            ("W4", "random", 4),
        ):
            for r in range(rounds):
                arms = ["B0_direct", "B1_worker_mpw_16m"]
                rng.shuffle(arms)
                for arm in arms:
                    rc, rows, err = invoke(exe, arm, cname, corpora[cname], w, 0, 1)
                    assert rc == 0 and len(rows) == 1, f"failed {bname} {regime} {cname} {arm}: {err}"
                    row = rows[0]
                    key = (row["out_len"], row["out_hash"])
                    if cname not in expected:
                        expected[cname] = key
                    else:
                        assert expected[cname] == key, f"hash mismatch {cname} {arm}"
                    row["build"] = bname
                    row["regime"] = regime
                    row["round"] = r
                    raw.append(row)

    (DATA / "b1_confirm_raw.jsonl").write_text("\n".join(json.dumps(x) for x in raw) + "\n")

    summary = {}
    for bname in ("default", "jcc32"):
        for regime, cname in (
            ("W4", "wikidata-x4"),
            ("W2", "wikidata-x4"),
            ("W4", "text-x8"),
            ("W4", "random"),
        ):
            key = f"{bname}/{regime}/{cname}"
            b0 = [x for x in raw if x["build"] == bname and x["regime"] == regime and x["corpus"] == cname and x["arm"] == "B0_direct"]
            b1 = [x for x in raw if x["build"] == bname and x["regime"] == regime and x["corpus"] == cname and x["arm"] == "B1_worker_mpw_16m"]
            b0.sort(key=lambda x: x["round"])
            b1.sort(key=lambda x: x["round"])
            rec = {
                "b0_api_ms_med": round(statistics.median(x["api_s"] * 1000 for x in b0), 2),
                "b1_api_ms_med": round(statistics.median(x["api_s"] * 1000 for x in b1), 2),
                "b0_sys_ms_med": round(statistics.median(x["sys_s"] * 1000 for x in b0), 1),
                "b1_sys_ms_med": round(statistics.median(x["sys_s"] * 1000 for x in b1), 1),
                "b0_user_ms_med": round(statistics.median(x["user_s"] * 1000 for x in b0), 1),
                "b1_user_ms_med": round(statistics.median(x["user_s"] * 1000 for x in b1), 1),
                "b0_hwm_mib_med": round(statistics.median(x["vm_hwm_kib"] / 1024 for x in b0), 1),
                "b1_hwm_mib_med": round(statistics.median(x["vm_hwm_kib"] / 1024 for x in b1), 1),
                "api_ratio": paired_ratio_ci([x["api_s"] for x in b1], [x["api_s"] for x in b0]),
                "wall_ratio": paired_ratio_ci([x["wall_s"] for x in b1], [x["wall_s"] for x in b0]),
                "cpu_ratio": paired_ratio_ci([x["cpu_s"] for x in b1], [x["cpu_s"] for x in b0]),
                "sys_ratio": paired_ratio_ci([x["sys_s"] for x in b1], [x["sys_s"] for x in b0]),
            }
            summary[key] = rec
            ar = rec["api_ratio"]
            cr = rec["cpu_ratio"]
            sr = rec["sys_ratio"]
            print(
                f"{key:<24} B0={rec['b0_api_ms_med']:7.2f} B1={rec['b1_api_ms_med']:7.2f} ms | "
                f"API {ar['gmean']:.4f} [{ar['ci_lo']:.4f},{ar['ci_hi']:.4f}] ({ar['wins']}/{ar['n']}) | "
                f"CPU {cr['gmean']:.4f} [{cr['ci_lo']:.4f},{cr['ci_hi']:.4f}] | "
                f"SYS {sr['gmean']:.4f} ({rec['b0_sys_ms_med']:.0f}->{rec['b1_sys_ms_med']:.0f}ms) | "
                f"HWM {rec['b0_hwm_mib_med']}->{rec['b1_hwm_mib_med']}",
                flush=True,
            )

    (DATA / "b1_confirm_summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
