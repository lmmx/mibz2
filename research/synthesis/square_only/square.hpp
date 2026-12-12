#pragma once
#include "../local_swaps/switch.hpp"
namespace squares{
using namespace wiring;
inline V degree(const Public&g,const V&base){
    int n=g.size();V pos=order(base),ends(n+1),sp(n,-1),d(g.count());
    for(int i=0;i<g.count();i++){
        auto e=g.sw[i];int l=pos[e.x],r=pos[e.y];if(l>r)std::swap(l,r);
        sp[l]=i;ends[l+1]=ends[r+1]=1;
    }
    std::partial_sum(ends.begin(),ends.end(),ends.begin());
    V tree(n+1);
    for(int j=n;j-->0;)if(sp[j]>=0){
        int i=sp[j],h=std::max(pos[g.sw[i].x],pos[g.sw[i].y]);
        int c=0;for(int v=h;v;v-=v&-v)c+=tree[v];
        d[i]=ends[h]-ends[j+1]-2*c;
        assert(d[i]>=0);
        for(int v=h+1;v<=n;v+=v&-v)++tree[v];
    }
    return d;
}
struct Class {
    UF a;
    int split=0,lost=0,pairs=0;
    Class(const Graph&g,const V&base,const V&d,bool lap):a(g.n){
        Bytes skip(g.k);auto pos=order(base);
        if(lap)for(int i=0;i<g.k;++i)skip[i]=!d[i];
        auto crosses=[&](int i,int j){
            auto e=g.edges[2*i];auto f=g.edges[2*j];
            int x=pos[e.x],y=pos[e.y];if(y<x)std::swap(x,y);
            auto between=[&](int v){return pos[v]>x&&pos[v]<y;};
            return between(f.x)!=between(f.y);
        };
        g.parts(skip,[&](const V&r,const V&es,bool ring){
            int k=1;
            if(ring){
                int x=es.front()>>1,y=x;bool lock=true;
                for(int e:es)if(e/2!=x){
                    if(y!=x&&y!=e/2)lock=false;
                    y=e/2;
                }
                if(y!=x)lock=lock&&lap&&d[x]==1&&d[y]==1&&crosses(x,y);
                if(lock){
                    k=2;++split;lost+=r.size();pairs+=x!=y;
                }
            }
            for(int i=k;i<int(r.size());++i)a.merge(base[r[i-k]],base[r[i]]);
        });
    }
};
struct Delta{
    const Graph&g;
    V next,prev;
    int arcs=0,maxlen=0,cycles=0,ordinary=0;
    explicit Delta(const Graph&f):g(f),next(f.k,-1),prev(f.k,-1){
        for(int i=0;i<g.k;++i){
            auto d=g.edges[2*i+1];int p=g.a[0][d.x];
            if(p>=0&&g.a[0][d.y]==p){next[i]=p/2;prev[p/2]=i;++arcs;}
        }
        Bytes seen(g.k);
        for(int i=0;i<g.k;++i)if(prev[i]<0){
            int t=0;
            for(int v=i;v>=0;v=next[v]){seen[v]=1;++t;}
            maxlen=std::max(maxlen,t);
        }
        for(int i=0;i<g.k;++i)if(!seen[i]){
            ++cycles;int v=i;
            do{seen[v]=1;v=next[v];}while(v!=i);
        }
    }
    // The correction on each output independently. Reference is
    // held fixed, switches may be completely arbitrary.
    int at(int x,const Bytes&f,int&reads)const{
        int a=g.a[1][x];
        if(a>=0){++reads;if(f[a>>1])x=g.edges[a].other(x);}
        int b=g.a[0][x];
        if(b>=0){++reads;if(f[b>>1])x=g.edges[b].other(x);}
        return x;
    }
    // Return all flags with a fixed zero choice on each free cycle.
    Bytes recover(const V&u)const{
        auto orbit=[&](int x){int j=g.a[0][x];return j<0?x:std::min(x,g.edges[j].other(x));};
        Bytes ans(g.k),seen(g.k);
        auto carry=[&](int i){
            while(i>=0&&!seen[i]){
                auto e=g.edges[2*i+1];
                int p=next[i];
                if(p<0){
                    assert(orbit(e.x)!=orbit(e.y));
                    ans[i]=orbit(u[e.x])!=orbit(e.x);
                }else ans[i]=ans[p]^(u[e.x]!=e.x);
                seen[i]=1;i=prev[i];
            }
        };
        for(int i=0;i<g.k;i++)if(next[i]<0)carry(i);
        for(int i=0;i<g.k;i++)if(!seen[i]){
            seen[i]=1;carry(prev[i]);
        }
        return ans;
    }
};
}
