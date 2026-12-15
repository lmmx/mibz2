import json,math,statistics as st,sys
rows=[json.loads(l) for l in open(sys.argv[1])]
T975={15:2.131,14:2.145,13:2.160,23:2.069,31:2.040,47:2.012,11:2.201}
def tq(df): return T975.get(df,2.0)
d={}
for r in rows:
    arm=r['arm'].split('@')[0]; side='base' if '@' in r['arm'] else 'cand'
    d[(r['corpus'],r['threads'],arm,side,r['round'])]=r
keys=sorted({(k[0],k[1],k[2]) for k in d})
print("| corpus | T | contract | metric | cand/base [95% CI] | n |")
print("|---|--:|---|---|---|--:|")
for c,t,arm in keys:
    for m in ('wall','cpu','rss_kb'):
        lr=[]
        for (cc,tt,aa,s,rd),r in d.items():
            if (cc,tt,aa,s)==(c,t,arm,'cand') and (c,t,arm,'base',rd) in d:
                lr.append(math.log(r[m]/d[(c,t,arm,'base',rd)][m]))
        n=len(lr); mu=st.mean(lr); se=st.stdev(lr)/math.sqrt(n); q=tq(n-1)
        print(f"| {c} | {t} | {arm} | {m} | {math.exp(mu):.4f} [{math.exp(mu-q*se):.4f}, {math.exp(mu+q*se):.4f}] | {n} |")
