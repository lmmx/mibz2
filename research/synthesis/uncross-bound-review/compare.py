"""Compare the independent per-block bounds with the committed CR a table (0c6693466b)."""

import csv, io, pathlib, subprocess

here = pathlib.Path(__file__).parent
pin = "0c6693466b9ff62f5bff0a28cda2fbf132776ad4"
theirs = list(
    csv.DictReader(
        io.StringIO(
            subprocess.run(
                ["git", "show", f"{pin}:research/inverse-floor/uncross.tsv"],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
        ),
        delimiter="\t",
    )
)
lap0, lap1 = ([*csv.DictReader(open(here / f"indep-lap{k}.tsv"), delimiter="\t")] for k in (0, 1))
assert len(theirs) == len(lap0) == len(lap1) == 431
cols = ["n", "ends", "longest", "good"] + [f"{m}{j}" for j in range(4) for m in ("mass", "count")]
for name, mine in [
    ("lap from primary (pin convention)", lap1),
    ("lap from row after primary", lap0),
]:
    bad = {c: sum(int(a[c]) != int(b[c]) for a, b in zip(theirs, mine)) for c in cols}
    print(name, "blocks differing per column:", " ".join(f"{c}={v}" for c, v in bad.items()))


def totals(rows_sets):
    """Totals with the per-block minimum taken over every origin in rows_sets."""
    n = sum(int(r["n"]) for r in rows_sets[0])
    e = sum(int(r["ends"]) for r in rows_sets[0])
    mass = sum(
        min(int(r[f"mass{j}"]) for rs in rows for r in [rs] for j in range(4))
        for rows in zip(*rows_sets)
    )
    cnt = sum(
        min(int(r[f"count{j}"]) for rs in rows for r in [rs] for j in range(4))
        for rows in zip(*rows_sets)
    )
    return n, e, n - mass, e - cnt


for name, sets in [
    ("pin convention, 4 origins", [lap1]),
    ("row-after convention, 4 origins", [lap0]),
    ("both conventions, 8 origins", [lap0, lap1]),
]:
    n, e, iv, fixed = totals(sets)
    print(
        f"{name}: n {n} gaps-between-runs {e} intervals>= {iv} ({iv / n:.6%}) fixed-run-boundaries>= {fixed}"
    )
