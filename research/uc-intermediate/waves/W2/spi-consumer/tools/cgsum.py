"""Sum a cachegrind.out file per function and per ROI stage. usage: python3 cgsum.py CGFILE [--all]
Stages (functions are #[inline(never)] in kernel/src/main.rs, so each symbol holds its inlined callees):"""
import collections
import json
import re
import sys

STAGES = {
    "rle1": ["spi_rle1_scan", "visit_candidate", "rle_mask_avx2", "g1_star", "spi_edit"],
    "wire": ["open_wire", "wire_slow", "spi_wire", "spi_wire_fast", "open_patch"],
    "chase": ["chase::<14>", "chase::<15>", "chase::<16>", "chase::<17>", "chase::<18>"],
    "emit": ["emit_shipped", "spell_shipped_avx2", "copy_small_cold", "emit_b", "spell_b_avx2"],
    "evict": ["evict"],
}


def load(path):
    ev = None
    fn = None
    tot = collections.defaultdict(lambda: None)
    with open(path) as f:
        for line in f:
            if line.startswith("events:"):
                ev = line.split()[1:]
            elif line.startswith("fn="):
                fn = line[3:].strip()
            elif line[:1].isdigit():
                parts = line.split()
                vals = list(map(int, parts[1:]))
                vals += [0] * (len(ev) - len(vals))
                cur = tot[fn]
                tot[fn] = vals if cur is None else [a + b for a, b in zip(cur, vals)]
    return ev, dict(tot)


def stage_of(fn):
    for s, keys in STAGES.items():
        for k in keys:
            if fn.endswith("::" + k) or fn.endswith(">::" + k) or fn.split("::")[-1] == k or k in fn.split("::", 1)[-1] and fn.endswith(k):
                return s
    return None


def summarize(path):
    ev, tot = load(path)
    out = {s: [0] * len(ev) for s in STAGES}
    other = [0] * len(ev)
    for fn, v in tot.items():
        s = stage_of(fn)
        if s is None:
            other = [a + b for a, b in zip(other, v)]
        else:
            out[s] = [a + b for a, b in zip(out[s], v)]
    res = {s: dict(zip(ev, v)) for s, v in out.items()}
    res["other"] = dict(zip(ev, other))
    return res


if __name__ == "__main__":
    r = summarize(sys.argv[1])
    if "--all" in sys.argv:
        ev, tot = load(sys.argv[1])
        for fn, v in sorted(tot.items(), key=lambda kv: -kv[1][0])[:40]:
            print(f"{v[0]:>12} {stage_of(fn) or '-':6s} {fn}")
    print(json.dumps(r))
