"""Exactness gate, Phase-0 parameter screen, balanced randomized multi-route grid, and diag runner."""

import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "bounded-epoch-tour" / "bin"
CORPUS = ROOT / "target" / "corpus" / "wikidata.bz2"
RAW = ROOT / "target" / "corpus" / "wikidata.raw"
RESULTS = HERE / "results"

EXPECTED_BYTES_X4 = 838_800_784
EXPECTED_BLOCKS_X4 = 1724
EXPECTED_FOLD_X4 = 2207528678264994632


def run_with_rusage(cmd: list[str]) -> tuple[str, dict[str, float]]:
    """Run subprocess and collect exact microsecond child `rusage` via `os.wait4`."""
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    assert proc.stdout is not None and proc.stderr is not None
    out = proc.stdout.read()
    err = proc.stderr.read()
    _, status, ru = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(
            f"command failed ({status}): {' '.join(cmd)}\nstdout:\n{out}\nstderr:\n{err}"
        )
    return out.strip(), {
        "ru_user_ms": ru.ru_utime * 1000.0,
        "ru_sys_ms": ru.ru_stime * 1000.0,
        "ru_cpu_ms": (ru.ru_utime + ru.ru_stime) * 1000.0,
        "ru_maxrss_kib": float(ru.ru_maxrss),
        "ru_minflt": float(ru.ru_minflt),
    }


def parse_kv(line: str) -> dict[str, str]:
    """Parse tab-separated `key=val` fields from driver output."""
    kv: dict[str, str] = {}
    for tok in line.split("\t")[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    return kv


def cmd_verify(arms: list[str]) -> None:
    """Pre-timing exactness gate: edge/malformed parity + full Wikidata x4 byte parity."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    rows: list[str] = [
        "arm\troute\tstatus\tbytes\tblocks\tfold\topen\toverflows\ttours\tlanes\tfallback\tvisits\ttour_cap\tspell_cap\tflat_cap\tedges_cap\tinline_cap\ttape_bytes"
    ]
    for arm in arms:
        edge_bin = BIN / f"edge_{arm}"
        if edge_bin.exists():
            out, _ = run_with_rusage([str(edge_bin)])
            print(f"[EDGE {arm}] {out}", flush=True)
            assert out.startswith("PASS test_edge:"), f"edge test failed for {arm}: {out}"
        for route in ("seq", "bz_w2", "pool_w2"):
            out, _ = run_with_rusage(
                [str(BIN / arm), "verify", str(CORPUS), route, "4", "default", str(RAW)]
            )
            kv = parse_kv(out)
            assert int(kv["bytes"]) == EXPECTED_BYTES_X4
            assert int(kv["blocks"]) == EXPECTED_BLOCKS_X4
            assert int(kv["fold"]) == EXPECTED_FOLD_X4
            if arm != "S":
                assert int(kv["open"]) == 932, f"{arm}/{route}: open={kv['open']}"
                assert int(kv["overflows"]) == 0, f"{arm}/{route}: overflows={kv['overflows']}"
            print(
                f"[VERIFY {arm:10s} {route:7s}] OK bytes={kv['bytes']} fold={kv['fold']} "
                f"tours={kv['tours']} lanes={kv['lanes']} tour_cap={int(kv['tour_cap']) // 1024}KiB "
                f"spell_cap={int(kv['spell_cap']) // 1024}KiB flat_cap={int(kv['flat_cap']) // 1024}KiB "
                f"tape={int(kv['tape_bytes']) // 1024}KiB",
                flush=True,
            )
            rows.append(
                "\t".join(
                    [
                        arm,
                        route,
                        "OK",
                        kv["bytes"],
                        kv["blocks"],
                        kv["fold"],
                        kv["open"],
                        kv["overflows"],
                        kv["tours"],
                        kv["lanes"],
                        kv["fallback"],
                        kv["visits"],
                        kv["tour_cap"],
                        kv["spell_cap"],
                        kv["flat_cap"],
                        kv["edges_cap"],
                        kv["inline_cap"],
                        kv["tape_bytes"],
                    ]
                )
            )
    (RESULTS / "verify.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"Wrote {RESULTS / 'verify.tsv'} ({len(rows) - 1} checks passed)", flush=True)


def run_timed(
    out_file: Path,
    arms: list[str],
    routes: list[tuple[str, str, str]],
    rounds: int,
    seed: int = 20261212,
    append: bool = False,
    start_round: int = 1,
) -> None:
    """Run balanced randomized rounds across `(route_label, route_arg, slots_arg)` and arms."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    header = (
        "round\troute\tslots\tarm\twall_ms\tru_cpu_ms\tru_user_ms\tru_sys_ms\tticks\t"
        "main_run_ns\tmain_delay_ns\thwm_kib\tru_maxrss_kib\tminflt\tru_minflt\t"
        "open\toverflows\ttours\tlanes\tfallback\tvisits\ttour_cap\tspell_cap\tflat_cap\tedges_cap\tinline_cap\ttape_bytes"
    )
    mode = "a" if append and out_file.exists() else "w"
    with out_file.open(mode, encoding="utf-8") as fh:
        if mode == "w":
            fh.write(header + "\n")
            fh.flush()
        for r in range(start_round, start_round + rounds):
            rng = random.Random(seed + r * 1009)
            order_routes = list(routes)
            rng.shuffle(order_routes)
            for label, route_arg, slots_arg in order_routes:
                order_arms = list(arms)
                rng.shuffle(order_arms)
                for arm in order_arms:
                    out, ru = run_with_rusage(
                        [str(BIN / arm), "bench", str(CORPUS), route_arg, "4", slots_arg]
                    )
                    kv = parse_kv(out)
                    assert int(kv["bytes"]) == EXPECTED_BYTES_X4
                    assert int(kv["fold"]) == EXPECTED_FOLD_X4
                    line = "\t".join(
                        [
                            str(r),
                            label,
                            slots_arg,
                            arm,
                            kv["wall_ms"],
                            f"{ru['ru_cpu_ms']:.3f}",
                            f"{ru['ru_user_ms']:.3f}",
                            f"{ru['ru_sys_ms']:.3f}",
                            kv["ticks"],
                            kv["main_run_ns"],
                            kv["main_delay_ns"],
                            kv["hwm_kib"],
                            f"{int(ru['ru_maxrss_kib'])}",
                            kv["minflt"],
                            f"{int(ru['ru_minflt'])}",
                            kv["open"],
                            kv["overflows"],
                            kv["tours"],
                            kv["lanes"],
                            kv["fallback"],
                            kv["visits"],
                            kv["tour_cap"],
                            kv["spell_cap"],
                            kv["flat_cap"],
                            kv["edges_cap"],
                            kv["inline_cap"],
                            kv["tape_bytes"],
                        ]
                    )
                    fh.write(line + "\n")
                    fh.flush()
                    print(
                        f"r={r} {label:9s} {arm:10s} wall={float(kv['wall_ms']):7.1f}ms "
                        f"cpu={ru['ru_cpu_ms']:7.1f}ms ticks={int(kv['ticks']):3d} "
                        f"rss={int(kv['hwm_kib']) / 1024:5.1f}MiB tour={int(kv['tour_cap']) // 1024:4d}KiB",
                        flush=True,
                    )


def cmd_diag(arms: list[str], routes: list[tuple[str, str, str]], reps: int) -> None:
    """Run diagnostic stage + per-thread schedstat + dictionary/code census."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_file = RESULTS / "diag.tsv"
    header = (
        "rep\troute\tslots\tarm\twall_ms\tru_cpu_ms\tticks\tmain_run_ns\thwm_kib\tminflt\t"
        "tour_cap\tspell_cap\tflat_cap\tinline_cap\ttape_bytes\t"
        "pass1_ns\tinduce_ns\twire_ns\twalk_ns\tscan_run_ns\tscan_wait_ns\twork_run_ns\twork_wait_ns\tmagic_run_ns\t"
        "max_codes\tsum_codes\tsum_long\tmax_spell_used\tsum_spell_used\tmax_flat_stop\tv_lt128\tv_lt224\tv_lt256\tv_ge256"
    )
    with out_file.open("w", encoding="utf-8") as fh:
        fh.write(header + "\n")
        for r in range(1, reps + 1):
            for label, route_arg, slots_arg in routes:
                for arm in arms:
                    out, ru = run_with_rusage(
                        [str(BIN / f"{arm}_diag"), "diag", str(CORPUS), route_arg, "4", slots_arg]
                    )
                    kv = parse_kv(out)
                    assert int(kv["bytes"]) == EXPECTED_BYTES_X4
                    assert int(kv["fold"]) == EXPECTED_FOLD_X4
                    vals = [
                        str(r),
                        label,
                        slots_arg,
                        arm,
                        kv["wall_ms"],
                        f"{ru['ru_cpu_ms']:.3f}",
                        kv["ticks"],
                        kv["main_run_ns"],
                        kv["hwm_kib"],
                        kv["minflt"],
                        kv["tour_cap"],
                        kv["spell_cap"],
                        kv["flat_cap"],
                        kv["inline_cap"],
                        kv["tape_bytes"],
                        kv["pass1_ns"],
                        kv["induce_ns"],
                        kv["wire_ns"],
                        kv["walk_ns"],
                        kv["scan_run_ns"],
                        kv["scan_wait_ns"],
                        kv["work_run_ns"],
                        kv["work_wait_ns"],
                        kv["magic_run_ns"],
                        kv["max_codes"],
                        kv["sum_codes"],
                        kv["sum_long"],
                        kv["max_spell_used"],
                        kv["sum_spell_used"],
                        kv["max_flat_stop"],
                        kv["v_lt128"],
                        kv["v_lt224"],
                        kv["v_lt256"],
                        kv["v_ge256"],
                    ]
                    fh.write("\t".join(vals) + "\n")
                    fh.flush()
                    print(
                        f"DIAG r={r} {label:9s} {arm:10s} cpu={ru['ru_cpu_ms']:7.1f}ms "
                        f"induce={int(kv['induce_ns']) / 1e6:5.1f}ms walk={int(kv['walk_ns']) / 1e6:5.1f}ms "
                        f"codes={kv['max_codes']} spell_max={int(kv['max_spell_used']) // 1024}KiB",
                        flush=True,
                    )


def main() -> None:
    """Dispatch CLI subcommands (`verify`, `screen`, `grid`, `diag`)."""
    if len(sys.argv) < 2:
        raise SystemExit("usage: run_grid.py <verify|screen|grid|diag> [args...]")
    mode = sys.argv[1]
    if mode == "verify":
        arms = sys.argv[2:] or [
            "S",
            "FT",
            "CF",
            "CFS",
            "ET",
            "CF_ET",
            "CFS_ET",
            "CF_PT16",
            "CFS_PT",
        ]
        cmd_verify(arms)
    elif mode == "screen":
        arms = sys.argv[2:]
        run_timed(RESULTS / "screen.tsv", arms, [("seq", "seq", "default")], rounds=3, seed=101)
    elif mode == "grid":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 5
        arms = sys.argv[3:] or [
            "S",
            "FT",
            "CF",
            "CFS",
            "ET",
            "CF_ET",
            "CFS_ET",
            "CF_PT16",
            "CFS_PT",
        ]
        routes = [
            ("seq", "seq", "default"),
            ("bz_w1", "bz_w1", "default"),
            ("bz_w2", "bz_w2", "default"),
            ("bz_w3", "bz_w3", "default"),
            ("bz_w8", "bz_w8", "default"),
            ("bz_w8_2w", "bz_w8", "16"),
            ("pool_w1", "pool_w1", "default"),
            ("pool_w2", "pool_w2", "default"),
            ("pool_w3", "pool_w3", "default"),
            ("pool_w8", "pool_w8", "default"),
        ]
        run_timed(RESULTS / "observations.tsv", arms, routes, rounds=rounds, seed=20261212)
    elif mode == "grid_round":
        r = int(sys.argv[2])
        arms = sys.argv[3:] or [
            "S",
            "FT",
            "CF",
            "CFS",
            "CF_ET",
            "PT16S",
            "CF_PT16S",
            "CFS_PT16",
            "CFS_PT16S",
        ]
        routes = [
            ("seq", "seq", "default"),
            ("bz_w1", "bz_w1", "default"),
            ("bz_w2", "bz_w2", "default"),
            ("bz_w3", "bz_w3", "default"),
            ("bz_w8", "bz_w8", "default"),
            ("bz_w8_2w", "bz_w8", "16"),
            ("pool_w1", "pool_w1", "default"),
            ("pool_w2", "pool_w2", "default"),
            ("pool_w3", "pool_w3", "default"),
            ("pool_w8", "pool_w8", "default"),
        ]
        run_timed(
            RESULTS / "observations.tsv",
            arms,
            routes,
            rounds=1,
            seed=20261212,
            append=(r > 1),
            start_round=r,
        )
    elif mode == "confirm_round":
        r = int(sys.argv[2])
        arms = sys.argv[3:] or ["S", "FT", "CF", "CF_ET", "PT16S", "CF_PT16S", "CFS_PT16S"]
        routes = [
            ("seq", "seq", "default"),
            ("bz_w2", "bz_w2", "default"),
            ("bz_w3", "bz_w3", "default"),
            ("bz_w8", "bz_w8", "default"),
            ("bz_w8_2w", "bz_w8", "16"),
            ("pool_w3", "pool_w3", "default"),
            ("pool_w8", "pool_w8", "default"),
        ]
        run_timed(
            RESULTS / "observations.tsv",
            arms,
            routes,
            rounds=1,
            seed=20261213,
            append=(r > 1),
            start_round=r,
        )
    elif mode == "diag":
        reps = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        arms = sys.argv[3:] or [
            "C",
            "FT",
            "CF",
            "CFS",
            "ET",
            "CF_ET",
            "CFS_ET",
            "CF_PT16",
            "CFS_PT",
        ]
        routes = [
            ("seq", "seq", "default"),
            ("bz_w3", "bz_w3", "default"),
            ("bz_w8", "bz_w8", "default"),
            ("pool_w8", "pool_w8", "default"),
        ]
        cmd_diag(arms, routes, reps=reps)
    else:
        raise SystemExit(f"unknown mode: {mode}")


if __name__ == "__main__":
    main()
