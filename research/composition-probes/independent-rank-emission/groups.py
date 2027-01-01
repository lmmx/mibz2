import csv
from pathlib import Path

P=Path(__file__).parent
for cell,m in (("wiki",26368392),("h06",27896313)):
    g=list(csv.DictReader((P/"evidence"/f"E5-{cell}-groups.txt").open(),delimiter=" "))
    def total(key):
        return sum(int(r[key]) for r in g)
    dist=[total(f"n{i}") for i in range(5)]
    assert m==total("visits")==sum((i+1)*v for i,v in enumerate(dist))
    heads=total("heads")
    assert heads==sum(dist)
    print(cell, "visits",m, "heads",heads,"long", total("long_heads"), "hist",dist, "per_head",f"{m/heads:.4f}")
    if cell=="wiki":
        print("gate",m/heads>=2.35)
