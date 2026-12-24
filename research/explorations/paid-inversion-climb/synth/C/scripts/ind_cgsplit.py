#!/usr/bin/env python3
"""ind_cgsplit.py (INV1 induction): split the shipped Open construction's callgrind self costs
(Ir, Bcm) by source line range into arena build, elimination and seal, per capture block.

Reads the existing callgrind outputs of the base arm (captures/callgrind.md; pin 10ffe9de12b6):
    /home/user/scratch/pic/calib/cg-b{1,51,379}.out
through `callgrind_annotate --auto=yes --context=0` (no build, no rerun). Counts are deterministic
instruction and simulated-mispredict counts, a screening aid for per-unit work ratios only.

    python3 ind_cgsplit.py
"""
import re
import subprocess

CAL = "/home/user/scratch/pic/calib"
BLOCKS = {"b1": dict(steps=11215, strips=3448, nodes=7786, final=3158),
          "b51": dict(steps=12079, strips=2611, nodes=6971, final=4275),
          "b379": dict(steps=18482, strips=4192, nodes=10861, final=6077)}
# source line ranges at pin 10ffe9de12b6 (src/open/endpoint/out_scratch_flat.rs, src/open/endpoint.rs)
RANGES = {
    "arena": [("out_scratch_flat.rs", 540, 631), ("out_scratch_flat.rs", 1596, 1662),
              ("out_scratch_flat.rs", 20, 40)],          # flat_atom
    "elim": [("out_scratch_flat.rs", 1763, 1800), ("out_scratch_flat.rs", 2040, 2245),
             ("out_scratch_flat.rs", 2640, 2760)],        # bm8 kernel, NarrowArena, put_cold_bm8 + copy
    "seal": [("out_scratch_flat.rs", 700, 880), ("out_scratch_flat.rs", 41, 200)],
    "links(endpoint.rs:34-60)": [("endpoint.rs", 34, 60)],
    "assign_bottom(endpoint.rs)": [("endpoint.rs", 225, 300)],
}


def parse(block):
    out = subprocess.run(["callgrind_annotate", "--auto=yes", "--context=0", "--show=Ir,Bc,Bcm",
                          f"{CAL}/cg-{block}.out"], capture_output=True, text=True).stdout
    cur, line, acc = None, None, {}
    num = r"([\d,]+|\.)"
    pat = re.compile(r"^\s*" + num + r"(?:\s+\([^)]*\))?\s+" + num + r"(?:\s+\([^)]*\))?\s+" + num +
                     r"(?:\s+\([^)]*\))?\s(.*)$")
    for t in out.splitlines():
        m = re.match(r"-- Auto-annotated source: (.*)", t)
        if m:
            cur = m.group(1).rsplit("/", 1)[-1]
            continue
        m = re.match(r"-- line (\d+) -", t)
        if m:
            line = int(m.group(1))
            continue
        m = pat.match(t)
        if m and cur and line is not None:
            if m.group(4).strip().startswith("=>"):
                continue                      # inclusive cost of a call: not self cost
            v = [0 if g == "." else int(g.replace(",", "")) for g in m.groups()[:3]]
            a = acc.setdefault((cur, line), [0, 0, 0])
            for i in range(3):
                a[i] += v[i]
    return acc


def main():
    for b, c in BLOCKS.items():
        acc = parse(b)
        print(f"x1-{b}: steps {c['steps']} strips {c['strips']} nodes {c['nodes']}")
        for name, rs in RANGES.items():
            ir = sum(v[0] for (f, l), v in acc.items() for (ff, lo, hi) in rs if f == ff and lo <= l <= hi)
            bcm = sum(v[2] for (f, l), v in acc.items() for (ff, lo, hi) in rs if f == ff and lo <= l <= hi)
            print(f"   {name:28s} Ir {ir:>9,}  Bcm {bcm:>6,}  Ir/strip {ir / c['strips']:7.1f}  "
                  f"Ir/step {ir / c['steps']:6.1f}  Bcm/strip {bcm / c['strips']:.3f}  Bcm/step {bcm / c['steps']:.3f}")


if __name__ == "__main__":
    main()
