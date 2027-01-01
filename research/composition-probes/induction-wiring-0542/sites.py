"""Secondary check for layout padding and actual tail stores at reported instruction sites."""
import csv
import re
from collections import Counter

def sites(arm, layout, name):
    with open(f"{arm}-{layout}-{name}.tsv") as f:
        rows = [r for r in csv.reader(f, delimiter="\t") if r[0].startswith("0x")]
    bm = [int(r[0],16) for r in rows if r[2] == "eliminate_narrow_bm8_avx2"]
    lo, hi = min(bm), max(bm)
    c = Counter()
    for address,stage,_,op,count,*_ in rows:
        count = int(count)
        if re.search(r"\bnop\b|^xchg\s+ax,ax$", op):
            c[stage] += count
        if lo <= int(address,16) <= hi and re.match(r"mov\s+WORD PTR ",op):
            c["stores"] += count
            if op.endswith(",0x0"):
                c["clears"] += count
    return c

print("input layout base_hot_clears IW_hot_clears base_hot_word_stores IW_hot_word_stores base_hot_nops IW_hot_nops lower_induction_adj lower_wiring_adj lower_both_adj".replace(" ","\t"))
with open("prices.tsv") as f:
    prices = {(r["input"],r["layout"],r["stage"]): r for r in csv.DictReader(f,delimiter="\t")}
for name in ("wiki", "h06"):
    for layout in "DJ":
        a,b = [sites(arm, layout, name) for arm in ("base", "IW")]
        def saved(stage):
            r = prices[name,layout,stage]
            return (int(r["base_Ir"])-a[stage]) - (int(r["IW_Ir"])-b[stage])
        def nops(c):
            return c["induction"] + c["wiring"]
        i,w = saved("induction"), saved("wiring")
        print(name,layout,a["clears"],b["clears"],a["stores"],b["stores"],nops(a),nops(b),i,w,i+w,sep="\t")
