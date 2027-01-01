import csv
from collections import Counter
from pathlib import Path

P = Path(__file__).resolve().parent
passed = True
for name,n,m,total,forward in [("wiki",232,26368392,208791323,5745400),("h06",136,27896313,122399905,6936959)]:
    with (P/"evidence"/f"E11-{name}.txt").open() as f:
        rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f,delimiter=" ")]
    s = Counter()
    for r in rows:
        assert r["matched_u"]>=max(r["matched_f"],r["matched_b"])
        for k in "fbu":
            assert r["matched_"+k]<=r["eligible_"+k]
        s.update(r)
    assert (len(rows),s["m"],s["bytes"],s["forward"])==(n,m,total,forward)
    print(name,*[f"{k}={v}" for k,v in s.items()])
    factor=4 if name=="wiki" else 1
    gross=306.30*s["matched_b"]*factor/(4*26368392)
    lookup=(s["bands"]*12+s["matched_b"]*3)*factor/5.05e6
    inverse=8*m*factor/75e6
    charged=gross-lookup-inverse
    print(f'incoming={s["backward"]/m:.5%} matched={s["matched_b"]/m:.5%}',
          f'additional={s["matched_u"]-s["matched_f"]} free_inverse_CPU_ms={gross-lookup:.4f}',
          f'inverse={inverse:.4f} charged_net={charged:.4f}')
    passed &= charged>=13.2 if name=="wiki" else charged>0
print("gate",passed)
