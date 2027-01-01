"""Reproduce E2's paid gate. A component cost comparison, never a decoder speedup."""
import csv
from pathlib import Path
from statistics import median
from score import ci

P = Path(__file__).resolve().parent
print("cell layout blocks visits removed new_slots frac act_ms fold_ms fold/act lo hi break_even_multiple")
for cell,n,m in (("wiki",232,26368392),("h06",136,27896313)):
    common = None
    for layout in "DJ":
        f = P/"evidence"/f"E2-{layout}-{cell}.txt"
        rows = list(csv.DictReader(f.open(),delimiter=" "))
        assert [int(r["round"]) for r in rows]==list(range(9))
        for i,r in enumerate(rows):
            assert r["cell"]==cell and r["layout"]==layout and int(r["order"])==i%2
            assert int(r["blocks"])==n and int(r["visits"])==m
            data = [int(r[k]) for k in ("hidden","slots","bytes")]
            if common is None:
                common = data
            assert common==data
        times = [[int(r[k])/1e6 for r in rows[1:]] for k in ("direct_ns","fold_ns")]
        ratios = [y/x for x,y in zip(*times)]
        saved=common[0]/m
        print(cell,layout,n,m,*common[:2],f"{saved:.5f}",
              *(f"{median(t):.3f}" for t in times),
              *(f"{r:.5f}" for r in ci(ratios)),f"{median(ratios)/saved:.2f}")
