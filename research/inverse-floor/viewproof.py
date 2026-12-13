"""What remains uncertain after granting order-free spelling and lookahead?"""
from collections import Counter
import probegrid
import probeproof

def main():
    tiles={}
    for row in probeproof.each('probefreq'):
        if row['subset']==0 and row['size']==32:
            t=row['block'],row['name']
            tiles[t]=(row['bytes']+31)//32
    denominators={t:sum(v for (i,j),v in tiles.items()if j in parts)
        for t,parts in [('out',['out']),('wire',['pool','ops','marks'])]}
    rows=list(probeproof.each('viewproof'))
    assert {x['k']for x in rows}=={16,128,256}
    print('Rows grouped only within each grant, no cross-family sums')
    for k in (16,128,256):
        sel=[x for x in rows if x['k']==k]
        q=probegrid.load('viewgrid'+str(k),None)
        group={(i,x['group']):x for i,v in q.items() for x in v if x['twists']}
        summaries=[list(map(int,r.split()))for r in open('viewgrid%d.log'%k)if r[0].isdigit()]
        assert len(summaries)==233
        for i,g,w,_,_,_ in summaries:
            assert g==len(q[i])and w==sum(bool(d['indices'])for d in q[i])
        lo=10**9;end=-10**8
        for x in sel:
            y=group.pop((x['block'],x['group']))
            assert y['first']<=x['lo']<=x['hi']<=y['last']
            lo=min(lo,x['lo']-end);end=x['hi']
            assert x['out_1'] and x['flips']and x['fields']==256*bool(x['diffs'])
            assert all(x[t+'_common']==x[t+'_1']for t in probeproof.objects)
        assert not group and lo>=32
        print('k',k,'groups',sum(map(len,q.values())),'skips',sum(x[3]for x in summaries),
              'valid',len(sel),'min separation',lo,'extra mismatches',sum(x['diffs']for x in sel))
        for extra in (False,True):
            match=[x for x in sel if not(extra and x['diffs'])]
            print('full_flags',int(extra),'witnesses',len(match),'blocks',len({x['block']for x in match}))
            for t,parts in [('out',['out']),('wire',['pool','ops','marks'])]:
                h=[sum(x[o+'_1']for o in parts)for x in match]
                v=sum(sum(x[o+'_32']for o in parts)for x in match)
                print(' ',t,'changed min p10 median p90 max sum',*probegrid.stats(h),
                      'probes32',v,'tiles',denominators[t],'mean',round(v/denominators[t],6))
        print('different flags',[(x['block'],x['group'],x['diffs'])for x in sel if x['diffs']])
if __name__=='__main__':main()
