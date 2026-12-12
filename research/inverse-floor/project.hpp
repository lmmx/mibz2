#pragma once
#include "book.hpp"
namespace chains {
struct Bound{u start,end,occ;};
struct TripleCover{
    array<V<Bound>,256> clusters;
    array<u,257> c{};
    u count=0,intersections=0;
    explicit TripleCover(const V<Strip>&l,u G=128,u gap=8192){
        for(auto [x,z,a]:l){
            auto&q=clusters[a];
            u y=c[a+1];c[a+1]+=z-x;
            if(!q.empty()){
                auto&b=q.back();
                u w=c[a+1]-b.occ;
                if(x-b.end<gap&&min(w,z-b.start-w)<=G){b.end=z;continue;}
            }
            q.push_back({x,z,y});++count;
        }
        partial_sum(c.begin(),c.end(),c.begin());
    }
    pair<u,u> bracket(u a,u p)const{
        auto&q=clusters[a];
        auto h=lower_bound(q.begin(),q.end(),p,[](Bound b,u k){return b.start<k;});
        if(h==q.begin())return {0,0};
        u s=h==q.end()?c[a+1]-c[a]:h->occ;
        auto b=*prev(h);
        if(p>=b.end)return {s,s};
        u low=max(b.occ+1,s-min(s,b.end-p));
        return {low,min(s-1,b.occ+p-b.start)};
    }
    V<u> starts(const V<Strip>&l){
        array<u,256> low{},high{};
        for(u a=0;a<256;a++){
            u x=c[a],z=c[a+1];
            for(u k=0;k<2&&x<z;k++){
                x=c[a]+bracket(a,x).first;
                z=c[a]+bracket(a,z).second;
            }
            low[a]=x;high[a]=z;
        }
        auto cur=c;V<u> ticks;
        for(auto [x,z,a]:l){
            u first=max(x,low[a]),end=min(z,high[a]);
            if(first<end){
                ++intersections;
                for(u y=first;y<end;y++)ticks.push_back(cur[a]+y-x);
            }
            cur[a]+=z-x;
        }
        return ticks;
    }
};
// The mark can join these updates. The separate implementation in U
// deliberately remains available as a check.
struct Marks{
    V<u> row;
    V<Pin> pin;
    V<Position> ring;
    V<u> frozen;
    explicit Marks(const Builder&b,const V<u>&r){
        V<Position> q;
        for(auto i:r)q.push_back({i,0});
        for(auto&step:b.moves)if(!q.empty()){
            V<pair<u,u>> sorted;
            for(u j=0;j<q.size();++j)sorted.emplace_back(q[j].row,j);
            sort(sorted.begin(),sorted.end());
            for(auto h:step){
                auto it=lower_bound(sorted.begin(),sorted.end(),make_pair(h.lo,0u));
                while(it!=sorted.end()&&it->first<h.hi){
                    auto&x=q[it->second];assert(x.row==it->first);
                    x={h.to+x.row-h.lo,x.shift+h.delay};++it;
                }
            }
        }
        auto&v=b.g.node;
        for(u i=0;i<q.size();i++){
            auto [y,w]=q[i];
            auto at=lower_bound(v.begin(),v.end(),y,[](const State&x,u rank){return x.hi<=rank;});
            if(at==v.end()||y<at->lo){frozen.push_back(r[i]);ring.push_back(q[i]);}
            else{row.push_back(r[i]);pin.push_back({u(at-v.begin()),y-at->lo,w});}
        }
    }
};
struct Hit{u from,offset;};
struct Prev{
    const Net&g;
    V<Cell> incoming;
    explicit Prev(const Net&n,const Link&t):g(n),incoming(n.mass){
        for(u j=0;j<g.mass;++j){
            auto c=t.slots[j];incoming[c.next]={j,c.label};
        }
    }
    Hit advance(Pin p,u step)const{
        u to=g.v[p.at].base+p.pos;
        u offset=p.shift;
        assert(offset<g.a[incoming[to].label].len);
        offset+=step;
        for(u i=0;i<=step;++i){
            auto x=incoming[to];
            u len=g.a[x.label].len;
            if(offset<len)return {x.next,offset};
            offset-=len;to=x.next;
        }
        assert(false);
    }
};
}
