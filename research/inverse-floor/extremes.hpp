#pragma once
#include "membrane.hpp"
namespace extremes {
using namespace membrane;
struct Lattice {
    V<u> active,bad;
    Bytes side;
    template<class F>static void follow(const Dual&d,u x,F fn){
        for(u i=0;i<4;i++){
            u cap=0,y=d.target(x,i,cap);
            if(y!=Dual::nil&&cap)fn(y);
        }
    }
    template<class F>static void back(const Dual&d,u x,F fn){
        auto&r=d.row[x];
        if(r.parent!=Dual::nil)fn(r.parent);
        if(r.fall)fn(r.child);
        if(r.left&&d.row[x-1].side<int(d.price))fn(x-1);
        if(r.right&&r.side>-int(d.price))fn(x+1);
    }
    void solve(const Dual&d){
        // side 0 cannot be removed, 1 optional, 2 obligatory.
        side.assign(d.n,0);active.clear();bad.clear();
        for(u x=d.a;x<d.n;x++)if(d.row[x].used){
            side[x]=1+bool(d.row[x].depth);
            if(side[x]==1)active.push_back(x);
        }
        auto erase=[&](u x){
            assert(side[x]!=2);
            if(side[x]){bad.push_back(x);side[x]=0;}
        };
        for(u x:active)follow(d,x,[&](u y){if(!side[y])erase(x);});
        for(u i=0;i<bad.size();i++)back(d,bad[i],erase);
        for(u x:active)if(side[x])follow(d,x,[&](u y){assert(side[y]);});
        u j=0;for(u x:active)if(side[x])active[j++]=x;
        active.resize(j);
    }
    // SCCs are returned in postorder. Each successive prefix is a
    // legitimate extension of the least deletion at constant cost.
    V<u> index,lo,pile,part,ids,nodes;
    u serial=0;
    void visit(const Dual&d,u x,u depth){
        assert(side[x]==1&&depth<10000);
        lo[x]=index[x]=++serial;pile.push_back(x);side[x]=3;
        follow(d,x,[&](u y){
            if(side[y]==1){visit(d,y,depth+1);lo[x]=std::min(lo[x],lo[y]);}
            else if(side[y]==3)lo[x]=std::min(lo[x],index[y]);
        });
        if(lo[x]==index[x]){
            u k=0;
            for(;;){
                auto y=pile.back();pile.pop_back();side[y]=4;nodes.push_back(y);k++;
                if(y==x)break;
            }
            assert(k%d.price==0);part.push_back(k);ids.push_back(x);
        }
    }
    void lattice(const Dual&d){
        index.resize(d.n);lo.resize(d.n);part.clear();ids.clear();nodes.clear();pile.clear();serial=0;
        for(u x:active)if(side[x]==1)visit(d,x,0);
        assert(pile.empty()&&serial==active.size());
        // Every prefix is a minimum cut. Verify closure against each
        // node's membership and the order of its incident components.
        for(u x:active)side[x]=1;
        u at=0;
        for(u size:part){
            for(u i=0;i<size;i++)side[nodes[at+i]]=5;
            for(u i=0;i<size;i++)follow(d,nodes[at+i],[&](u y){assert(side[y]==5||side[y]==2);});
            at+=size;
        }
        assert(at==active.size());
    }
};
}
