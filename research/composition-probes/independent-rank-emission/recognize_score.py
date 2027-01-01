import csv
from pathlib import Path
from statistics import median
from score import ci

P=Path(__file__).resolve().parent
gate=True
print("cell layout pairs direct_ms recognition_ms ratio lo hi matched_fraction gate_at pass")
for cell,n,m,b,matches in [("wiki",232,26368392,208791323,3887421),("h06",136,27896313,122399905,4877510)]:
    for layout in "DJ":
        with (P/"evidence"/f"E12-{layout}-{cell}.txt").open() as f:
            rows=list(csv.DictReader(f,delimiter=" "))
        assert [int(r["round"]) for r in rows]==list(range(9))
        for i,r in enumerate(rows):
            assert (r["cell"],r["layout"],int(r["order"]))==(cell,layout,(i+(layout=="J"))%2)
            assert tuple(int(r[k]) for k in ("blocks","visits","matched","bytes"))==(n,m,matches,b)
        times=[[int(r[k])/1e6 for r in rows[1:]] for k in ("direct_ns","classify_ns")]
        assert all(min(col)>0 for col in times)
        point,lo,hi=ci([y/x for x,y in zip(*times)])
        threshold=matches/m-(13.2/306.30 if cell=="wiki" else 0)
        print(cell,layout,8,*(f"{median(t):.3f}" for t in times),
              *(f"{v:.5f}" for v in (point,lo,hi,matches/m,threshold)),hi<threshold)
        gate &= hi<threshold
print("gate",gate)
