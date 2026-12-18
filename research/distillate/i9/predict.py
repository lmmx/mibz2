"""Measurement 3's frozen prediction: Open's settled walk time per block on the i9-10900K model,
at 1 worker and at 10, by the method step 4 tested on the VM (results/prediction-vm-walk.tsv),
with the i9's parameters and nothing fitted to i9 data.

    python3 i9/predict.py DUMPS SOURCE OUT.tsv

DUMPS holds blockID.walk and blockID.out from recorder/distill_dump_driver.rs (`all`). Per block:
- t_mem: `projectors latency --machine i9 --passes 2` (warm), alone for 1 worker; for 10
  workers, the Open blocks in file order in groups of ten, one log a core, sharing the L3
  (`--cores 10`; the last group is smaller);
- t_ins: the real walk's instructions, 4.857 a record (Lackey, block 85 at 9a5bb2f5, the same
  code as this commit's), at four a cycle and 4.9 GHz;
- prediction = max(t_mem, t_ins); upper = t_mem + t_ins (no overlap);
- secondary = prediction + 46 us: the fixed per-output-byte cost step 4 found the VM's
  prediction missing (65 us at 3.5 GHz), moved to 4.9 GHz by the clock ratio. Labelled
  secondary: it carries one VM-fitted number, none fitted on the i9.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
DIST = HERE / "target/release/distillate"
PROJ = HERE.parent / "projectors/target/release/projectors"
GHZ, WIDTH, PER_RECORD = 4.9, 4, 4.857
FIXED_US = 65.0 * 3.5 / 4.9
GROUP = 10


def record(dumps, source, b, log):
    w = Path(dumps) / f"block{b}.walk"
    r = subprocess.run([DIST, "walk", w, Path(dumps) / f"block{b}.out", log, source], capture_output=True, text=True, check=True)
    f = r.stdout.split("\t")
    return int(f[2]), int(f[12])  # m, records


def latency(logs, cores):
    p = subprocess.run(
        [PROJ, "latency", "--machine", "i9", "--passes", "2", "--cores", str(cores), *map(str, logs)],
        capture_output=True, text=True, check=True,
    ).stdout
    est = [float(x) for x in re.findall(r"^estimate\t\d+ cycles \(([\d.]+) us", p, re.M)]
    span = [float(x) for x in re.findall(r"^span\t\d+ loads, \d+ cycles \(([\d.]+) us\)", p, re.M)]
    assert len(est) == len(logs) == len(span), p[:400]
    return est, span


def main(dumps, source, out):
    blocks = sorted(int(p.stem[5:]) for p in Path(dumps).glob("block*.walk"))
    rows = {}
    with tempfile.TemporaryDirectory() as tmp:
        for g in range(0, len(blocks), GROUP):
            group = blocks[g : g + GROUP]
            logs, meta = [], []
            for b in group:
                log = Path(tmp) / f"b{b}.dstl"
                meta.append(record(dumps, source, b, log))
                logs.append(log)
            ten, _ = latency(logs, len(logs))
            for b, log, (m, recs), t10 in zip(group, logs, meta, ten):
                (t1,), (span,) = latency([log], 1)
                rows[b] = (m, recs, span, t1, t10)
            for log in logs:
                log.unlink()
            print(f"{g + len(group)} of {len(blocks)}", file=sys.stderr)
    lines = [
        "# FROZEN before the walk was timed on the i9 (bench-distillate-i9, measurement 3). Prediction of Open's settled walk time per block on the",
        "# i9-10900K model (4.9 GHz; L1 5, L2 14, L3 65 cycles, DRAM 80 ns; 12 fill buffers), inputs warm (projectors latency --machine i9 --passes 2).",
        f"# t_ins: {PER_RECORD} instructions a record (Lackey, block 85) at {WIDTH} a cycle and {GHZ} GHz. prediction = max(t_mem, t_ins); upper = t_mem + t_ins.",
        f"# w10: the Open blocks in file order in groups of {GROUP}, one walk a core, sharing the L3 (--cores 10). secondary = prediction + {FIXED_US:.1f} us",
        "# (step 4's VM fixed-cost miss, 65 us at 3.5 GHz, at 4.9 GHz). Nothing here was fitted on the i9.",
        "block\tm\trecords\tspan_us\tt_ins_us\tw1_t_mem_us\tw1_prediction_us\tw1_upper_us\tw1_secondary_us\tw10_t_mem_us\tw10_prediction_us\tw10_upper_us\tw10_secondary_us",
    ]
    for b, (m, recs, span, t1, t10) in sorted(rows.items()):
        ti = recs * PER_RECORD / WIDTH / GHZ / 1e3
        p1, p10 = max(t1, ti), max(t10, ti)
        lines.append(
            f"{b}\t{m}\t{recs}\t{span:.1f}\t{ti:.1f}\t{t1:.1f}\t{p1:.1f}\t{t1 + ti:.1f}\t{p1 + FIXED_US:.1f}\t{t10:.1f}\t{p10:.1f}\t{t10 + ti:.1f}\t{p10 + FIXED_US:.1f}"
        )
    n = len(rows)
    mean = lambda i: sum(float(l.split("\t")[i]) for l in lines[6:]) / n  # noqa: E731
    lines.append(
        f"# mean over {n} blocks: t_ins {mean(4):.1f}; w1 t_mem {mean(5):.1f} prediction {mean(6):.1f} upper {mean(7):.1f} secondary {mean(8):.1f}; "
        f"w10 t_mem {mean(9):.1f} prediction {mean(10):.1f} upper {mean(11):.1f} secondary {mean(12):.1f}"
    )
    Path(out).write_text("\n".join(lines) + "\n")
    print(lines[-1])


if __name__ == "__main__":
    main(*sys.argv[1:4])
