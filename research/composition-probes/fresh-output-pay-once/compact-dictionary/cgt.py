"""Totals of each callgrind run a full block, and each dictionary arm less its base"""
import re,sys,glob,os
S=os.path.dirname(os.path.abspath(__file__))+'/cgx/'; T=sys.argv[1] if len(sys.argv)>1 else 'b'
N={'wiki9':int(sys.argv[2]) if len(sys.argv)>2 else 25,'s100':60,'s1400':60,'s2700':60}
def tot(p):
    ev=su=None
    for l in open(p):
        if l.startswith('events:'): ev=l.split()[1:]
        if l.startswith(('summary:','totals:')): su=[int(x) for x in l.split()[1:]]
    return dict(zip(ev,su))
K=['Ir','Dr','Dw','D1mr','D1mw','DLmr','DLmw','Bcm']
for f,n in N.items():
    R={}
    for a in 'stock d b2 db fp df fpb dc'.split():
        try: R[a]={k:v/n for k,v in tot(f'{S}{T}.{a}.{f}').items()}
        except Exception: pass
    for a,b in (('d','stock'),('db','b2'),('df','fp'),('dc','fpb')):
        if a in R and b in R: print(f'{f:7}{a:3} less {b:6}'+' '.join(f'{k} {R[a][k]-R[b][k]:+9.0f}' for k in K)+f'   (base Ir {R[b]["Ir"]:.0f})')
