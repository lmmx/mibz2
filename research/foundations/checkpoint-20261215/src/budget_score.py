"""Exclusive stage medians in worker ms. Component medians need not add."""
from statistics import median
from collections import defaultdict
import sys
for file in sys.argv[1:]:
    by=defaultdict(list)
    for line in open(file):
        c,w,i,m,wall,loans,*ticks=line.split()
        if m.startswith("c"):continue
        t=[int(t)*1e-6 for t in ticks]
        assert len(t)==24
        assert int(ticks[10])==int(ticks[12])==233*int(c)
        phases=[t[7],t[15],t[16],t[17]-sum(t[:4])-t[6]-t[20]-t[21],t[20]]+t[:4]+[t[21],t[4],t[5],t[6]-t[4]-t[5],t[22],t[18]-t[22],t[19]]
        wall=int(wall)/1e6
        by[m].append([wall,t[7]+t[8]]+phases+[t[7]+t[8]-sum(phases),wall*int(w)-t[7]-t[8]])
    print(file)
    print("stage stock candidate change contribution-to-stock-worker-%")
    a,b=([median(t) for t in zip(*by[key])] for key in ("0","1"))
    for name,x,y in zip("wall accounted scan front take other_invert pre_endpoint form reduce place seal wiring traverse spell other_walk find_RLE1 RLE1_move_and_CRC column residual slack".split(),a,b,strict=True):
        print(name,round(x,3),round(y,3),round(y-x,3),round(100*x/a[1],2))

