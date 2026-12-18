"""Step 5: the release model of research/performance-model with its spill term (R4) replaced by
the cache and latency projectors' price, for the two releases R4 got wrong (0.5.1, 0.5.10).

    python3 step5.py KLOGS OUT.tsv [PROJECTOR OPTIONS...]

KLOGS holds Lackey logs of one worker's whole decode of a block (recorder/kernel_trace.sh), named
TAG-BLOCK.dstl (TAG 050, 051, 059, 0510), and TAG.err with each trace's instruction counts.

Price of a kernel at n workers, T_k(n): the n workers decode n different blocks at once on n
cores of the i9 model sharing its L3 (projectors latency --machine i9 --cores n --passes 2 --only
front: the traced decode alone, its second pass, so caches are warm with the worker's own
scratch and its neighbours'). Each worker's time is max(t_mem, t_ins): t_mem the latency
projector's memory-system estimate, t_ins the decode's instructions at four a cycle at 4.9 GHz
(the composition step 4 tested on the VM). T_k(n) is the mean over the n workers. A secondary
column uses t_mem + t_ins.

Everything else is the release model unchanged: its plans (R6), routes (R7), anchoring on the
predecessor's measured i9 cell, bounds (R1, R2) and detection bar (R8). Only the two mechanisms'
prices change:
- 0.5.10: W_new = W_old - B * (T_059(n) - T_0510(n)), n the plan's Open workers, B = 233 blocks;
- 0.5.1 at 10 and 20 threads: W_10 = W_8 - B * T_050(8) + B * T_051(10), W_8 from 0.5.0's own
  8 lazy workers measured, as the model's m_051 does.
"""

import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJ = HERE.parent / "projectors/target/release/projectors"
sys.path.insert(0, str(HERE.parent / "performance-model"))
import model  # noqa: E402

EXTRA = []  # projector options after OUT.tsv (post-hoc variants; the frozen run had none)

GHZ, WIDTH, B = 4.9, 4, 233
BLOCKS = [81, 83, 85, 87, 89, 91, 93, 95, 97, 99]


def instructions(klogs, tag):
    out = {}
    for line in (Path(klogs) / f"{tag}.err").read_text().splitlines():
        m = re.match(rf"{tag}-(\d+) records by stage .*instructions \[(\d+), (\d+),", line)
        if m:
            out[int(m.group(1))] = int(m.group(3))
    return out


def price(klogs, tag, n, cache={}):
    """mean per-worker (t_max, t_sum, t_mem, t_ins, dram_lines) in us, n workers sharing L3"""
    if (tag, n) in cache:
        return cache[(tag, n)]
    blocks = BLOCKS[:n]
    logs = [str(Path(klogs) / f"{tag}-{b}.dstl") for b in blocks]
    ins = instructions(klogs, tag)
    p = subprocess.run(
        [PROJ, "latency", "--machine", "i9", "--cores", str(n), "--passes", "2", "--only", "front", *EXTRA, *logs],
        capture_output=True, text=True, check=True,
    ).stdout
    est = [float(x) for x in re.findall(r"^estimate\t\d+ cycles \(([\d.]+) us", p, re.M)]
    dram = [int(l.split("\t")[6]) for l in p.splitlines() if l.startswith("front\t")]
    assert len(est) == n and len(dram) == n, p[:400]
    rows = []
    for b, tm, d in zip(blocks, est, dram):
        ti = ins[b] / WIDTH / GHZ / 1e3
        rows.append((max(tm, ti), tm + ti, tm, ti, d))
    r = tuple(sum(x[i] for x in rows) / n for i in range(5))
    cache[(tag, n)] = r
    return r


def main(klogs, out):
    prices = {}
    for tag, ns in [("050", [1, 8]), ("051", [1, 10]), ("059", [1, 6, 7]), ("0510", [1, 6, 7])]:
        for n in ns:
            prices[(tag, n)] = price(klogs, tag, n)

    def us_to_ms(x):
        return x * B / 1e3

    variant = {"max": 0, "sum": 1}

    def mechanisms(v):
        i = variant[v]

        def m_051(t, old, base, w, s, o, po, pn):
            if t < 10:
                return w, None, "plan and kernels unchanged at this count", ["none"]
            lazy8 = base[("0.5.0", 8)]
            w8 = lazy8["cpu_ms"] - lazy8["scan_ms"] - lazy8["other_ms"]
            w10 = w8 - us_to_ms(prices[("050", 8)][i]) + us_to_ms(prices[("051", 10)][i])
            b8 = model.bounds(8, "workers", 8, w8, lazy8["scan_ms"], lazy8["other_ms"])
            c = lazy8["wall_ms"] - max(b8.values())
            return w10, (c, "0.5.0@8 (workers family)"), "projector", ["projector i9"]

        def m_0510(t, old, base, w, s, o, po, pn):
            if po[2] != "open":
                return w, None, "Open does not run here", ["none"]
            n = po[1]
            d = us_to_ms(prices[("059", n)][i] - prices[("0510", n)][i])
            return w - d, None, f"projector, {n} workers", ["projector i9"]

        return {"0.5.1": m_051, "0.5.10": m_0510}

    base = model.baseline()
    lines = [
        ("# FROZEN before comparison. step5.py: the release model with R4 replaced by the projectors' price."
         if not EXTRA else f"# POST-HOC VARIANT, run after the comparison, not a prediction: projector options {' '.join(EXTRA)}"),
        "# Prices, us a full block a worker (mean over the n workers), i9 model, n workers sharing L3, warm:",
        "# tag\tn\tt_max\tt_sum\tt_mem\tt_ins\tdram_lines",
    ]
    for (tag, n), r in sorted(prices.items()):
        lines.append(f"# {tag}\t{n}\t" + "\t".join(f"{x:.1f}" for x in r))
    lines.append("release\tprevious\tthreads\tvariant\tplan_new\tW_old_ms\tW_new_ms\twall_ratio\tcpu_ratio\tcall\tR4_wall_ratio\tR4_cpu_ratio")
    r4 = {}
    for rel, prev in [("0.5.1", "0.5.0"), ("0.5.10", "0.5.9")]:
        for t in model.THREADS:
            p = model.predict(rel, prev, t, base)
            r4[(rel, t)] = (p["ratio"], p["cpu_ratio"])
    saved = dict(model.MECHANISMS)
    for v in ["max", "sum"]:
        model.MECHANISMS.update(mechanisms(v))
        for rel, prev in [("0.5.1", "0.5.0"), ("0.5.10", "0.5.9")]:
            delta = model.thresholds(rel)
            for t in model.THREADS:
                p = model.predict(rel, prev, t, base)
                call = model.classify(p["ratio"], delta[t])
                lines.append(
                    f"{rel}\t{prev}\t{t}\t{v}\t{p['plan_new']}\t{p['W_old_ms']}\t{p['W_new_ms']}\t{p['ratio']}\t{p['cpu_ratio']}\t{call}\t{r4[(rel, t)][0]}\t{r4[(rel, t)][1]}"
                )
        model.MECHANISMS.clear()
        model.MECHANISMS.update(saved)
    Path(out).write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    EXTRA.extend(sys.argv[3:])
    main(*sys.argv[1:3])
