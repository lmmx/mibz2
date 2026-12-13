"""Run Amendment 1 rescue exactness/edge/overflow verification, 3-round diag, and 7-round shuffled paired seq/bz_w2 benchmarks."""

import bz2
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "side1-track2" / "bin"
EDGE_DIR = ROOT / "target" / "side1-track2" / "edge"
CORPUS = ROOT / "target" / "wikidata.bz2"

ARMS = [
    "Stock",
    "Flat-Lanes",
    "Flat-G32-Lanes",
    "Side1-Eq-G32-Lanes",
    "Side1-CoverFix-Lanes",
    "Flat-Tour",
    "Flat-G32-Tour",
    "Side1-Eq-G32-Tour",
    "Side1-CoverFix-G32-Tour",
]


def stage_edge_cases() -> Path:
    """Generate synthetic boundary, RLE1, periodic, and malformed bz2 streams."""
    EDGE_DIR.mkdir(parents=True, exist_ok=True)
    cases: dict[str, bytes] = {}
    # Exact boundary lengths crossing INLINE=16, GUARD=32, SLAB=4096
    for n in [1, 2, 15, 16, 17, 31, 32, 33, 64, 256, 8192]:
        cases[f"len_{n:04d}_pattern"] = bytes((i * 37 + 11) & 0xFF for i in range(n))
        cases[f"len_{n:04d}_mono"] = b"A" * n

    # RLE1 edge cases: aaaa+0, aaaa+1, aaaa+2, aaaa+255, aaaaa, aaaabbbb, periodic k<n
    cases["rle1_aaaa_0"] = b"aaaa"
    cases["rle1_aaaa_1"] = b"aaaaa"
    cases["rle1_aaaa_2"] = b"aaaaaa"
    cases["rle1_aaaa_255"] = b"a" * 259
    cases["rle1_aaaabbbb"] = b"aaaabbbb" * 200
    cases["rle1_mixed_counts"] = (
        b"aaaa" + b"b" + b"ccccc" + b"d" * 259 + b"e" * 260 + b"ffffgggg" * 50
    ) * 40
    cases["periodic_ab_100k"] = b"ab" * 50_000
    cases["periodic_long_300k"] = (b"0123456789abcdefXYZ" * 17 + b"aaaa" + b"q" * 35) * 800

    # Long excursion / Fibonacci / structured text forcing Open admission + >32B words + SLAB=4096 crossings
    a, b = b"a", b"ab"
    while len(b) < 260_000:
        a, b = b, b + a
    cases["fibonacci_260k"] = b[:260_000]

    # Repetitive JSON-like structured block (high OpenCells admission + 1..64B excursions + RLE1)
    chunks = []
    for i in range(6000):
        tok = f'{{"id":"Q{100000 + (i % 137)}","val":"' + ("x" * (i % 41)) + f'","k":{i % 29}}}\n'
        chunks.append(tok.encode())
    cases["structured_open_350k"] = b"".join(chunks)

    # All-256-byte structured block
    cases["all256_open_200k"] = (bytes(range(256)) + b"0123456789ABCDEF" * 3) * 650

    for name, raw in cases.items():
        (EDGE_DIR / f"{name}.raw").write_bytes(raw)
        (EDGE_DIR / f"{name}.bz2").write_bytes(bz2.compress(raw, compresslevel=9))

    # Multi-stream concatenated edge case
    multi_raw = cases["structured_open_350k"][:60_000] + cases["rle1_mixed_counts"]
    multi_bz = bz2.compress(cases["structured_open_350k"][:60_000], 1) + bz2.compress(
        cases["rle1_mixed_counts"], 9
    )
    (EDGE_DIR / "multi_stream.raw").write_bytes(multi_raw)
    (EDGE_DIR / "multi_stream.bz2").write_bytes(multi_bz)

    # Empty stream
    (EDGE_DIR / "empty.raw").write_bytes(b"")
    (EDGE_DIR / "empty.bz2").write_bytes(bz2.compress(b"", 9))

    # Intentionally truncated stream (no .raw -> must match Stock Err parity)
    trunc = bz2.compress(cases["structured_open_350k"], 9)
    (EDGE_DIR / "truncated_err.bz2").write_bytes(trunc[: len(trunc) // 2])
    # Bit-flipped CRC stream
    bad_crc = bytearray(bz2.compress(cases["rle1_mixed_counts"], 9))
    bad_crc[-3] ^= 0x55
    (EDGE_DIR / "bad_crc_err.bz2").write_bytes(bytes(bad_crc))
    return EDGE_DIR


def run_cmd(args):
    """Run a command, forwarding stderr and returning stdout."""
    p = subprocess.run(args, check=True, capture_output=True, text=True)
    if p.stderr:
        sys.stderr.write(p.stderr)
    return p.stdout


def main():
    """Run rescue verify, diag, seq, and bz_w2 workloads."""
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    bench_exe = str(BIN / "driver_rescue_bench")
    diag_exe = str(BIN / "driver_rescue_diag")

    if mode in ("all", "verify"):
        edge_dir = stage_edge_cases()
        out = run_cmd([bench_exe, "verify", str(CORPUS), str(edge_dir)])
        (HERE / "rescue_verify.tsv").write_text(out, encoding="utf-8")
        print(out, flush=True)

    if mode in ("all", "diag"):
        out = run_cmd([diag_exe, "diag", str(CORPUS)])
        (HERE / "rescue_diag.tsv").write_text(out, encoding="utf-8")
        print(out, flush=True)

    if mode in ("all", "seq", "bz_w2"):
        routes = ["seq", "bz_w2"] if mode == "all" else [mode]
        for route in routes:
            out_path = HERE / f"rescue_{route}.tsv"
            lines = [
                "round\troute\tarm\tcpu_ms\twall_ms\tvm_hwm_kib\tfold\topen_calls\ttours\tlanes"
            ]
            for r in range(1, 8):
                order = list(range(len(ARMS)))
                random.Random(2026121380 + r * 31 + (0 if route == "seq" else 777)).shuffle(order)
                for idx in order:
                    row = run_cmd(
                        [bench_exe, "bench-one", str(CORPUS), route, str(idx), str(r)]
                    ).strip()
                    lines.append(row)
                    print(row, flush=True)
            out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
