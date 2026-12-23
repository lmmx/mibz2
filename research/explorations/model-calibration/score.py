"""Apply RULE.md to rescore.py's outputs.

    python3 -I score.py RUN_DIR OUT_DIR [VARIANT ...]

RUN_DIR: the i9 run (m3/<build>-w1.tsv, -w10.tsv: ns a block, each rep). OUT_DIR holds
walk-VARIANT.tsv and step5-VARIANT.tsv. Prints one row per variant and the verdict of `all`.
"""

import statistics
import sys
from pathlib import Path

BAND = 0.085
MEASURED = {"S10": 1.1038, "S20": 1.2886, "T8": 0.9510, "T10": 0.9064, "T20": 0.9389}
INTERVAL = {"S10": (1.0881, 1.1197), "S20": (1.2190, 1.3622), "T8": (0.9464, 0.9556), "T10": (0.8987, 0.9142), "T20": (0.8970, 0.9828)}


def m3(run, build, w):
    out = {}
    for line in (Path(run) / "m3" / f"{build}-w{w}.tsv").read_text().splitlines()[1:]:
        f = line.split("\t")
        out[int(f[0])] = min(int(x) for x in f[2:]) / 1e3
    return out


def walk(path):
    rows = {}
    for line in Path(path).read_text().splitlines():
        if line[:1].isdigit():
            f = line.split("\t")
            rows[int(f[0])] = (float(f[3]), float(f[4]))
    return rows


def step5(path):
    out = {}
    for line in Path(path).read_text().splitlines():
        f = line.split("\t")
        if len(f) > 9 and f[0] in ("0.5.1", "0.5.10") and f[3] == "max":
            out[(f[0], int(f[2]))] = float(f[8])
    return {"S10": out[("0.5.1", 10)], "S20": out[("0.5.1", 20)], "T8": out[("0.5.10", 8)], "T10": out[("0.5.10", 10)], "T20": out[("0.5.10", 20)]}


def main(run, outdir, *variants):
    w1m, w10m = m3(run, "default", 1), m3(run, "default", 10)
    mw1, mw10 = statistics.fmean(w1m.values()), statistics.fmean(w10m.values())
    print(f"# measured (default, min of 25, {len(w1m)} blocks): W1 {mw1:.1f} us, W10 {mw10:.1f} us, R {mw10 / mw1:.3f}")
    print("variant\tW1_pred\tW1_ratio\tW10_pred\tW10_ratio\tR_pred\tS10\tS20\tT8\tT10\tT20\tfixed\tright_sign\tverdict")
    for v in variants:
        wp = Path(outdir) / f"walk-{v}.tsv"
        sp = Path(outdir) / f"step5-{v}.tsv"
        cells = ["-"] * 5
        fixed = None
        if wp.exists():
            w = walk(wp)
            assert set(w) == set(w1m), (len(w), len(w1m))
            p1 = statistics.fmean(x[0] for x in w.values())
            p10 = statistics.fmean(x[1] for x in w.values())
            fixed = abs(p10 / mw10 - 1) <= BAND
            cells = [f"{p1:.1f}", f"{p1 / mw1:.3f}", f"{p10:.1f}", f"{p10 / mw10:.3f}", f"{p10 / p1:.3f}"]
        sc = ["-"] * 5
        sign = None
        if sp.exists():
            s = step5(sp)
            sign = s["S10"] > 1.0 and s["S20"] > 1.0
            sc = [f"{s[k]:.4f}" for k in ("S10", "S20", "T8", "T10", "T20")]
        verdict = "-" if fixed is None or sign is None else ("CALIBRATED" if fixed and sign else "NOT CALIBRATED")
        print("\t".join([v, *cells, *sc, str(fixed), str(sign), verdict]))


if __name__ == "__main__":
    main(*sys.argv[1:])
