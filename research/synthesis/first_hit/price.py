from statistics import median as md
import sys,random
arms=sys.argv[1]
if len(sys.argv)==2:
    r=random.Random(941807)
    orders=[arms]
    for j in range(6):
        s=''.join(r.sample(arms,len(arms)))
        orders.extend([s,s[::-1]])
    print(''.join(orders))
    exit()
rows=[l.split() for l in open(sys.argv[2]).readlines()[1:]]
assert len(rows)==13*len(arms)
assert len({l[-1] for l in rows})==1
by={a:[[int(x)/1e6 for x in l[2:8]] for l in rows[len(arms):] if l[1]==a] for a in arms}
print('arm wall_ms clock_build clock_scan alphabet spell widen ratio p3 p10 wins')
for a,x in by.items():
    assert len(x)==12
    ratios=sorted(line[0]/ref[0] for line,ref in zip(x,by['N']))
    print(a,*('%7.3f'%md(c) for c in zip(*x)),*('%7.4f'%v for v in (md(ratios),ratios[2],ratios[9])),sum(v<1 for v in ratios))
for a in arms[2:]:
    diffs=[(x[0]-m[0])/(n[0]-m[0]) for x,m,n in zip(by[a],by['M'],by['N'])]
    print(a,'price_fraction %.4f'%md(diffs))
