#!/usr/bin/env python3
"""Readback arithmetic that is not part of the frozen rule (printed beside the scorer's output, never deciding):
counter enabled time, rep spread of the deciding cells, the accounting chain from the PMU split's single-core price to the
in-situ call's kernel CPU, DRAM traffic per page and against the highest rate seen, and the weak mapping effect.

  readback_extra.py counts.jsonl            (run with python3 -I)
"""
import json, statistics, sys
sys.argv = sys.argv[:2]
exec(open(__file__.replace("readback_extra.py", "score.py")).read().split('if __name__')[0])

meta, recs = load(sys.argv[1])
d = Data(meta, recs)
print("== instrument checks")
mins = {}
for (c, g), v in d.en.items():
    mins[g] = min(mins.get(g, 100.0), v)
print("  counter enabled% minimum per group:", {k: round(v, 1) for k, v in mins.items()}, "(100 = no multiplexing)")
print(f"  failed jobs {d.failed}; max load1 {max(d.load):.2f}; AnonHugePages max {d.huge_kb} kB; symbols {meta['host']['symbols']}; sample period {meta.get('sample_cycles')}")
for c in ("micro-w10-shared-fresh-p4500", "micro-w10-shared-populated-p4500", "micro-w10-separate-fresh-p4500", "micro-w10-shared-fresh-p0", "micro-w10-shared-populated-p0"):
    w = d.wall_ms(c)
    print(f"  {c}: reps {len(w)} wall ms min {min(w):.1f} median {med(w):.1f} max {max(w):.1f}")
ins = d.wall_ms("insitu-10")
print(f"  insitu-10: reps {len(ins)} call ms {sorted(round(x, 1) for x in ins)}")

print("== accounting chain: kernel CPU of a fresh x4 call, ms (cycles / clock)")
PAGES = 204786
S = kappa_upsilon(d, 1, "shared", 0)
W1 = kappa_upsilon(d, 1, "shared", BURST)
W10 = kappa_upsilon(d, 10, "shared", BURST)
ins = "insitu-10"
kin, ft, fl, ku = d.ev(ins, "priv", "cycles:k"), d.ev(ins, "priv", "minor-faults"), d.ev(ins, "priv", "task-clock"), d.ev(ins, "priv", "cycles:u")
ghz_in = (kin + ku) / (fl * 1e6)
rows = [
    ("PMU split single core (#3877: 3,100 cycles/page at 5.3 GHz)", PAGES * 3100 / 5.3e9 * 1e3),
    (f"this run W=1 unpaced (kappa {S['kappa']:.0f} at {S['ghz']:.2f} GHz)", PAGES * S["kappa"] / (S["ghz"] * 1e9) * 1e3),
    (f"this run W=1 burst (kappa {W1['kappa']:.0f} at {W1['ghz']:.2f} GHz)", PAGES * W1["kappa"] / (W1["ghz"] * 1e9) * 1e3),
    (f"this run W=10 burst (kappa {W10['kappa']:.0f} at {W10['ghz']:.2f} GHz)", PAGES * W10["kappa"] / (W10["ghz"] * 1e9) * 1e3),
    (f"in-situ call ({ft:.0f} faults x {kin / ft:.0f} cycles at {ghz_in:.2f} GHz)", kin / (ghz_in * 1e9) * 1e3),
]
prev = None
for name, ms in rows:
    print(f"  {ms:7.1f} ms CPU{'' if prev is None else f' ({ms - prev:+6.1f})'}  {name}")
    prev = ms
extra_f = ft - PAGES
print(f"  in-situ faults beyond the output's pages: {extra_f:.0f} ({100 * extra_f / PAGES:.1f}%): {extra_f * W10['kappa'] / (ghz_in * 1e9) * 1e3:.1f} ms CPU at kappa(c*)")
rest = kin - W10["kappa"] * ft
print(f"  kernel cycles beyond faults x kappa(c*): {rest / 1e6:.0f} M cycles = {rest / (ghz_in * 1e9) * 1e3:.0f} ms CPU = {rest / (ghz_in * 1e9) / 10 * 1e3:.1f} ms of ten-way wall (the scorer's A)")
print(f"  per-page kernel + user cycles, burst: W=1 {W1['kappa'] + W1['upsilon']:.0f}, W=10 {W10['kappa'] + W10['upsilon']:.0f} (kernel rises {W10['kappa'] - W1['kappa']:.0f}, user falls {W1['upsilon'] - W10['upsilon']:.0f})")
print(f"  rusage system CPU of the in-situ call {med([x['st_us'] for x in d.t[ins]]) / 1000:.0f} ms; perf kernel cycles / clock {kin / (ghz_in * 1e9) * 1e3:.0f} ms")

print("== per page with the spin taken out of the user cycles (paced shared cells; spin_us x clock)")
for w in (1, 4, 10):
    for pg in ("fresh", "populated"):
        c = cell(w, "shared", pg, BURST)
        spin = med([r["spin_us"] for r in d.t[c]])
        pages = d.pages(c)
        k, u, tc = d.ev(c, "priv", "cycles:k"), d.ev(c, "priv", "cycles:u"), d.ev(c, "priv", "task-clock")
        f = (k + u) / (tc * 1e6)
        sc = spin * 1e-6 * f * 1e9
        print(f"  W={w:2} {pg:9}: kernel {k / pages:5.0f}  copy {(u - sc) / pages:5.0f}  spin {sc / pages:6.0f}  clock {f:.2f} GHz")
print("== DRAM traffic per page and against the ceiling (whole-machine IMC bytes in the bracket)")
top = max(x[2] for x in (imc_rate(d, c) for c in d.imc if c.startswith("micro")) if x and x[2])
for c in ("micro-w10-shared-fresh-p0", "micro-w10-shared-populated-p0", "micro-w10-shared-fresh-p4500", "micro-w10-shared-populated-p4500"):
    r = imc_rate(d, c)
    pg = d.pages(c)
    print(f"  {c}: {(r[0] + r[1]) / pg / 1024:.2f} KiB/page ({r[0] / pg / 1024:.2f} read, {r[1] / pg / 1024:.2f} write), {r[2] / 1e9:.1f} GB/s = {100 * r[2] / top:.0f}% of the highest rate seen ({top / 1e9:.1f} GB/s)")
fr, po = imc_rate(d, "micro-w10-shared-fresh-p0"), imc_rate(d, "micro-w10-shared-populated-p0")
print(f"  838 MB output at the ceiling: fresh {(fr[0] + fr[1]) / top * 1e3:.1f} ms, populated {(po[0] + po[1]) / top * 1e3:.1f} ms; unpaced W=10 walls {med(d.wall_ms('micro-w10-shared-fresh-p0')):.1f} and {med(d.wall_ms('micro-w10-shared-populated-p0')):.1f} ms")

print("== mapping effect (shared minus separate), W=10 burst")
a, b = excess(d, 10, "shared", BURST, boot=2000), excess(d, 10, "separate", BURST, boot=2000)
print(f"  E shared {a[2]:.2f} ms [{a[3][0]:.2f}, {a[3][1]:.2f}], E separate {b[2]:.2f} ms [{b[3][0]:.2f}, {b[3][1]:.2f}]; F {a[0]:.1f} vs {b[0]:.1f} ms; kappa {kappa_upsilon(d, 10, 'shared', BURST)['kappa']:.0f} vs {kappa_upsilon(d, 10, 'separate', BURST)['kappa']:.0f}")
print("== the frozen verdict's margins")
E, F = a[2], a[0]
q = (kin / ft) / W10["kappa"]
A = (kin - W10["kappa"] * ft) / (ghz_in * 1e9) / 10 * 1e3
print(f"  E {E:.2f} ms vs TAU {TAU_MS}; q {q:.3f} vs 1.25; A {A:.2f} ms vs BAR {BAR_MS:.2f}; F {F:.1f} ms = {100 * F / FRESH_API_MS:.1f}% of {FRESH_API_MS}; F + A = {F + A:.1f} ms = {100 * (F + A) / FRESH_API_MS:.1f}%")
