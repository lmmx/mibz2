#!/usr/bin/env python3
"""Descriptive arithmetic on the returned bundle of bench-long-visit-pmu-i9 (readback; not a new measurement).

  readback_extra.py COUNTS.jsonl > extras.txt

Everything here is derived from the registered counts: cycle splits of the visit, cycles per mispredict,
the visit in short codes, fresh-page cycles per page and the x4 projections used in the journal. The
verdict and the twelve predictions come only from score.py (the frozen rule).
"""
import json, statistics, sys

recs = [json.loads(l) for l in open(sys.argv[1])][1:]
GHZ = 5.3
X4_VISITS, X4_PAGES, THREADS, API_MS, WARM_BEST_MS = 6_832_204, 838_800_784 / 4096, 10, 143.6, 94.49


def med(b, c, mode, s, ev):
    v = [r["counts"][ev] for r in recs if (r["build"], r["corpus"], r["mode"], r["stream"]) == (b, c, mode, s)
         and r["counts"] and r["counts"].get(ev) is not None]
    return statistics.median(v) if v else None


def reg(b, c, mode, s):
    return next(r["region"] for r in recs if (r["build"], r["corpus"], r["mode"], r["stream"]) == (b, c, mode, s))


for c in ("x1", "c00", "c07"):
    g = reg("default", c, "count-warm", "short")
    gr = reg("default", c, "count-warm", "real")
    V = gr["visits"] * gr["reps"]
    codes = g["codes"] * g["reps"]
    cyc = lambda s: med("default", c, "count-warm", s, "cycles")
    ins = lambda s: med("default", c, "count-warm", s, "instructions")
    mp = lambda s: med("default", c, "count-warm", s, "misp_all")
    pv = lambda f, a, z: (f(a) - f(z)) / V
    t_short = cyc("short") / codes
    real, floor, order, byt = pv(cyc, "real", "short"), pv(cyc, "sorted64", "short"), pv(cyc, "fix64", "sorted64"), pv(cyc, "real", "fix64")
    dm = pv(mp, "fix64", "sorted64")
    print(f"== {c} (blocks {g['blocks']}, visits {gr['visits']}, LONG bytes/visit {gr['long_bytes'] / gr['visits']:.1f})")
    print(f"  short code {t_short:.2f} cycles ({t_short / GHZ:.3f} ns), {ins('short') / codes:.2f} instr/code")
    print(f"  visit {real:.1f} cycles = {real / GHZ:.2f} ns = {real / t_short:.1f} short codes (stale unit: 14.1 ns, 27 codes)")
    print(f"  split (cycles/visit): floor {floor:.1f} [{pv(ins, 'sorted64', 'short'):.1f} instr, IPC {pv(ins, 'sorted64', 'short') / floor:.2f}]"
          f" + ordering {order:.1f} [same instructions] + bytes {byt:.1f} = {floor + order + byt:.1f}")
    print(f"  shares: floor {floor / real:.2f}, ordering {order / real:.2f}, bytes {byt / real:.2f}")
    print(f"  mispredicts fix64-sorted64 {dm:.3f}/visit -> {order / dm:.1f} cycles each (registered 17)")
    print(f"  whole visit, x4 CPU {X4_VISITS * real / GHZ * 1e-6:.1f} ms = {X4_VISITS * real / GHZ * 1e-6 / THREADS:.2f} ms wall at 10 threads"
          f" = {X4_VISITS * real / GHZ * 1e-6 / THREADS / API_MS:.3f} of fresh api {API_MS} ms, {X4_VISITS * real / GHZ * 1e-6 / THREADS / WARM_BEST_MS:.3f} of warm best {WARM_BEST_MS} ms")
    for name, cy in (("ordering (tight ceiling)", order), ("ordering + bytes (looser)", order + byt)):
        w = X4_VISITS * cy / GHZ * 1e-6 / THREADS
        print(f"  {name}: {w:.2f} ms wall = {w / API_MS:.3f} of fresh api")
    # fresh pages
    ks = {}
    for s in ("short", "real", "long"):
        f = reg("default", c, "count-fresh", s)
        pages = f["out_bytes"] * f["reps"] / 4096
        ks[s] = (med("default", c, "count-fresh", s, "cycles:k") / pages, med("default", c, "count-fresh", s, "cycles:u") / pages, pages / f["reps"])
    f = reg("default", c, "count-fresh", "real")
    wu = med("default", c, "count-warm", "real", "cycles:u") / gr["reps"]
    fu = med("default", c, "count-fresh", "real", "cycles:u") / f["reps"]
    kk = ks["real"][0]
    print(f"  fresh kernel cycles/page: short {ks['short'][0]:.0f}, real {kk:.0f}, long {ks['long'][0]:.0f}  ({kk / GHZ / 1e3:.3f} us/page)")
    print(f"  real: warm user {wu / ks['real'][2]:.0f} cycles/page vs fresh user {fu / ks['real'][2]:.0f} -> fresh adds {(fu - wu) / ks['real'][2]:.0f} user cycles/page")
    kern = X4_PAGES * kk / GHZ * 1e-6
    user = X4_PAGES * (fu - wu) / ks["real"][2] / GHZ * 1e-6
    print(f"  x4 output {X4_PAGES:.0f} pages: kernel {kern:.0f} ms CPU = {kern / THREADS:.1f} ms wall at perfect 10-way scaling ({kern / THREADS / API_MS:.3f} of api);"
          f" fresh user excess {user:.0f} ms CPU = {user / THREADS:.1f} ms wall")
    print(f"  (the same single-thread bytes through the visit stream: {kk / 4096 * gr['long_bytes'] / gr['visits'] / GHZ:.1f} ns of kernel per visit on top of the visit's {real / GHZ:.1f} ns)")
print("== #3895 cross-check (arithmetic on its journal): 231-254 ms system CPU per call over %.0f pages = %.2f-%.2f us/page at 10 threads" % (X4_PAGES, 231e3 / X4_PAGES, 254e3 / X4_PAGES))
