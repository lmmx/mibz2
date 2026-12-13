"""Run exactness tests, Stage 0 census, Stage 1 paired screen, Stage 2 confirmation, and diag."""

import bz2
import hashlib
import json
import os
import platform
import random
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "qt-shared-pool" / "bin"
RES = HERE / "results"
EDGE_DIR = ROOT / "target" / "qt-shared-pool" / "edge_cases"

EXPECTED_WIKI_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
EXPECTED_RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def make_edge_cases() -> None:
    """Create synthetic edge, periodic, LONG-boundary, and 900K high-entropy stress streams."""
    EDGE_DIR.mkdir(parents=True, exist_ok=True)
    rng = random.Random(0x5174_7A67)
    cases = {
        "01_empty": b"",
        "02_single_byte": b"A",
        "03_short_ascii": b"The quick brown fox jumps over the lazy dog.\n",
        "04_all_same_100k": b"Z" * 100_000,
        "05_periodic_abac_80k": b"abac" * 20_000,
        "06_periodic_10byte_120k": b"0123456789" * 12_000,
        "07_multi_block_mixed": (b"{\"id\":\"Q12345\",\"labels\":{\"en\":\"test\"}}\n" * 30_000)
        + (b"X" * 200_000),
        "08_structured_long_words": b"".join(
            f"record_{i:06d}_payload_abcdefghij_klmnopqrst_uvwxyz_{i % 97:02d}\n".encode()
            for i in range(18_000)
        ),
        "09_small_alphabet_dense_300k": bytes(rng.choice(b"abcde") for _ in range(300_000)),
        # High-entropy 900K block triggers huge `m` -> tests strict <=512 KiB pool overflow fallback!
        "10_high_entropy_900k": rng.randbytes(900_000),
        "11_multi_stream_concat": None,
    }
    for name, raw in cases.items():
        if raw is None:
            continue
        raw_p = EDGE_DIR / f"{name}.raw"
        bz_p = EDGE_DIR / f"{name}.bz2"
        if not bz_p.exists():
            raw_p.write_bytes(raw)
            bz_p.write_bytes(bz2.compress(raw, compresslevel=9))
    # Multi-stream concatenated bzip2
    p_raw = EDGE_DIR / "11_multi_stream_concat.raw"
    p_bz = EDGE_DIR / "11_multi_stream_concat.bz2"
    if not p_bz.exists():
        part1 = b"alpha_beta_gamma_" * 10_000
        part2 = b"delta_epsilon_" * 8_000
        p_raw.write_bytes(part1 + part2)
        p_bz.write_bytes(bz2.compress(part1, 9) + bz2.compress(part2, 1))


def run_measured(cmd: list[str]) -> tuple[str, float, float]:
    """Run a subprocess in isolation and capture stdout + exact wait4 process CPU (ms) + wall (ms)."""
    t0 = time.perf_counter()
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(proc.pid, 0)
    wall_ms = (time.perf_counter() - t0) * 1000.0
    out = proc.stdout.read() if proc.stdout else ""
    err = proc.stderr.read() if proc.stderr else ""
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"Command failed ({status}): {cmd}\nSTDOUT:\n{out}\nSTDERR:\n{err}")
    cpu_ms = (rusage.ru_utime + rusage.ru_stime) * 1000.0
    return out.strip(), cpu_ms, wall_ms


def record_host(wiki_bz2: Path, wiki_raw: Path) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    meta = {
        "hostname": platform.node(),
        "machine": platform.machine(),
        "cpus": os.cpu_count(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "git_head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "wikidata_bz2_sha256": sha256_file(wiki_bz2),
        "wikidata_raw_sha256": sha256_file(wiki_raw),
    }
    assert meta["wikidata_bz2_sha256"] == EXPECTED_WIKI_SHA
    assert meta["wikidata_raw_sha256"] == EXPECTED_RAW_SHA
    (RES / "host.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")


def cmd_verify(wiki_bz2: Path, wiki_raw: Path, arms: list[str]) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    make_edge_cases()
    lines = ["kind\tarm\troute\tstatus\tdetail"]
    for arm in arms:
        # 1. Edge + malformed + 900K pool-overflow stress test
        out, cpu_ms, _ = run_measured([str(BIN / f"edge_arm_{arm}"), arm, str(EDGE_DIR), str(wiki_bz2)])
        print(out, flush=True)
        lines.append(f"edge\t{arm}\tall\tOK\t{out}")
        # 2. Full byte-for-byte Wikidata x1 verification across seq, bz_w2, pool_w2
        for route in ("seq", "bz_w2", "pool_w2"):
            out, cpu_ms, _ = run_measured(
                [str(BIN / f"arm_{arm}"), arm, route, str(wiki_bz2), "1", str(wiki_raw)]
            )
            print(f"VERIFY_X1 {arm} {route}: cpu={cpu_ms:.1f}ms -> {out[:100]}", flush=True)
            lines.append(f"wikidata_x1\t{arm}\t{route}\tOK\t{out}")
    (RES / "verify.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")


def cmd_census(wiki_bz2: Path) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    lines = []
    for arm in ("QT_FlatComp", "QT_SplitInduce", "QT_SelfDesc15"):
        out, _, _ = run_measured([str(BIN / f"census_{arm}"), arm, "seq", str(wiki_bz2), "1"])
        print(out, flush=True)
        lines.append(out)
    (RES / "census.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")


def cmd_bench(
    tag: str,
    wiki_bz2: Path,
    arms: list[str],
    routes: list[str],
    rounds: int,
    out_path: Path,
    append: bool = False,
    start_round: int = 1,
) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    header = (
        "stage\tround\torder_idx\tarm\troute\tproc_cpu_ms\tproc_wall_ms\tdrv_wall_ms\tticks\t"
        "main_run_ns\tvm_hwm_kib\tminflt\tvcsw\tnivcsw\tbytes\tblocks\tsum\tworkers\tlazy\twindow\t"
        "open_calls\ttour_taken\ttour_ovf\tflat_ovf\tlanes_fb\temit_fb\tpool_cap\tpool_used\t"
        "spell_cap\tspell_used\tedges_cap\tinline_cap\tmax_codes\tsum_codes"
    )
    need_header = (not append) or (not out_path.exists()) or (out_path.stat().st_size == 0)
    mode = "a" if append else "w"
    with out_path.open(mode, encoding="utf-8") as f:
        if need_header:
            f.write(header + "\n")
            f.flush()
        rng = random.Random(
            0x2026_1212
            + rounds * 31
            + start_round * 97
            + len(arms)
            + sum(ord(c) for r in routes for c in r)
        )
        for r in range(start_round, rounds + 1):
            for route in routes:
                order = list(arms)
                rng.shuffle(order)
                for idx, arm in enumerate(order):
                    out, cpu_ms, wall_ms = run_measured(
                        [str(BIN / f"arm_{arm}"), arm, route, str(wiki_bz2), "4"]
                    )
                    parts = out.split("\t")
                    row = "\t".join(
                        [
                            tag,
                            str(r),
                            str(idx),
                            arm,
                            route,
                            f"{cpu_ms:.3f}",
                            f"{wall_ms:.3f}",
                            *parts[2:],
                        ]
                    )
                    f.write(row + "\n")
                    f.flush()
                    print(
                        f"[{tag} r{r}/{rounds} {route:7s}] {arm:14s} cpu={cpu_ms:7.1f}ms "
                        f"wall={float(parts[2]):7.1f}ms ticks={parts[3]:>4s} "
                        f"rss={int(parts[5])/1024:5.1f}MiB pool={int(parts[21])//1024:>4d}KiB "
                        f"spell={int(parts[23])//1024:>3d}KiB",
                        flush=True,
                    )


def cmd_diag(
    wiki_bz2: Path,
    arms: list[str],
    routes: list[str],
    reps: int,
    out_path: Path,
    append: bool = False,
) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    header = (
        "rep\tarm\troute\tproc_cpu_ms\tdrv_wall_ms\tticks\tmain_run_ns\tvm_hwm_kib\tminflt\t"
        "scan_ns\tdecode_ns\tpass1_ns\tinduce_ns\twire_ns\troute_ns\tspell_ns\twalk_ns\t"
        "scanner_run_ns\tscanner_wait_ns\tworker_run_ns\tworker_wait_ns\tmagic_run_ns\t"
        "open_calls\ttour_taken\ttour_ovf\tflat_ovf\tlanes_fb\temit_fb\tpool_cap\tpool_used\t"
        "spell_cap\tspell_used\tedges_cap\tinline_cap\tmax_codes\tsum_codes"
    )
    need_header = (not append) or (not out_path.exists()) or (out_path.stat().st_size == 0)
    mode = "a" if append else "w"
    with out_path.open(mode, encoding="utf-8") as f:
        if need_header:
            f.write(header + "\n")
            f.flush()
        for rep in range(1, reps + 1):
            for route in routes:
                for arm in arms:
                    out, cpu_ms, _ = run_measured(
                        [str(BIN / f"diag_{arm}"), arm, route, str(wiki_bz2), "4"]
                    )
                    parts = out.split("\t")
                    f.write("\t".join([str(rep), arm, route, f"{cpu_ms:.3f}", *parts[3:]]) + "\n")
                    f.flush()
                    print(
                        f"[diag r{rep}/{reps} {route:7s}] {arm:14s} cpu={cpu_ms:7.1f}ms "
                        f"induce={int(parts[11])/1e6:5.1f}ms route={int(parts[13])/1e6:5.1f}ms "
                        f"spell={int(parts[14])/1e6:5.1f}ms walk={int(parts[15])/1e6:5.1f}ms",
                        flush=True,
                    )


def main() -> None:
    append = False
    start_round = 1
    argv = []
    i = 1
    while i < len(sys.argv):
        if sys.argv[i] == "--append":
            append = True
        elif sys.argv[i] == "--start-round":
            i += 1
            start_round = int(sys.argv[i])
        else:
            argv.append(sys.argv[i])
        i += 1
    mode = argv[0]
    wiki_bz2 = Path(argv[1])
    wiki_raw = Path(argv[2])
    if mode == "host":
        record_host(wiki_bz2, wiki_raw)
    elif mode == "verify":
        arms = argv[3].split(",")
        record_host(wiki_bz2, wiki_raw)
        cmd_verify(wiki_bz2, wiki_raw, arms)
    elif mode == "census":
        cmd_census(wiki_bz2)
    elif mode == "screen":
        arms = argv[3].split(",")
        routes = argv[4].split(",")
        rounds = int(argv[5])
        out_path = Path(argv[6]) if len(argv) > 6 else RES / "stage1_screen.tsv"
        cmd_bench(
            "screen", wiki_bz2, arms, routes, rounds, out_path, append=append, start_round=start_round
        )
    elif mode == "confirm":
        arms = argv[3].split(",")
        routes = argv[4].split(",")
        rounds = int(argv[5])
        out_path = Path(argv[6]) if len(argv) > 6 else RES / "stage2_confirm.tsv"
        cmd_bench(
            "confirm", wiki_bz2, arms, routes, rounds, out_path, append=append, start_round=start_round
        )
    elif mode == "diag":
        arms = argv[3].split(",")
        routes = argv[4].split(",")
        reps = int(argv[5])
        out_path = Path(argv[6]) if len(argv) > 6 else RES / "diag.tsv"
        cmd_diag(wiki_bz2, arms, routes, reps, out_path, append=append)
    else:
        raise ValueError(f"Unknown mode: {mode}")


if __name__ == "__main__":
    main()
