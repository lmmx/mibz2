"""Correction 2's input: the closed-queue L3 fitted to measurement 2's probe curve (i9 run
run-20261218T105848Z, m2). Calibration on measurement 2 only; nothing scored is used.

    python3 -I fit_queue.py RUN_DIR [BUILD]   ->  L0 and S (ns) for `projectors --l3-queue L0:S`

At k busy cores the probe chases one chain through 2 MiB on core 0 while k - 1 loaders each
chase eight chains through 1.5 MiB (`distillate load 1536`). The requests in flight at the L3
are counted by Little's law: a chain spends the share f*L / (f*L + (1-f)*L2) of its time
waiting on the L3, f being the share of its loads that miss a 256 KiB L2 (random chase: 1 -
256/1536 for a loader, 1 - 256/2048 for the probe), L its L3 latency and L2 = 14 cycles at the
k's clock. N_k = 8 (k - 1) w_loader + w_probe, each loader's w at the loaders' own measured
ns a load, the probe's at its median. Fit: L(N) by exact mean-value analysis of one delay (L0)
and one queueing server (S a request), least squares on relative error of the probe's 2 MiB
median over k = 1, 2, 4, 6, 8, 10, grid 0.01 ns in L0 and 0.001 ns in S.
"""

import re
import sys
from pathlib import Path

KS = (1, 2, 4, 6, 8, 10)


def mva(n, l0, s):
    n = max(n, 1.0)
    lo = int(n)
    q, r, at_lo = 0.0, s, l0 + s
    for k in range(1, lo + 2):
        r = s * (1 + q)
        q = k / (l0 + r) * r
        if k == lo:
            at_lo = l0 + r
    return at_lo + (l0 + r - at_lo) * (n - lo)


def share(f, l3, l2):
    return f * l3 / (f * l3 + (1 - f) * l2)


def points(run, build):
    out = []
    for k in KS:
        text = (Path(run) / "m2" / f"{build}-k{k}-probe.tsv").read_text()
        ghz = float(re.search(r"# clock: ([\d.]+) GHz", text).group(1))
        med = {int(l.split("\t")[0]) >> 10: float(l.split("\t")[2]) for l in text.splitlines() if l[:1].isdigit()}
        lat = med[2048]
        l2 = 14.0 / ghz
        loads = [float(p.read_text().split()[4]) for p in sorted((Path(run) / "m2").glob(f"{build}-k{k}-load*.txt"))]
        assert len(loads) == k - 1, (k, loads)
        n = sum(8 * share(1 - 256 / 1536, x, l2) for x in loads) + share(1 - 256 / 2048, lat, l2)
        out.append((k, ghz, lat, n, loads))
    return out


def fit(pts):
    best = None
    for i in range(500, 1400):
        l0 = i / 100
        # S on a coarse grid then refined
        for j in range(50, 800):
            s = j / 1000
            e = sum((mva(n, l0, s) / lat - 1) ** 2 for _, _, lat, n, _ in pts)
            if best is None or e < best[0]:
                best = (e, l0, s)
    return best


def main(run, build="default"):
    pts = points(run, build)
    e, l0, s = fit(pts)
    print(f"# fit_queue.py {Path(run).name} {build}: L0 = {l0:.2f} ns, S = {s:.3f} ns (capacity {1 / s:.2f} requests a ns), rms relative error {(e / len(pts)) ** 0.5:.4f}")
    print(f"# projectors option: --l3-queue {l0:.2f}:{s:.3f}")
    print("k\tclock_GHz\tloader_ns\tN_in_flight\tprobe_2MiB_ns\tmva_ns\tratio_measured\tratio_mva")
    base_m, base_v = pts[0][2], mva(pts[0][3], l0, s)
    for k, ghz, lat, n, loads in pts:
        ln = sum(loads) / len(loads) if loads else float("nan")
        v = mva(n, l0, s)
        print(f"{k}\t{ghz:.3f}\t{ln:.2f}\t{n:.2f}\t{lat:.2f}\t{v:.2f}\t{lat / base_m:.3f}\t{v / base_v:.3f}")


if __name__ == "__main__":
    main(*sys.argv[1:])
