"""Score cost.csv (and stock.csv when present) under PLAN.md's frozen rule."""
import csv, statistics, sys
from pathlib import Path
d = Path(sys.argv[1])
rows = [r for r in csv.DictReader(open(d / "cost.csv")) if r["round"] != "0"]
by = {}
for r in rows:
    by.setdefault(int(r["round"]), {})[r["arm"]] = r
assert sorted(by) == list(range(1, 13)) and all(len(v) == 3 for v in by.values())
def med(arm, col):
    return statistics.median(int(by[k][arm][col]) for k in by) / 1e6
for arm in "SQF":
    w = med(arm, "wall_ns")
    print(f"{arm} median ms: wall {w:.3f} build {med(arm,'build_ns'):.3f} plan {med(arm,'plan_ns'):.3f} "
          f"copy {med(arm,'copy_ns'):.3f} process {med(arm,'process_ns'):.3f} meetings {by[1][arm]['meetings']}")
    share = statistics.median(int(by[k][arm]["build_ns"]) / int(by[k][arm]["wall_ns"]) for k in by)
    print(f"{arm} build share of charged wall, median {share:.4f}")
def contrast(a, b, col="wall_ns"):
    ratios = [int(by[k][a][col]) / int(by[k][b][col]) for k in by]
    diff = statistics.median((int(by[k][a][col]) - int(by[k][b][col])) / 1e6 for k in by)
    return statistics.median(ratios), sum(x < 1 for x in ratios), diff
m, f, diff = contrast("F", "Q")
rm, rf, _ = contrast("Q", "F")
verdict = "material saving" if m < 0.95 and f >= 10 else "material cost" if rm < 0.95 and rf >= 10 else "not material once charged"
print(f"PRIMARY F/Q charged wall median {m:.5f}, F faster {f}/12, median difference {diff:+.3f} ms: {verdict}")
print(f"reciprocal Q/F median {rm:.5f}, Q faster {rf}/12")
for a, b in (("F", "S"), ("Q", "S")):
    m, f, diff = contrast(a, b)
    print(f"descriptive {a}/{b} charged wall median {m:.5f}, faster {f}/12, median difference {diff:+.3f} ms")
m, f, diff = contrast("F", "Q", "copy_ns")
print(f"descriptive F/Q copy phase only median {m:.5f}, faster {f}/12, median difference {diff:+.3f} ms")
s = d / "stock.csv"
if s.exists():
    st = [r for r in csv.DictReader(open(s)) if r["run"] != "0"]
    sw = statistics.median(int(r["wall_ns"]) for r in st) / 1e6
    sc = statistics.median(int(r["cpu_ns"]) for r in st) / 1e6
    print(f"context stock bzcat 4 threads, whole decode incl. parse: median wall {sw:.3f} ms, CPU {sc:.3f} ms, n={len(st)}")
    for arm in "SQF":
        print(f"context {arm} charged wall / stock wall {med(arm,'wall_ns')/sw:.3f}; build alone / stock wall {med(arm,'build_ns')/sw:.3f}")
