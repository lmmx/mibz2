import csv
import sys
from pathlib import Path
from statistics import median
from score import ci

experiment=sys.argv[1] if len(sys.argv)>1 else "E3"
P = Path(__file__).resolve().parent
print("cell layout phase eligible active base_ms candidate_ms ratio lo hi")
gate = True
for cell, n, m, rounds in (("wiki",232,26368392,12),("h06",136,27896313,8)):
    common = None
    for layout in "DJ":
        f=P/"evidence"/f"{experiment}-{layout}-{cell}.txt"
        rows=list(csv.DictReader(f.open(),delimiter=" "))
        assert [int(r["round"]) for r in rows]==list(range(rounds+1))
        for i,r in enumerate(rows):
            assert r["cell"]==cell and r["layout"]==layout and int(r["order"])==(i+(layout=="J"))%2
            assert int(r["blocks"])==n and int(r["visits"])==m
            meta=[int(r[k]) for k in ("eligible","bytes")]
            if common is None:
                common=meta
            assert common==meta
            for arm in ("base","raw"):
                assert 0<int(r[arm+"_chase"])<int(r[arm+"_total"])
        for phase in ("chase","total"):
            arms = [[int(r[a+"_"+phase])/1e6 for r in rows[1:]] for a in ("base","raw")]
            ratios=[y/x for x,y in zip(*arms)]
            point,lo,hi=ci(ratios)
            print(cell,layout,phase,common[0],n,*(f"{median(t):.3f}" for t in arms),
                  *(f"{r:.5f}" for r in (point,lo,hi)))
            if cell=="wiki":
                gate &= (point<=.95 and hi<1) if phase=="chase" else (point<1)
            else:
                gate &= point<=1.01
print("gate",gate)
