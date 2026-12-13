#!/usr/bin/env python3
"""Reproducible benchmark & verification runner for collective-entropy-reader-topology."""

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
DATA = REPO / "target" / "probe-data"
RES = ROOT / "results"
RES.mkdir(parents=True, exist_ok=True)


def run(cmd: list[str], env: dict | None = None, stdout_path: Path | None = None) -> str:
    print("+", " ".join(cmd), file=sys.stderr, flush=True)
    res = subprocess.run(cmd, env=env, text=True, capture_output=True, check=True)
    if stdout_path is not None:
        stdout_path.write_text(res.stdout)
    return res.stdout


def main() -> None:
    bin_default = ROOT / "target" / "release" / "probe"
    bin_jcc = ROOT / "target-jcc32" / "release" / "probe"

    # Build JCC-32B binary if not yet built
    if not bin_jcc.exists():
        env_jcc = os.environ.copy()
        env_jcc["CARGO_TARGET_DIR"] = str(ROOT / "target-jcc32")
        env_jcc["RUSTFLAGS"] = (
            "-C llvm-args=-x86-align-branch-boundary=32 "
            "-C llvm-args=-x86-align-branch=fused+jcc+jmp"
        )
        run(
            ["cargo", "build", "--release", "--manifest-path", str(ROOT / "Cargo.toml")],
            env=env_jcc,
        )

    corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "multistream.bz2",
    ]
    paths = [str(DATA / c) for c in corpora]

    # 1. Exact census + LUT bit-exactness + symbol/bit-pos parity on all 6 corpora
    run([str(bin_default), "census", *paths], stdout_path=RES / "census.tsv")

    # 2. Full streaming reader exactness parity across all 6 corpora
    verify_lines = []
    for c in corpora:
        for w in [1, 2, 4]:
            out = run([str(bin_default), "verify-readers", str(DATA / c), str(w)])
            verify_lines.append(out.strip())
    (RES / "verify_readers.txt").write_text("\n".join(verify_lines) + "\n")

    # 3. Part A: Paired alternating entropy benchmarks (n=11, warm + cold64, default & JCC-32B)
    ent_corpora = ["wikidata.bz2", "text.bz2", "records.bz2", "random.bz2", "runs.bz2"]
    for label, exe in [("default", bin_default), ("jcc32b", bin_jcc)]:
        header_written = False
        lines = []
        for c in ent_corpora:
            for cold in [False, True]:
                cmd = [str(exe), "bench-entropy", str(DATA / c), "--rounds", "11"]
                if cold:
                    cmd.append("--cold")
                out = run(cmd)
                for idx, line in enumerate(out.splitlines()):
                    if idx == 0:
                        if not header_written:
                            lines.append(line)
                            header_written = True
                    else:
                        lines.append(line)
        (RES / f"entropy_{label}.tsv").write_text("\n".join(lines) + "\n")

    # 4. Part B: Fresh-process streaming reader topology benchmarks (n=5 balanced alternating rounds)
    hdr = (
        "corpus\tworkers\tarm\tround\twall_ms\tuser_ms\tsys_ms\tminflt\tvm_hwm_kib\t"
        "scan_run_ms\tscan_wait_ms\twkr_run_ms\twkr_wait_ms\tjob_wait_ms\t"
        "caller_run_ms\tcaller_wait_ms\tcaller_scan_ms\tempty_waits\tbytes\tfold"
    )
    rdr_lines = [hdr]
    arms = [
        "R0_bz_shipped",
        "R0_bz_2w",
        "R0_local_w3",
        "R1_zero_feeder",
        "R2_caller_scanner",
        "R3_zf_collective",
        "R4_cs_collective",
        "P_pooled",
    ]
    grid = [
        ("wikidata.bz2", 1, 5),
        ("wikidata.bz2", 2, 5),
        ("wikidata.bz2", 4, 5),
        ("wikidata.bz2", 8, 5),
        ("text.bz2", 2, 5),
        ("records.bz2", 2, 5),
    ]
    for c, w, n_rounds in grid:
        for rd in range(n_rounds):
            order = list(arms)
            if rd % 2 == 1:
                order.reverse()
            for arm in order:
                out = run(
                    [
                        str(bin_default),
                        "bench-reader",
                        str(DATA / c),
                        "--workers",
                        str(w),
                        "--arm",
                        arm,
                        "--rounds",
                        "1",
                    ]
                )
                for line in out.splitlines():
                    if line.strip():
                        # Replace round=0 with actual outer round index
                        parts = line.split("\t")
                        parts[3] = str(rd)
                        rdr_lines.append("\t".join(parts))
    (RES / "reader_topology.tsv").write_text("\n".join(rdr_lines) + "\n")
    print("ALL BENCHMARKS COMPLETE", file=sys.stderr)


if __name__ == "__main__":
    main()
