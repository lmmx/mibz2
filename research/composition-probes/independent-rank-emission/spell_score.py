import csv
from pathlib import Path
from statistics import median
from score import ci

P=Path(__file__).resolve().parent
print("cell layout pages base_ms group_ms ratio lo hi")
gate=True
for cell,n,m,b,count in (("wiki",232,26368392,208791323,12),("h06",136,27896313,122399905,8)):
    common=None
    for layout in "DJ":
        f=P/"evidence"/f"E5-{layout}-{cell}.txt"
        rows=list(csv.DictReader(f.open(),delimiter=" "))
        assert [int(r["round"]) for r in rows]==list(range(count+1))
        for i,r in enumerate(rows):
            assert r["cell"]==cell and r["layout"]==layout and int(r["order"])==(i+(layout=="J"))%2
            assert int(r["blocks"])==n and int(r["visits"])==m and int(r["bytes"])==b
            if common is None: common=int(r["pages"])
            assert common==int(r["pages"])>0
        times=[[int(r[k])/1e6 for r in rows[1:]] for k in ("base_ns","grouped_ns")]
        point,lo,hi=ci([b/a for a,b in zip(*times)])
        print(cell,layout,common,*(f"{median(t):.3f}" for t in times),
              *(f"{x:.5f}" for x in (point,lo,hi)))
        gate &= (point<=.90 and hi<1) if cell=="wiki" else point<=1.01
print("gate",gate)
