#!/usr/bin/env python3
"""What each captured block needs and what its memory holds: python3 budget.py CAPTURE..."""
import struct,sys,statistics as st
for path in sys.argv[1:]:
    d=open(path,'rb').read(); w=memoryview(d).cast('I'); i=0; R=[]
    while i<len(w):
        h=w[i:i+12]; ns=h[1]
        R.append(dict(ns=ns,n=h[2],m=h[3],nodes=h[4],steps=h[6],stop=h[7],vlen=h[8],limit=h[9])); i+=12+512+3*ns
    N=len(R); q=lambda k:[sorted(r[k] for r in R)[int(p*(N-1))] for p in (0,.05,.25,.5,.75,.95,1)]
    print(path.split('/')[-1],N)
    for k in('ns','nodes','stop','vlen','limit'): print(f'  {k:6}',q(k))
    T=sum(r['steps'] for r in R)
    for e in (17,18,19):
        s=(1<<e)
        fit=[r for r in R if r['vlen']>=s+32]; ok=[r for r in fit if r['stop']<=s]
        print(f"  tape 2^{e}+32: tail holds it {len(fit)}/{N}; and words fit {len(ok)}/{N}, {sum(r['steps'] for r in ok)/T:.1%} of steps")
    print('  nodes <=16384',sum(r['nodes']<=16384 for r in R),' <=32768',sum(r['nodes']<=32768 for r in R), 'words copied total', sum(r['stop'] for r in R))
    hi = 0
    alone, grown = [0, 0], [0, 0]
    for r in R:
        need = max(28 * r['ns'] + 24, r['m'])  # Kernel::arena_words
        hi = max(hi, need)
        for j, k in enumerate((14, 16)):
            alone[j] += need - 5 * r['ns'] >= 4 << k
            grown[j] += hi - 5 * r['ns'] >= 4 << k
    print(f"  edges holds 2^14 nodes: {alone[0]}/{N} sized for the block alone, {grown[0]}/{N} as grown; 2^16 nodes: {grown[1]}/{N}")
