import bz, numpy as np, collections
data=open('/home/user/mibz2/corpora/wikidata.bz2','rb').read()
bl=bz.find_blocks(data)
sizes=[(bl[i+1] if i+1<len(bl) else len(data)*8)-b for i,b in enumerate(bl)]
big=[i for i,s in enumerate(sizes) if s>8*30000]
sample=big[::23][:10]
agg=collections.Counter()
for i in sample:
    b=bz.decode_block(data,bl[i]); L=b['L']; n=len(L)
    ch=np.flatnonzero(L[1:]!=L[:-1])+1
    st=np.concatenate(([0],ch)); ln=np.diff(np.concatenate((st,[n])))
    runid=np.repeat(np.arange(len(ln)),ln)
    thin_row=(ln<=16)[runid]            # per row
    order=np.argsort(L,kind='stable')   # psi
    # tour rows in text order
    rows=np.empty(n,dtype=np.int64); p=order[b['orig']]
    o=order.tolist(); pl=[0]*n
    for t in range(n):
        pl[t]=p; p=o[p]
    rows=np.array(pl)                    # row visited at text step t (emits L[row]... backward)
    thin_t=thin_row[rows]               # thin flag along tour
    # visits to thin rows and gaps between them (word length = gap)
    idx=np.flatnonzero(thin_t)
    gaps=np.diff(idx)                   # 1 => next step also thin (literal-like)
    agg['n']+=n; agg['thin']+=len(idx)
    agg['gap1']+=(gaps==1).sum(); agg['gap2_16']+=((gaps>1)&(gaps<=16)).sum(); agg['gap_long']+=(gaps>16).sum()
    agg['bytes_gap_long']+=gaps[gaps>16].sum()
    # stretches of consecutive gap==1 visits
    g1=(gaps==1).astype(np.int8)
    d=np.diff(np.concatenate(([0],g1,[0])))
    s=np.flatnonzero(d==1); e=np.flatnonzero(d==-1); L1=e-s
    agg['stretches']+=len(L1); agg['stretch_visits']+=L1.sum()
    agg['stretch_ge8']+=(L1>=8).sum(); agg['stretch_visits_ge8']+=L1[L1>=8].sum()
    # position monotonic: adjacent rows pos order. pos[row]=t
    pos=np.empty(n,dtype=np.int64); pos[rows]=np.arange(n)
    dp=np.diff(pos)  # pos(i+1)-pos(i)
    agg['adj_pos_up']+=(dp>0).sum(); agg['adj_pos_small']+=(np.abs(dp)<=64).sum()
    tj=np.flatnonzero(thin_row[1:]&thin_row[:-1]) # adjacent thin rows
    agg['adj_thin_pairs']+=len(tj); agg['adj_thin_pos_up']+=(dp[tj]>0).sum(); agg['adj_thin_pos_small']+=(np.abs(dp[tj])<=64).sum()
    # psi pieces on all rows: ψ(i+1)=ψ(i)+1 ?  here order[i] is psi; pieces:
    agg['psi_contig']+=(np.diff(order)==1).sum()
    print(i, n, len(idx), (gaps==1).mean().round(3), round(len(idx)/n,3))
for k,v in agg.items(): print(k,v)
print('thin visit frac',agg['thin']/agg['n'])
print('gap1 frac of thin visits',agg['gap1']/agg['thin'], 'gap_long frac',agg['gap_long']/agg['thin'],'bytes in long gaps',agg['bytes_gap_long']/agg['n'])
print('stretch mean len',agg['stretch_visits']/agg['stretches'],'visits in stretch>=8',agg['stretch_visits_ge8']/agg['thin'])
print('adj pos up frac',agg['adj_pos_up']/agg['n'],'|dp|<=64',agg['adj_pos_small']/agg['n'])
print('adjthin up',agg['adj_thin_pos_up']/agg['adj_thin_pairs'],'small',agg['adj_thin_pos_small']/agg['adj_thin_pairs'], agg['adj_thin_pairs']/agg['n'])
print('psi contig frac',agg['psi_contig']/agg['n'])
