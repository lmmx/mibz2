import re,sys
for f in sys.argv[1:]:
    tot=[0]*8; n=0; rows=[]
    for l in open(f):
        w=l.split(); ok=w[1]=="true"; s=int(w[3]); c=dict(re.findall(r"(\w+): (\d+)",l)); c={k:int(v) for k,v in c.items()}
        if not ok: continue
        n+=1; tot[0]+=s; tot[1]+=c['solo_symbols']; tot[2]+=c['solo_calls']; tot[3]+=c['fused_literals']; tot[4]+=c['fused_calls']; tot[5]+=c['meets']; rows.append((c['solo_symbols']/s, c['solo_calls'],s,w[0]))
    rows.sort()
    print(f,n,dict(zip("symbols solo_sym solo_calls fused_lit fused_calls meets".split(),[round(x/n,1) for x in tot])), "solo share: min %.3f median %.3f p90 %.3f max %.3f"%(rows[0][0],rows[n//2][0],rows[int(n*.9)][0],rows[-1][0]))
