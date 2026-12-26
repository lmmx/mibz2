import re
P='/tmp/claude-0/s/453378708451/scratchpad/proto/tfp/'
rows=[];cur=None
for l in open('tri.out'):
    x=l.split()
    if x[0]=='P': cur=dict(i=int(x[1]));rows.append(cur)
    elif x[0]=='F': cur['lit'],cur['mq']=int(x[1]),int(x[2])
    elif x[0]=='N': cur['nq']=int(x[1])
    elif x[0]=='W': cur['mt']=int(x[1])
    elif x[0]=='T': cur['nt']=int(x[1])
J=[list(map(int,l.split()[1:])) for l in open(P+'w.jobs') if l.startswith('JOB')]
rows=rows[4:];J=J[4:]
rel=[list(map(int,l.split())) for l in open(P+'b2.rel')]
idx=[list(map(int,l.split())) for l in open(P+'b2.idx')]
assert len(rows)==len(rel)==len(idx)==len(J),(len(rows),len(rel),len(J))
out=open('real.txt','w');n=0;S=[]
for r,t,ix,j in zip(rows,rel,idx,J):
    assert r['i']==j[0]
    nq=j[31]; nt=j[32+nq]
    p5,p9,p8=t[0],t[1],t[7]
    if 'nq' in r and p9>=0 and ix[4]:
        assert nq==r['nq'] and nt==r['nt'],(nq,r,nt); assert p5<p8<p9
        print(r['lit'],r['mq'],nq,r['mt'],nt,p5,p8,p9,file=out); S.append((r['lit'],r['mq'],nq,r['mt'],nt,nq-r['lit']/576)); n+=1
    else:
        if ix[4]: print('full without',r,t[:8])
        print(0,0,0,0,0,-1,-1,-1,file=out)
import statistics as s
print(n,[ (min(c),s.mean(c),max(c)) for c in zip(*S)])
