"""Second-level contraction census: first-return map psi_m onto thin rows (width<=16 runs),
then maximal translation pieces of psi_m over retained order; width histogram."""
import bz, numpy as np, sys
def load(path, pick):
    data=open(path,'rb').read(); bl=bz.find_blocks(data)
    sizes=[(bl[i+1] if i+1<len(bl) else len(data)*8)-b for i,b in enumerate(bl)]
    big=[i for i,s in enumerate(sizes) if s>8*30000]
    return data,bl,[big[j] for j in pick if j<len(big)]
def analyse(L, orig, T=16):
    n=len(L)
    ch=np.flatnonzero(L[1:]!=L[:-1])+1; st=np.concatenate(([0],ch)); ln=np.diff(np.concatenate((st,[n])))
    runid=np.repeat(np.arange(len(ln)),ln); thin=(ln<=T)[runid]
    psi=np.argsort(L,kind='stable')
    thin_idx=np.flatnonzero(thin); m=len(thin_idx)
    rank=np.full(n,-1,dtype=np.int64); rank[thin_idx]=np.arange(m)
    # first return: y=psi[x]; while not thin: y=psi[y]; count steps
    y=psi[thin_idx].copy(); steps=np.ones(m,dtype=np.int64)
    act=np.flatnonzero(~thin[y])
    while len(act):
        y[act]=psi[y[act]]; steps[act]+=1
        act=act[~thin[y[act]]]
    # note: the origin cycle covers all rows; thin rows return to thin rows (cycle contains thin rows)
    pm=rank[y]                         # psi_m on retained order
    # pieces of psi_m: maximal runs where pm[i+1]==pm[i]+1 AND same word length
    brk=np.flatnonzero((np.diff(pm)!=1)|(np.diff(steps)!=0))+1
    pst=np.concatenate(([0],brk)); pw=np.diff(np.concatenate((pst,[m])))
    return dict(n=n,m=m,runs=len(ln),strips=int((ln>T).sum()),pieces=len(pw),pw=pw,steps=steps,pm=pm)
if __name__=='__main__':
    for path,pick in [('/home/user/mibz2/corpora/wikidata.bz2',range(0,230,23)),
                      ('/tmp/claude-0/s/981742047983/scratchpad/dist/c00.bin',[10,100,200,300]),
                      ('/tmp/claude-0/s/981742047983/scratchpad/dist/c07.bin',[10,100,200,300])]:
        data,bl,sel=load(path,pick)
        tot=dict(n=0,m=0,pieces=0,wide=0,widerows=0,w2=0,w2rows=0)
        for i in sel:
            b=bz.decode_block(data,bl[i]); a=analyse(b['L'],b['orig'])
            pw=a['pw']
            tot['n']+=a['n']; tot['m']+=a['m']; tot['pieces']+=a['pieces']
            tot['wide']+=(pw>16).sum(); tot['widerows']+=pw[pw>16].sum()
            tot['w2']+=(pw>4).sum(); tot['w2rows']+=pw[pw>4].sum()
        print(path.split('/')[-1], 'blocks',len(sel),'m/n',round(tot['m']/tot['n'],4),'rows/piece',round(tot['m']/tot['pieces'],3),
              'pieces>16:',tot['wide'],'rows in them:',round(tot['widerows']/tot['m'],4),
              'pieces>4:',tot['w2'],'rows',round(tot['w2rows']/tot['m'],4))
