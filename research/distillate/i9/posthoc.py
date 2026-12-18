"""After bench-distillate-i9: measurement 2's curve into the projectors as a load-dependent L3
(and DRAM) latency, and step 5's projection of 0.5.1 and 0.5.10 rerun with it. POST-HOC: the
curve was measured after step 5 was frozen; nothing here is a prediction.

    python3 i9/posthoc.py RUN_DIR KLOGS OUT_PREFIX [BUILD]
    python3 i9/posthoc.py walk RUN_DIR DUMPS SOURCE OUT.tsv [BUILD]

The rule fixed before the data (i9/README.md, measurement 2): the projector's own latencies
scaled by the measured ratio to k = 1 busy core, the median at 2 MiB for L3 (65 cycles =
13.27 ns at 4.9 GHz) and at 64 MiB for DRAM (80 ns), read at the run's number of busy cores
(the `--cores` of each step-5 price, `--busy` by default). BUILD (default `default`) names the
build whose probe is used. Writes OUT_PREFIX-curve.tsv and OUT_PREFIX-{l3,l3dram,l3dram-prefetch,prefetch}.tsv (step5.py
outputs for the L3 curve alone, both curves, both with the stream prefetcher, the prefetcher alone,
and both curves read at a rate-matched number of busy cores), and OUTPUT_PREFIX-m1-cycles.tsv
(measurement 1 in cycles and instructions a decode, and IMC reads and writes a decode).

The rate-matched variant: a probe loader makes ~530 M L3 references a second, a decoding worker
~293 M (measurement 1, llc_ref over decode time), so k decoding workers are read from the curve
at 1 + (k - 1) * 293 / 530 busy cores.
"""

import importlib.util
import re
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
L3_NS, DRAM_NS = 65.0 / 4.9, 80.0


def curve(run, build):
    out = {}
    for k in (1, 2, 4, 6, 8, 10):
        text = (Path(run) / "m2" / f"{build}-k{k}-probe.tsv").read_text()
        ghz = float(re.search(r"# clock: ([\d.]+) GHz", text).group(1))
        med = {int(l.split("\t")[0]) >> 10: float(l.split("\t")[2]) for l in text.splitlines() if l[:1].isdigit()}
        out[k] = (ghz, med[2048], med[65536], med[128], med[1024], med[4096])
    return out


RATE = 293 / 530  # a decoding worker's L3 references a second over a probe loader's (measurement 1 / 2)


def interp(c, i, x):
    ks = sorted(c)
    for a, b in zip(ks, ks[1:]):
        if a <= x <= b:
            return c[a][i] + (c[b][i] - c[a][i]) * (x - a) / (b - a)
    return c[ks[-1]][i]


def m1_cycles(run):
    spec = importlib.util.spec_from_file_location("score", Path(__file__).resolve().parent / "score.py")
    sc = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sc)
    d = Path(run) / "m1"
    rx = re.compile(r"^(\w+)-(\d+)-n(\d)-r(\d+)-d([\d.]+)-w(\d+)-b(\d+)\.perf$")
    raw = {}
    for p in d.glob("*.perf"):
        b, t, n, r, dur, w, blk = rx.match(p.name).groups()
        raw[(b, t, int(n), int(r), dur != "0", int(w), int(blk))] = (sc.perf(p), sc.outline(p.with_suffix(".out")))
    idle = {}
    for line in (d / "idle.imc").read_text().splitlines():
        f = line.split(",")
        if len(f) >= 3 and "uncore_imc/data_" in f[2]:
            key = "r" if "reads" in f[2] else "w"
            idle[key] = idle.get(key, 0.0) + float(f[0]) * {"MiB": 2**20, "GiB": 2**30, "KiB": 2**10}.get(f[1], 1) / 5.0
    cell = {}
    for (b, t, n, r, counted, w, blk), (c, o) in raw.items():
        if counted:
            c0 = raw[(b, t, n, r, False, w, blk)][0]
            k = o["decodes"]
            cell.setdefault((b, t, n, r), []).append(
                {e: (c[e] - c0.get(e, 0.0)) / k for e in ("cycles", "instructions", "llc_ref")} | {"us": o["seconds"] / k * 1e6, "k": k}
            )
    out = ["# POST-HOC from bench-distillate-i9 measurement 1: per decode, mean over the n workers, median over reps",
           "# imc_* = uncore IMC data reads / writes in 64-byte lines a decode, idle rate removed (n > 1 only)",
           "build\ttag\tn\tus_decode\tMcycles\tGHz\tMinstructions\tipc\tllc_ref_M_per_s\timc_read_lines\timc_write_lines"]
    for (b, t, n) in sorted({k[:3] for k in cell}, key=lambda x: (x[0], x[1], x[2])):
        rows = []
        for r in sorted({k[3] for k in cell if k[:3] == (b, t, n)}):
            ws = cell[(b, t, n, r)]
            m = {e: statistics.fmean(x[e] for x in ws) for e in ("cycles", "instructions", "llc_ref", "us")}
            imc = {"r": float("nan"), "w": float("nan")}
            f = list(d.glob(f"{b}-{t}-n{n}-r{r}-d*.imc"))
            if f and n > 1:
                dur = float(re.search(r"-d([\d.]+)\.imc$", f[0].name).group(1))
                tot = {"r": 0.0, "w": 0.0}
                for line in f[0].read_text().splitlines():
                    g = line.split(",")
                    if len(g) >= 3 and "uncore_imc/data_" in g[2]:
                        tot["r" if "reads" in g[2] else "w"] += float(g[0]) * {"MiB": 2**20, "GiB": 2**30, "KiB": 2**10}.get(g[1], 1)
                for key in imc:
                    imc[key] = (tot[key] - idle[key] * dur) / 64 / sum(x["k"] for x in ws)
            rows.append(m | {"ir": imc["r"], "iw": imc["w"]})
        med = {e: statistics.median(x[e] for x in rows) for e in rows[0]}
        out.append(f"{b}\t{t}\t{n}\t{med['us']:.1f}\t{med['cycles'] / 1e6:.3f}\t{med['cycles'] / med['us'] / 1e3:.3f}\t{med['instructions'] / 1e6:.3f}"
                   f"\t{med['instructions'] / med['cycles']:.2f}\t{med['llc_ref'] / med['us']:.0f}\t{med['ir']:.0f}\t{med['iw']:.0f}")
    return out


def main(run, klogs, prefix, build="default"):
    Path(f"{prefix}-m1-cycles.tsv").write_text("\n".join(m1_cycles(run)) + "\n")
    c = curve(run, build)
    l3 = ",".join(f"{k}:{L3_NS * v[1] / c[1][1]:.3f}" for k, v in c.items())
    dram = ",".join(f"{k}:{DRAM_NS * v[2] / c[1][2]:.3f}" for k, v in c.items())
    l3r = ",".join(f"{k}:{L3_NS * interp(c, 1, 1 + (k - 1) * RATE) / c[1][1]:.3f}" for k in c)
    dramr = ",".join(f"{k}:{DRAM_NS * interp(c, 2, 1 + (k - 1) * RATE) / c[1][2]:.3f}" for k in c)
    lines = [
        f"# POST-HOC: bench-distillate-i9 {Path(run).name}, build {build}: median load latency (ns) against busy cores k, and the projector inputs",
        f"# --l3-ns {l3}",
        f"# --dram-ns {dram}",
        "k\tclock_GHz\tns_128KiB\tns_1MiB\tns_2MiB\tns_4MiB\tns_64MiB\tl3_ratio\tdram_ratio\tl3_cycles_ratio",
    ]
    for k, (ghz, l2m, d, a, b, e) in c.items():
        lines.append(f"{k}\t{ghz:.3f}\t{a:.2f}\t{b:.2f}\t{l2m:.2f}\t{e:.2f}\t{d:.2f}\t{l2m / c[1][1]:.3f}\t{d / c[1][2]:.3f}\t{l2m * ghz / (c[1][1] * c[1][0]):.3f}")
    Path(f"{prefix}-curve.tsv").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    variants = (
        ("l3", ["--l3-ns", l3]),
        ("l3dram", ["--l3-ns", l3, "--dram-ns", dram]),
        # measurement 1 found DRAM-served loads ~7x fewer than the model's: the stream prefetcher
        ("l3dram-prefetch", ["--l3-ns", l3, "--dram-ns", dram, "--prefetch", "stream"]),
        ("prefetch", ["--prefetch", "stream"]),
        ("l3dram-rate", ["--l3-ns", l3r, "--dram-ns", dramr]),
    )
    for name, extra in variants:
        subprocess.run([sys.executable, str(HERE / "step5.py"), klogs, f"{prefix}-{name}.tsv", *extra], check=True, capture_output=True)
        print(f"{prefix}-{name}.tsv")


def walk(run, dumps, source, out, build="default"):
    """Measurement 3's prediction (i9/predict.py) rerun with both measured curves: POST-HOC."""
    spec = importlib.util.spec_from_file_location("predict", Path(__file__).resolve().parent / "predict.py")
    pr = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(pr)
    c = curve(run, build)
    extra = ["--l3-ns", ",".join(f"{k}:{L3_NS * v[1] / c[1][1]:.3f}" for k, v in c.items()),
             "--dram-ns", ",".join(f"{k}:{DRAM_NS * v[2] / c[1][2]:.3f}" for k, v in c.items())]
    run_ = subprocess.run

    def with_curve(cmd, *a, **kw):
        return run_([*cmd, *extra] if cmd[:2] == [pr.PROJ, "latency"] else cmd, *a, **kw)

    pr.subprocess.run = with_curve
    pr.main(dumps, source, out)
    text = Path(out).read_text().replace("# FROZEN before the walk was timed on the i9", f"# POST-HOC, with {' '.join(extra)}; not a prediction. Was: FROZEN before the walk was timed on the i9", 1)
    Path(out).write_text(text)


if __name__ == "__main__":
    if sys.argv[1] == "walk":
        walk(*sys.argv[2:])
    else:
        main(*sys.argv[1:])
