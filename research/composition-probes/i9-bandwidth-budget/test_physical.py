"""Scorer tests for the i9 bandwidth calibration (synthetic rows; no measurement)."""

import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

RATE = {
    "read": 32.0,
    "write": 16.0,
    "ntwrite": 28.0,
    "copy": 20.0,
    "ntcopy": 30.0,
    "memcpy": 22.0,
    "chase1": 0.8,
    "chase4": 3.0,
    "chase16": 10.0,
    "chase32": 14.0,
}


def grid(jitter=lambda rnd, k, t: 1.0, drop=None, extra=None):
    rows = []
    for rnd in range(ph.ROUNDS):
        for k in ph.KERNELS:
            for t in ph.THREADS:
                if drop == (rnd, k, t):
                    continue
                gb = RATE[k] * min(t, 4) / 4 * jitter(rnd, k, t)
                rows.append(
                    {
                        "round": rnd,
                        "kernel": k,
                        "threads": t,
                        "logical_bytes": 4 << 30,
                        "seconds": (4 << 30) / (gb * 1e9),
                    }
                )
    if extra:
        rows.append(extra)
    return rows


def test_complete_grid_is_valid_and_reads_rates():
    res, lines = ph.score(grid())
    assert res["valid"], res["problems"]
    assert math.isclose(res["read_gbps_10t"], 32.0)
    assert math.isclose(res["nt_gain"]["ratio"], 28.0 / 16.0)
    assert res["q2_nt_lever"]
    assert math.isclose(res["random_ratio"]["ratio"], 14.0 / 32.0)
    assert math.isclose(res["output_floor_ms"]["write"], ph.DECODED_BYTES / 16e9 * 1e3)
    assert math.isclose(res["output_floor_ms"]["copy"], 2 * ph.DECODED_BYTES / 20e9 * 1e3)
    assert not res["q1_read_fits_current_traffic"]  # 32 GB/s x 83.88 ms = 2.68 GB < 3.0
    assert lines[1] == "verdict: VALID"


def test_missing_and_duplicate_cells_are_invalid():
    res, _ = ph.score(grid(drop=(3, "ntcopy", 10)))
    assert not res["valid"] and any("missing" in p for p in res["problems"])
    dup = {"round": 0, "kernel": "read", "threads": 1, "logical_bytes": 1, "seconds": 1.0}
    res, _ = ph.score(grid(extra=dup))
    assert not res["valid"] and any("duplicate" in p for p in res["problems"])


def test_cell_outside_grid_is_invalid():
    res, _ = ph.score(
        grid(extra={"round": 0, "kernel": "read", "threads": 3, "logical_bytes": 1, "seconds": 1.0})
    )
    assert not res["valid"]


def test_spread_at_judged_threads_voids_but_elsewhere_does_not():
    res, _ = ph.score(
        grid(jitter=lambda r, k, t: 1.5 if (r == 2 and k == "write" and t == 20) else 1.0)
    )
    assert res["valid"]
    res, _ = ph.score(
        grid(jitter=lambda r, k, t: 1.5 if (r == 2 and k == "write" and t == 10) else 1.0)
    )
    assert not res["valid"] and res["void_cells"] == ["write@10 spread 1.500"]


def test_selftest_failure_is_invalid():
    res, lines = ph.score(grid(), selftest_ok=False)
    assert not res["valid"] and lines[1] == "verdict: INVALID"


def test_paired_interval_is_symmetric_in_log_space():
    res, _ = ph.score(grid(jitter=lambda r, k, t: 1.0 + 0.02 * (r % 3) if k == "ntwrite" else 1.0))
    x = res["nt_gain"]
    assert x["lo"] < x["ratio"] < x["hi"]
    assert math.isclose(
        math.log(x["ratio"]) - math.log(x["lo"]), math.log(x["hi"]) - math.log(x["ratio"])
    )


def test_findings_rows_have_five_columns():
    res, _ = ph.score(grid())
    assert all(len(r) == 5 for r in ph.findings_rows(res))


def test_a_cell_above_the_dram_peak_is_invalid():
    """Amendment 1: a read that never reaches DRAM (an elided pass) cannot score as VALID."""
    res, _ = ph.score(grid(jitter=lambda r, k, t: 10.0 if k == "read" and t == 1 else 1.0))
    assert not res["valid"]
    assert any("above the DRAM peak" in p for p in res["problems"])
