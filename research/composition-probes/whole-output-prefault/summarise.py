"""summarise.py DATA_DIR: the frozen rule's figures from run.sh output (round, arm, wall_ms,
cpu_ms, vmhwm_kib, len, crc, ok)."""
import statistics as st
import sys
from pathlib import Path


def load(p):
    rows = {}
    for line in Path(p).read_text().splitlines():
        r, arm, wall, cpu, hwm, ln, crc, ok = line.split("\t")
        assert ok == "true", line
        rows.setdefault(int(r), {})[arm] = (float(wall), float(cpu), int(hwm))
    return rows


def paired(rows, a="p8x2", b="a0"):
    w = [rows[r][a][0] / rows[r][b][0] for r in sorted(rows)]
    c = [rows[r][a][1] / rows[r][b][1] for r in sorted(rows)]
    h = [(rows[r][a][2] - rows[r][b][2]) / 1024 for r in sorted(rows)]
    return w, c, h


d = Path(sys.argv[1])
out = []
for f in sorted(d.glob("*.tsv")):
    if f.name == "summary.tsv":
        continue
    rows = load(f)
    arms = sorted({a for r in rows.values() for a in r})
    for a in arms:
        ws = [rows[r][a][0] for r in rows]
        cs = [rows[r][a][1] for r in rows]
        hs = [rows[r][a][2] / 1024 for r in rows]
        out.append((f.stem, a, "wall_ms_median", f"{st.median(ws):.1f}"))
        out.append((f.stem, a, "cpu_ms_median", f"{st.median(cs):.0f}"))
        out.append((f.stem, a, "vmhwm_mib_median", f"{st.median(hs):.1f}"))
    for a in [x for x in arms if x != "a0"]:
        w, c, h = paired(rows, a)
        n = len(w)
        out.append((f.stem, f"{a}/a0", "wall_ratio_median", f"{st.median(w):.3f}"))
        out.append((f.stem, f"{a}/a0", "wall_ratio_min_max", f"{min(w):.3f}..{max(w):.3f}"))
        out.append((f.stem, f"{a}/a0", "rounds_below_1", f"{sum(x < 1 for x in w)}/{n}"))
        out.append((f.stem, f"{a}/a0", "cpu_ratio_median", f"{st.median(c):.3f}"))
        out.append((f.stem, f"{a}/a0", "vmhwm_excess_mib_median", f"{st.median(h):.1f}"))
for row in out:
    print("\t".join(row))
