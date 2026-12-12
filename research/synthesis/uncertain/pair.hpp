#pragma once
#include "path.hpp"
namespace partial {
struct CountBill{
    Price queries=0,recursion=0,both=0,limit=0,probes=0;
};
// Cumulative letter counts at all known cuts. The object itself never
// sees a single hidden row. It can ask for the cone of any one cut.
struct Joint {
    struct Fence{int t,l,h;};
    const Map& map;
    CountBill& f;
    vector<Fence> extra;
    Range cone(int x)const {
        ++f.probes;
        auto i=std::lower_bound(map.begin(),map.end(),x,[](Wire t,int x){return t.r+t.hi<x;});
        int y,z;
        if(i==map.end())y=z=map.back().r+1;
        else {
            y=min(i->r+1,max(i->l,x-i->hi));
            z=min(i->r+1,max(i->l,x-i->lo));
        }
        for(auto a:extra){
            y=max(y,a.l-max(0,a.t-x));
            z=min(z,a.h+max(0,x-a.t));
        }
        assert(y<=z);
        return {y,z};
    }
    Range power(int x,int k,int* varied=nullptr)const{
        Range u{x,x};
        while(k--){
            auto a=cone(u.l),b=u.l==u.h?a:cone(u.h);
            if(varied&&*varied<0&&u.l==u.h&&a.l!=a.h)*varied=u.l;
            u={a.l,b.h};
        }
        return u;
    }
    // Verify that all realizations give the reference difference.
    // One violating completion short-circuits.
    // -1 variation, 0 exceeded cap, +1 invariant.
    int all(int x,int y,int k,int value,int& budget){
        if(budget<=0){++f.limit;return 0;}
        --budget;++f.recursion;
        int cut=-1;
        auto a=power(x,k,&cut),b=power(y,k,&cut);
        if(b.l-a.l!=value||b.h-a.h!=value)return -1;
        if(a.l==a.h)return 1;
        ++f.both;
        assert(cut>=0);
        auto q=cone(cut);
        int m=(q.l+q.h)/2;
        // Try both extremes before going deep.
        for(int i:{q.l,q.h}){
            extra.push_back({cut,i,i});
            auto x1=power(x,k),y1=power(y,k);
            extra.pop_back();
            if(y1.l-x1.l!=value||y1.h-x1.h!=value)return -1;
        }
        extra.push_back({cut,q.l,m});
        int u=all(x,y,k,value,budget);extra.pop_back();
        if(u<0)return u;
        extra.push_back({cut,m+1,q.h});
        int v=all(x,y,k,value,budget);extra.pop_back();
        return min(u,v);
    }
    int query(int x,int y,int k,int value,int budget){
        ++f.queries;
        int a=all(x,y,k,value,budget);
        assert(extra.empty());
        return a;
    }
};
}
