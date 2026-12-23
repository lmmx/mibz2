"""Measurement 1's frozen prediction, per worker: the step-5 projection (step5.py, frozen at
ef1670ce) broken out by worker and block and put per output byte, so that the i9's per-process
counts can be scored worker by worker. No projector option differs from step5.py's.

    python3 i9/predict_m1.py KLOGS INDEX.tsv OUT.tsv

KLOGS: TAG-BLOCK.dstl, Lackey logs of one worker's whole decode (recorder/kernel_trace.sh), as
step 5's. INDEX.tsv: recorder/distill_dump_driver.rs's stdout (id, crc, bytes out, sha256).
For n workers: `projectors cache --machine i9 --cores n --passes 2 --only front` on the first n
of step5.py's blocks, worker i on block i. Columns per worker: its line accesses served by DRAM
(the hardware analogue: LONGEST_LAT_CACHE.MISS, demand loads, RFOs and prefetches that miss L3),
its load lines that missed L3 (MEM_LOAD_RETIRED.L3_MISS counts retired load instructions, so
it is compared with the latency projector's DRAM-served loads, also given), and the run's DRAM
fills and writebacks shared out per worker (the step-5 figures 31,635 / 44,585 / 8,128 / 16,308
are the fills). n = 1: each block alone.
"""

import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
PROJ = HERE.parent / "projectors/target/release/projectors"
BLOCKS = [81, 83, 85, 87, 89, 91, 93]


def run(kind, logs, n):
    return subprocess.run(
        [PROJ, kind, "--machine", "i9", "--cores", str(n), "--passes", "2", "--only", "front", *map(str, logs)],
        capture_output=True, text=True, check=True,
    ).stdout


def main(klogs, index, out):
    size = {int(l.split("\t")[0]): int(l.split("\t")[2]) for l in Path(index).read_text().splitlines() if l and l[0].isdigit()}
    lines = [
        "# FROZEN before bench-distillate-i9 ran. Step 5's projection (i9 model, warm, n workers sharing L3, --only front) per worker:",
        "# dram_lines = the worker's line accesses served by DRAM; load_l3miss_lines = its load lines missing L3; dram_loads = load records",
        "# served by DRAM (latency projector, as step5.py's dram_lines); fills/writebacks = the run's DRAM fills and writebacks over n.",
        "tag\tn\tworker\tblock\tout_bytes\tdram_lines\tdram_lines_per_KB\tload_l3miss_lines\tdram_loads\trun_fills_per_worker\trun_writebacks_per_worker",
    ]
    for tag in ["059", "0510"]:
        cells = [[b] for b in BLOCKS] + [BLOCKS[:6], BLOCKS[:7]]
        for blocks in cells:
            n = len(blocks)
            logs = [Path(klogs) / f"{tag}-{b}.dstl" for b in blocks]
            c = run("cache", logs, n)
            fills, wbs = map(int, re.search(r"DRAM fills (\d+) lines .* writebacks (\d+) lines", c).groups())
            per = [l.split("\t") for l in c.splitlines() if "\tfront\t" in l]
            lat = run("latency", logs, n)
            dl = [int(l.split("\t")[6]) for l in lat.splitlines() if l.startswith("front\t")]
            for i, (b, f, d) in enumerate(zip(blocks, per, dl)):
                lines.append(
                    f"{tag}\t{n}\t{i}\t{b}\t{size[b]}\t{f[6]}\t{int(f[6]) / size[b] * 1e3:.3f}\t{f[10]}\t{d}\t{fills / n:.1f}\t{wbs / n:.1f}"
                )
            print(tag, blocks, fills / n, file=sys.stderr)
    Path(out).write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:4])
