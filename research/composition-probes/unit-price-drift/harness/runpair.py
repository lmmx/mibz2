"""Whole calls: branch and a repeat of base against base, order rotated."""

import subprocess,sys,math,json,random
w=sys.argv[1];N=int(sys.argv[2]);cpus=sys.argv[3]
C={'c00':'corp/c00.bz2','x1':'corp/x1.bz2','ttl0':'corp/lex/out/x04.blocks.bz2','lex0':'corp/lex/out/x08.blocks.bz2','lex1':'corp/lex/out/x09.blocks.bz2','text':'corp/gen/text.bz2','rs':'corp/gen/rs.bz2','gitlog':'corp/gen/gitlog.bz2'}
sel=sys.argv[4].split(',') if len(sys.argv)>4 else list(C)
T={2:12.706,12:2.201,11:2.228,8:2.365,6:2.571}
def ci(x):
    n=len(x);m=sum(x)/n;s=(sum((v-m)**2 for v in x)/(n-1))**.5;h=T.get(n,2.1)*s/n**.5
    return '%.4f [%.4f, %.4f]'%tuple(map(math.exp,(m,m-h,m+h)))
rows={}
for c in sel:
    P=[subprocess.Popen(['taskset','-c',cpus,f'{d}/release/examples/pair',C[c],w,'440000000'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) for d in('t-base','t-br','t-base')]
    def go(p):
        p.stdin.write('x\n');p.stdin.flush();return p.stdout.readline().split()
    h=[go(p) for p in P];assert len({tuple(x[1:]) for x in h})==1,h
    t=[[],[],[]]
    for r in range(N):
        o=[(q+r)%3 for q in range(3)]
        if r//3%2:o.reverse()
        for q in o:t[q].append(float(go(P[q])[0]))
    for p in P:p.stdin.close();p.wait()
    rows[c]=t;L=lambda a,b:[math.log(x/y) for x,y in zip(t[a],t[b])]
    print(f'{w}w {c:7} base {sorted(t[0])[N//2]:7.1f} ms  branch/base {ci(L(1,0))}  base2/base {ci(L(2,0))}',flush=True)
json.dump(rows,open(f'pair_{w}_{sel[0]}.json','w'))
