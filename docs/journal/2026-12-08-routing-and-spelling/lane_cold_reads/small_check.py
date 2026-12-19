"""The census policies on small columns: every one ends on one band with steps - paid = r2 - 1, and
ff1 matches wake_rule_check.py's free-first/largest count."""
import os, sys, random, itertools
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from lane_cold_read_census import run_sweep, run_lanes, r2_of
from rauzy_lane_packet_check import geometry
from wake_rule_check import run
from itertools import groupby
def wb(col):
    g=[(a,len(list(it))) for a,it in groupby(col)]
    w=[x for _,x in g]; bottom=sorted(range(len(g)),key=lambda i:g[i][0])
    return w,bottom
n=0; agree=0; bad=0
cols=[c for a,l in ((2,11),(3,7)) for m in range(3,l+1) for c in itertools.product(range(a),repeat=m)]
random.seed(1)
for _ in range(300):
    m=random.randint(20,200); cols.append(tuple(random.choice('abcd') for _ in range(m)))
for col in cols:
    b=geometry(col)
    if not b or len(b)<2: continue
    w,bottom=wb(col); r2m1=r2_of(w,bottom)-1
    S,U=run(dict(b),"largest")
    ex,c=run_lanes(w,bottom,1,"G"); n+=1
    assert ex.alive==1 and c.steps-c.paid==r2m1,(col,)
    agree+= c.steps==S
    for L in (2,4,8):
        for p in "GP":
            ex,c2=run_lanes(w,bottom,L,p); assert ex.alive==1 and c2.steps-c2.paid==r2m1,(col,L,p)
    ex,c3=run_sweep(w,bottom); assert ex.alive==1 and c3.steps-c3.paid==r2m1
print(n, "ff1 == wake_rule largest:", agree)
