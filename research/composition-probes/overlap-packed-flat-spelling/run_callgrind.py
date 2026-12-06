#!/usr/bin/env python3
"""Run deterministic Valgrind Callgrind cache simulations matching Intel i9-10900K
private L1d (32 KiB 8-way), private L2 (256 KiB 4-way), and 8W-slice L3 (2 MiB 16-way)."""

import re
import subprocess
import sys
from pathlib import Path


def parse_fn_stats(out_file: Path, fn_substr: str) -> dict[str, int]:
    """Extract inclusive Ir, Dr, D1mr, DLmr, Dw, D1mw, DLmw for the matching function."""
    txt = subprocess.check_output(
        ["callgrind_annotate", "--inclusive=yes", "--threshold=100", str(out_file)],
        text=True,
    )
    # Find header line naming event columns
    events: list[str] = []
    for line in txt.splitlines():
        if "Ir" in line and ("D1mr" in line or "DLmr" in line):
            parts = line.strip().split()
            if parts and parts[0] == "Ir":
                events = parts
                break
    if not events:
        raise RuntimeError(f"Could not find event header in {out_file}")
    for line in txt.splitlines():
        if fn_substr in line:
            nums = re.findall(r"[0-9,]+", line.split(fn_substr)[0])
            # callgrind_annotate prints `value (pct%)` or `value` per column
            # Extract only the integer counts (skipping percentages inside parens)
            clean = re.sub(r"\([^)]*\)", "", line.split(fn_substr)[0])
            vals = [int(x.replace(",", "")) for x in re.findall(r"[0-9,]+", clean)]
            if len(vals) >= len(events):
                return dict(zip(events, vals[: len(events)]))
    raise RuntimeError(f"Function matching '{fn_substr}' not found in {out_file}")


def run_one(bin_path: str, wiki: str, regime: str, arm: str, start_b: int, end_b: int, ll_spec: str, tmp_dir: Path) -> dict[str, int]:
    out_file = tmp_dir / f"cg_{regime}_{arm}_{ll_spec.split(',')[0]}.out"
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={ll_spec}",
        f"--callgrind-out-file={out_file}",
        bin_path,
        "callgrind",
        wiki,
        regime,
        arm,
        str(start_b),
        str(end_b),
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    fn_key = "cg_walk_top3_target" if regime == "R3_top3gram" else "cg_walk_open_target"
    return parse_fn_stats(out_file, fn_key)


def main() -> None:
    if len(sys.argv) < 5:
        print("Usage: run_callgrind.py <bin> <wikidata.bz2> <start_blk> <end_blk> <out_tsv>")
        sys.exit(1)
    bin_path, wiki, start_b, end_b, out_tsv = (
        sys.argv[1],
        sys.argv[2],
        int(sys.argv[3]),
        int(sys.argv[4]),
        sys.argv[5],
    )
    tmp_dir = Path("/tmp/overlap_spelling_bench/cg")
    tmp_dir.mkdir(parents=True, exist_ok=True)

    regimes = ["R1_open16", "R2a_open4", "R2b_open2", "R3_top3gram"]
    arms = ["S0", "S1", "S2", "S3", "S4"]
    caches = [("L2_256K", "262144,4,64"), ("L3_2M", "2097152,16,64")]

    rows = ["regime\tcache\tarm\tIr\tDr\tD1mr\tDLmr\tDw\tD1mw\tDLmw\tDLmr_ratio"]
    for regime in regimes:
        for cname, ll_spec in caches:
            base_dlmr = None
            for arm in arms:
                st = run_one(bin_path, wiki, regime, arm, start_b, end_b, ll_spec, tmp_dir)
                dlmr = st.get("DLmr", 0)
                if base_dlmr is None:
                    base_dlmr = max(dlmr, 1)
                ratio = dlmr / base_dlmr
                line = (
                    f"{regime}\t{cname}\t{arm}\t{st.get('Ir', 0)}\t{st.get('Dr', 0)}\t"
                    f"{st.get('D1mr', 0)}\t{dlmr}\t{st.get('Dw', 0)}\t{st.get('D1mw', 0)}\t"
                    f"{st.get('DLmw', 0)}\t{ratio:.4f}"
                )
                rows.append(line)
                print(
                    f"{regime:<12} {cname:<7} {arm:<3} Ir={st.get('Ir',0):>11,} "
                    f"D1mr={st.get('D1mr',0):>9,} DLmr={dlmr:>9,} ({ratio:.4f}x) DLmw={st.get('DLmw',0):>8,}",
                    flush=True,
                )
    Path(out_tsv).parent.mkdir(parents=True, exist_ok=True)
    Path(out_tsv).write_text("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
