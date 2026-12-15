"""Deterministic balanced randomized runner for action-collective-regen-tour.

Captures microsecond `os.wait4` process CPU, timed-pass ticks, wall ms, VmHWM RSS,
minflt, per-thread schedstat, and exactness receipts.
"""

import hashlib
import json
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = ROOT / "target" / "acrt"
BIN = DATA / "bin"
RES = HERE / "results"

BZ2 = DATA / "wikidata.bz2"
RAW = DATA / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"

ALL_ARMS = ["S", "C", "FT_Ref", "SLF_Pool", "SLF_Action", "SLF_Col4", "SLF_Regen", "NSD_Action"]
OVERLAY_ARMS = [a for a in ALL_ARMS if a != "S"]
MULTI_ROUTES = [
    "seq",
    "bz_w1",
    "bz_w2",
    "bz_w3",
    "bz_w8",
    "bz_w8_s16",
    "pool_w1",
    "pool_w2",
    "pool_w3",
    "pool_w8",
]


def bin_for(arm: str, diag: bool = False) -> str:
    """Run bin_for."""
    if diag:
        return "diag"
    return "S" if arm == "S" else "overlay"


def sha256_file(p: Path) -> str:
    """Run sha256_file."""
    h = hashlib.sha256()
    with p.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def parse_kv(line: str) -> dict[str, str]:
    """Run parse_kv."""
    out = {}
    for tok in line.strip().split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            out[k] = v
    return out


def run_driver(
    bin_name: str, arm: str, route: str, copies: int = 4, verify: Path | None = None
) -> dict[str, str]:
    """Run run_driver."""
    cmd = [str(BIN / bin_name), arm, route, str(BZ2), str(copies)]
    if verify is not None:
        cmd.append(str(verify))
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(p.pid, 0)
    stdout = p.stdout.read() if p.stdout else ""
    stderr = p.stderr.read() if p.stderr else ""
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(
            f"Command failed ({status}): {cmd}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
        )
    line = stdout.strip().splitlines()[-1]
    kv = parse_kv(line)
    kv["proc_cpu_ms"] = f"{(ru.ru_utime + ru.ru_stime) * 1000.0:.3f}"
    kv["ru_utime_ms"] = f"{ru.ru_utime * 1000.0:.3f}"
    kv["ru_stime_ms"] = f"{ru.ru_stime * 1000.0:.3f}"
    kv["ru_maxrss_kib"] = str(ru.ru_maxrss)
    return kv


def cmd_exact() -> None:
    """Run cmd_exact."""
    RES.mkdir(parents=True, exist_ok=True)
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, "wikidata.raw SHA mismatch"

    edge_out = subprocess.check_output([str(BIN / "test_edge")], text=True).strip()
    print(edge_out, flush=True)

    verify_rows = []
    for arm in ALL_ARMS:
        for route in ("seq", "bz_w2", "pool_w2"):
            kv = run_driver(bin_for(arm), arm, route, copies=4, verify=RAW)
            assert kv["sum"] == "2207528678264994632", f"bad fold on {arm} {route}"
            if arm not in ("S", "C"):
                assert kv["calls"] == "932", (
                    f"expected 932 Open calls on {arm} {route}, got {kv['calls']}"
                )
                assert kv["tours"] == "932", (
                    f"expected 932 tours on {arm} {route}, got {kv['tours']}"
                )
                assert kv["visits"] == "106270324", f"bad visits on {arm} {route}: {kv['visits']}"
                assert kv["fallbacks"] == "0", f"unexpected fallback on {arm} {route}"
                assert kv["flat_ovf"] == "0", f"unexpected flat overflow on {arm} {route}"
            verify_rows.append(kv)
            print(
                f"VERIFY OK arm={arm:10s} route={route:7s} calls={kv['calls']} tours={kv['tours']} "
                f"tour_kib={int(kv['peak_tour_b']) / 1024:.1f} spell_used_kib={int(kv['peak_spell_used']) / 1024:.1f} "
                f"tm_cap_kib={int(kv['peak_tm_cap']) / 1024:.1f} hwm_kib={kv['hwm_kib']}",
                flush=True,
            )

    (RES / "exact.json").write_text(
        json.dumps(
            {
                "bz2_sha256": BZ2_SHA,
                "raw_sha256": RAW_SHA,
                "edge": edge_out.splitlines(),
                "wikidata_x4_verified": len(verify_rows),
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    cols = list(verify_rows[0].keys())
    with (RES / "verify_wikidata_x4.tsv").open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in verify_rows:
            f.write("\t".join(r[c] for c in cols) + "\n")
    print(
        f"ALL EXACTNESS GATES PASSED (edge suite + {len(verify_rows)} x4 byte-exact decodes).",
        flush=True,
    )


def write_tsv(path: Path, rows: list[dict[str, str]], lead_cols: list[str] | None = None) -> None:
    """Run write_tsv."""
    if not rows:
        return
    lead = lead_cols or []
    cols = lead + [c for c in rows[0].keys() if c not in lead]
    with path.open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(r[c] for c in cols) + "\n")


def cmd_census() -> None:
    """Run cmd_census."""
    RES.mkdir(parents=True, exist_ok=True)
    census_rows = []
    for arm in OVERLAY_ARMS:
        kv = run_driver("diag", arm, "seq", copies=1)
        census_rows.append(kv)
        print(
            f"CENSUS x1 arm={arm:10s} lit={kv['d_lit']} swar4={kv['d_swar4']} short={kv['d_short']} long={kv['d_long']} "
            f"mean_codes={int(kv['d_sum_codes']) / 233:.1f} mean_spell_kib={int(kv['d_sum_spell']) / 233 / 1024:.1f} "
            f"induce_ms={int(kv['d_induce_ns']) / 1e6:.1f} wire_ms={int(kv['d_wire_ns']) / 1e6:.1f} "
            f"p1_ms={int(kv['d_p1_ns']) / 1e6:.1f} p2_ms={int(kv['d_p2_ns']) / 1e6:.1f} cpu={kv['proc_cpu_ms']}",
            flush=True,
        )
    write_tsv(RES / "census_x1.tsv", census_rows)


def cmd_diag(reps: int = 2, routes: list[str] | None = None, arms: list[str] | None = None) -> None:
    """Run cmd_diag."""
    RES.mkdir(parents=True, exist_ok=True)
    if not (RES / "census_x1.tsv").exists():
        cmd_census()
    routes = routes or ["seq", "bz_w2", "bz_w8", "pool_w2", "pool_w8"]
    arms = arms or OVERLAY_ARMS
    diag_rows = []
    out_path = RES / "diag_x4.tsv"
    for rep in range(1, reps + 1):
        for route in routes:
            for arm in arms:
                kv = run_driver("diag", arm, route, copies=4)
                kv["rep"] = str(rep)
                diag_rows.append(kv)
                print(
                    f"DIAG r={rep} route={route:7s} arm={arm:10s} cpu={kv['proc_cpu_ms']} "
                    f"induce={int(kv['d_induce_ns']) / 1e6:.1f} wire={int(kv['d_wire_ns']) / 1e6:.1f} "
                    f"p1={int(kv['d_p1_ns']) / 1e6:.1f} p2={int(kv['d_p2_ns']) / 1e6:.1f} "
                    f"scan_run={int(kv['d_scan_run']) / 1e6:.1f} work_run={int(kv['d_work_run']) / 1e6:.1f} hwm={kv['hwm_kib']}",
                    flush=True,
                )
            write_tsv(out_path, diag_rows, ["rep"])


def cmd_stage1(
    rounds: int,
    arms: list[str] | None = None,
    out_name: str = "stage1_seq.tsv",
    append: bool = False,
) -> None:
    """Run cmd_stage1."""
    RES.mkdir(parents=True, exist_ok=True)
    arms = arms or ALL_ARMS
    out_path = RES / out_name
    rows: list[dict[str, str]] = []
    start_round = 1
    if append and out_path.exists():
        import csv

        with out_path.open("r", encoding="utf-8") as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        if rows:
            start_round = max(int(r["round"]) for r in rows) + 1
    for r in range(start_round, start_round + rounds):
        rng = random.Random(2026121201 + r)
        order = list(arms)
        rng.shuffle(order)
        for arm in order:
            kv = run_driver(bin_for(arm), arm, "seq", copies=4)
            kv["round"] = str(r)
            rows.append(kv)
            print(
                f"S1 r={r} arm={arm:10s} proc_cpu={kv['proc_cpu_ms']} ticks={kv['ticks']} "
                f"wall={kv['wall_ms']} hwm={kv['hwm_kib']} minflt={kv['minflt']}",
                flush=True,
            )
        write_tsv(out_path, rows, ["round"])


def cmd_stage2(
    rounds: int, arms: list[str], routes: list[str] | None = None, append: bool = False
) -> None:
    """Run cmd_stage2."""
    RES.mkdir(parents=True, exist_ok=True)
    out_path = RES / "stage2_multiroute.tsv"
    rows: list[dict[str, str]] = []
    start_round = 1
    if append and out_path.exists():
        import csv

        with out_path.open("r", encoding="utf-8") as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        if rows:
            start_round = max(int(r["round"]) for r in rows) + 1
    route_list = routes or MULTI_ROUTES
    for r in range(start_round, start_round + rounds):
        rng = random.Random(2026121202 + r)
        shuffled_routes = list(route_list)
        rng.shuffle(shuffled_routes)
        for route in shuffled_routes:
            order = list(arms)
            rng.shuffle(order)
            for arm in order:
                kv = run_driver(bin_for(arm), arm, route, copies=4)
                kv["round"] = str(r)
                rows.append(kv)
                print(
                    f"S2 r={r} route={route:9s} arm={arm:10s} proc_cpu={kv['proc_cpu_ms']} "
                    f"ticks={kv['ticks']} wall={kv['wall_ms']} hwm={kv['hwm_kib']} minflt={kv['minflt']}",
                    flush=True,
                )
            write_tsv(out_path, rows, ["round"])


def main() -> None:
    """Run main."""
    mode = sys.argv[1]
    if mode == "--exact":
        cmd_exact()
    elif mode == "--census":
        cmd_census()
    elif mode == "--diag":
        reps = int(sys.argv[2]) if len(sys.argv) > 2 else 2
        routes = sys.argv[3].split(",") if len(sys.argv) > 3 and sys.argv[3] else None
        arms = sys.argv[4].split(",") if len(sys.argv) > 4 and sys.argv[4] else None
        cmd_diag(reps, routes, arms)
    elif mode == "--stage1":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 5
        arms = (
            sys.argv[3].split(",")
            if len(sys.argv) > 3 and sys.argv[3] and sys.argv[3] != "--append"
            else None
        )
        append = "--append" in sys.argv[3:]
        cmd_stage1(rounds, arms, append=append)
    elif mode == "--stage2":
        rounds = int(sys.argv[2])
        arms = (
            sys.argv[3].split(",")
            if len(sys.argv) > 3
            else ["S", "FT_Ref", "SLF_Pool", "SLF_Action", "SLF_Regen"]
        )
        routes = (
            sys.argv[4].split(",")
            if len(sys.argv) > 4 and sys.argv[4] and sys.argv[4] != "--append"
            else None
        )
        append = "--append" in sys.argv[4:]
        cmd_stage2(rounds, arms, routes, append=append)
    else:
        raise SystemExit(f"Unknown mode: {mode}")


if __name__ == "__main__":
    main()
