#!/usr/bin/env python3
"""Core projector per i9 stage against bench-stage-counters-i9 (1t, default build, median).

    calibrate.py PROJECTORS BIN PROFILE STAGES SUMMARY_TSV OUT_BYTES

Predicted cycles of a stage: the sum over its functions' hot loops of profile trips x
cycles/iter (core only: loads are L1 hits), per output byte of one corpus copy; predicted
instructions likewise from instructions/iter. The i9 figures are per output byte of
Wikidata x4, the same bytes four times.
"""
import collections
import subprocess
import sys

exe, binary, prof, stages, summary, out_bytes = sys.argv[1:7]
out_bytes = float(out_bytes)
pred_c = collections.defaultdict(float)
pred_i = collections.defaultdict(float)
loops = collections.defaultdict(list)
for line in open(stages):
    if line.startswith("#") or not line.strip():
        continue
    st, sym = line.rstrip("\n").split("\t")
    r = subprocess.run([exe, "core", "--tsv", "--branch-probs", prof, binary, sym], capture_output=True, text=True)
    if r.returncode:
        loops[st].append(f"{sym}: absent")
        continue
    for row in r.stdout.splitlines()[1:]:
        w = row.split("\t")
        heat, est, ipi = float(w[21]), float(w[11]), float(w[4])
        pred_c[st] += heat * est
        pred_i[st] += heat * ipi
        loops[st].append(f"{w[0].split('::')[-1]}@{w[2]} {heat:.0f}x{est:.1f} [{w[12]}]")
meas = {}
for line in open(summary):
    w = line.rstrip("\n").split("\t")
    if w[0] == "default" and w[1] == "1t":
        meas[w[4]] = dict(cpb=float(w[15]), ipb=float(w[11]), ipc=float(w[16]), be=w[24], bs=w[22])
print("stage\ti9_cyc/B\tcore_cyc/B\tratio\ti9_insn/B\tcore_insn/B\tcoverage\ti9_IPC\tcore_IPC\ti9_bad_spec%\ti9_backend%")
for st in [s for s in meas if s in pred_c]:
    m = meas[st]
    c, i = pred_c[st] / out_bytes, pred_i[st] / out_bytes
    print(f"{st}\t{m['cpb']:.3f}\t{c:.3f}\t{c / m['cpb']:.2f}\t{m['ipb']:.3f}\t{i:.3f}\t{i / m['ipb']:.2f}\t{m['ipc']:.2f}\t{(i / c if c else 0):.2f}\t{m['bs']}\t{m['be']}")
print()
for st, ls in loops.items():
    print(f"# {st}: " + "; ".join(ls))
