"""Predeclared issue and miss scores. All counts are guest events, never hardware times."""
import argparse
import csv
from pathlib import Path
from profile import LABEL, arcs, save, sha

HERE = Path(__file__).resolve().parent
EVENTS = "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw Bc Bcm Bi Bim".split()


def ratios(x, y, correction=(0., 0.)):
    def count(d):
        return d["Ir"]/4, (14*(d["Bcm"]+d["Bim"])+d["D1mr"]+d["D1mw"]
                           + 4*(d["DLmr"]+d["DLmw"])+8*d["I1mr"])
    i, m = count(x)
    j, n = count(y)
    a, b = correction
    return [i+m, j+n+a+b, (j+n+a+b)/(i+m), (j+a)/i, (j+a+2*(n+b))/(i+2*m)]


def addition(rows):
    return {k: sum(int(r[k]) for r in rows) for k in EVENTS}


def compare(x, y, label, layout, correction=(0., 0.)):
    a, b, u, issue, double = ratios(x, y, correction)
    print(f"{label:18s} {layout}  U {u:.6f}  Ir {issue:.6f}  2x {double:.6f}"
          f"  Bcm {y['Bcm']-x['Bcm']:+,}  DL {y['DLmr']+y['DLmw']-x['DLmr']-x['DLmw']:+,}")
    return [label, layout, f"{a:.2f}", f"{b:.2f}", f"{u:.9f}", f"{issue:.9f}",
            f"{double:.9f}", *(y[k]-x[k] for k in EVENTS)]


def training(where, layouts, copy_units=0., base=None, extra=None):
    base = base or HERE / "results/P0"
    rows = []
    for layout in layouts:
        def parts(root):
            with (root/"parts.tsv").open() as f:
                return {d["stage"]: d for d in csv.DictReader(f, delimiter="\t")
                        if d["layout"] == layout}
        stock, test = parts(base), parts(where)
        groups = {k: [k] for k in stock}
        groups["setup"] = ["coordinates", "nodes"]
        groups["through-seal"] = ["coordinates", "nodes", "eliminate", "bottom", "seal"]
        groups["wire+edit"] = ["wire", "edit"]
        groups["middle"] = list(stock)
        groups.update(extra or {})
        for label, keys in groups.items():
            before = addition([stock[k] for k in keys])
            after = addition([test[k] for k in keys])
            credit = copy_units if "coordinates" in keys else 0.
            rows.append(compare(before, after, label, layout, (credit,0.)))
    return rows


def workers(where, work, arm, layouts, splits, copy_units=None, control='stock'):
    raw, rows, checks = [], [], []
    for split in splits:
        for layout in layouts:
            controls = []
            expected = None
            for src in (control, arm):
                name = f"{src}-worker-{layout}"
                stem = name+"-"+split
                check = (work/(stem+".check")).read_text().strip()
                if expected is None:
                    expected = check
                assert expected == check, (expected, check)
                visits = int(check.split()[0])
                fp = work/(stem+".cg")
                keys, data = arcs(fp)
                assert keys == ["calls"]+EVENTS
                checks.append([src, layout, split, sha((work/"bin"/name).read_bytes()),
                               sha(fp.read_bytes()), check])
                for k in ("worker", "emit"):
                    assert data[k][0] == visits, (src, split, k, data[k][0], visits)
                    raw.append([src, layout, split, k] + data[k])
                controls.append({k: dict(zip(EVENTS, data[k][1:])) for k in ("worker", "emit")})
            for k in ("worker", "emit", "total"):
                before, after = [addition(r.values()) if k == "total" else r[k] for r in controls]
                credit = copy_units[split] if copy_units and k != "emit" else 0.
                rows.append(compare(before, after, split+"-"+k, layout, (credit,0.)))
    save(where/"worker_arcs.tsv", ["arm","layout","split","arc","calls"]+EVENTS, raw)
    save(where/"worker_inputs.tsv", ["arm","layout","split","binary_sha256","simulation_sha256","check"],
         checks)
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--work", type=Path)
    p.add_argument("--arm")
    p.add_argument("--layouts", default="DJ")
    p.add_argument("--splits", nargs="+", default=["train", "held", "distinct"])
    args = p.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    if args.work:
        rows = workers(args.out, args.work, args.arm, args.layouts, args.splits)
        name = "worker_score"
    else:
        rows = training(args.out, args.layouts)
        name = "score"
    save(args.out/(name+".tsv"), ["scope", "layout", "U_stock", "U_candidate", "ratio",
                                 "issue_only", "double_misses"] + ["delta_"+k for k in EVENTS], rows)


if __name__ == "__main__":
    main()
