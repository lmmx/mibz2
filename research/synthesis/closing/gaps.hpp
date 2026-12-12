#pragma once
#include "close.hpp"
namespace closing{
struct Gaps{
    int chains=0,rings=0,names=0,marked=0,many=0,maximum=0,visits=0,cut_gaps=0;
    explicit Gaps(const Reader&s){
        auto&g=s.g;auto&a=s.data;
        VI step(g.n,-1);
        Bytes valid(g.n),in(g.n),cut(g.n),seen(g.n);
        for(auto e:a.e)for(int t=1;t<e.w;t++)valid[e.l+t]=1;
        for(auto e:a.e)for(int t=1;t<e.w;t++)if(valid[e.f+t]){
            int to=e.f+t;assert(!in[to]);in[to]=1;
            step[e.l+t]=to;
        }
        int base=0;
        for(int i=0;i<int(g.arcs.size());i++){
            auto e=g.arcs[i];
            if(s.edge[i].cut>=0){
                names++;cut_gaps+=e.len-1;
                for(int t=1;t<e.len;t++){
                    assert(valid[base+t]&&in[base+t]);
                    cut[base+t]=1;
                }
            }
            base+=e.len;
        }
        assert(base==g.n);
        auto walk=[&](int x,bool ring){
            int cost=0,i=x;
            while(i>=0&&!seen[i]){
                assert(valid[i]);
                seen[i]=1;visits++;
                cost+=cut[i];i=step[i];
            }
            assert(ring?(i==x&&cost>0):i<0);
            maximum=max(maximum,cost);
            if(ring){rings++;return;}
            chains++;marked+=cost>0;many+=cost>1;
        };
        for(int i=0;i<g.n;i++)if(valid[i]&&!in[i])walk(i,false);
        for(int i=0;i<g.n;i++)if(valid[i]&&!seen[i])walk(i,true);
        assert(chains==int(g.arcs.size())-g.r&&visits==g.n-g.r);
        assert(names==s.z.cuts&&marked==s.z.clones&&cut_gaps==s.z.visits-names);
        assert(names+marked==s.z.closed);
    }
};
}// namespace closing
