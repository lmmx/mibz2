import csv
from collections import Counter
from pathlib import Path

P = Path(__file__).resolve().parent
passed = True
for name,n,m,total in [("wiki",232,26368392,208791323),("h06",136,27896313,122399905)]:
    with (P/"evidence"/f"E10-{name}.txt").open() as f:
        rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f,delimiter=" ")]
    s = Counter()
    for r in rows:
        assert r["visits"]>=r["same_band"]>=r["earlier"]>=r["unpinned"]>=r["fit"]>=r["deleted"]>=r["cascaded"]
        s.update(r)
    assert (len(rows),s["visits"],s["bytes"])==(n,m,total)
    print(name,*[f"{k}={v}" for k,v in s.items() if k!="spare"],"min_spare",min(r["spare"] for r in rows))
    factor = 4 if name=="wiki" else 1
    paid = (s["bands"]*12+s["slots"]*10+s["deleted"]*3)*factor/5.05e6
    def gross(cpu):
        return cpu*s["deleted"]*factor/(26368392*4)
    net = gross(306.30)-paid
    print(f'free_same_band={s["same_band"]/m:.4%} removed={s["deleted"]/m:.4%}',
          f'gross_CPU_ms={gross(306.30):.4f} charge={paid:.4f} net={net:.4f} chase_only_net={gross(138.73)-paid:.4f}')
    passed &= net>=13.2 if name=="wiki" else net>0
print("gate",passed)
