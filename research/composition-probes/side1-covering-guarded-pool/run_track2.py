"""Run Track II exactness verification, 3-round per-stage diag, and 7-round shuffled paired benchmark."""

import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "side1-track2" / "bin"
CORPUS = ROOT / "target" / "wikidata.bz2"

ARMS = [
    "Stock",
    "Flat-Lanes",
    "Side1-Eq-Lanes",
    "Side1-Cover-Lanes",
    "Side1-Cover-G32-Lanes",
    "Flat-Tour",
    "Side1-Cover-G32-Tour",
]


def run_cmd(args):
    """Run a command, forwarding stderr and returning stdout."""
    p = subprocess.run(args, check=True, capture_output=True, text=True)
    if p.stderr:
        sys.stderr.write(p.stderr)
    return p.stdout


def main():
    """Run frozen Track II verify, diag, seq, and bz_w2 workloads."""
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    bench_exe = str(BIN / "driver_bench")
    diag_exe = str(BIN / "driver_diag")

    if mode in ("all", "verify"):
        out = run_cmd([bench_exe, "verify", str(CORPUS)])
        (HERE / "track2_verify.tsv").write_text(out, encoding="utf-8")
        print(out, flush=True)

    if mode in ("all", "diag"):
        out = run_cmd([diag_exe, "diag", str(CORPUS)])
        (HERE / "track2_diag.tsv").write_text(out, encoding="utf-8")
        print(out, flush=True)

    if mode in ("all", "seq", "bz_w2"):
        routes = ["seq", "bz_w2"] if mode == "all" else [mode]
        for route in routes:
            out_path = HERE / f"track2_{route}.tsv"
            lines = [
                "round\troute\tarm\tcpu_ms\twall_ms\tvm_hwm_kib\tfold\topen_calls\ttours\tlanes"
            ]
            for r in range(1, 8):
                order = list(range(len(ARMS)))
                random.Random(2026121270 + r * 17 + (0 if route == "seq" else 999)).shuffle(order)
                for idx in order:
                    row = run_cmd(
                        [bench_exe, "bench-one", str(CORPUS), route, str(idx), str(r)]
                    ).strip()
                    lines.append(row)
                    print(row, flush=True)
            out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
