#pragma once
#include "pathpick.hpp"
namespace residence{
struct Radius{
    struct Choice{u count=0,m1=0,m2=0,work=0,phase=0;wide sum=0,hash=0;};
    Paths arm;
    V<u> chosen,parent;V<wide> cost;
    // Every full w-window contains at least one actual query.
    // A virtual query at -1 seeds the recurrence. The edge to n
    // is free, making both terminal runs shorter than w.
    wide place(u w){
        auto n=u(arm.price.size());
        parent.resize(n+2);cost.resize(n+2);cost[0]=0;
        u k=0;
        for(u i=1;i<=n+1;i++){
            while(k+w<i)k++;
            u m=k;
            for(u j=k+1;j<i;j++)if(cost[j]<cost[m])m=j;
            parent[i]=m;cost[i]=cost[m]+(i>n?0:arm.price[i-1]);
        }
        chosen.clear();
        for(u i=parent[n+1];i;i=parent[i])chosen.push_back(i-1);
        std::reverse(chosen.begin(),chosen.end());
        return cost[n+1];
    }
    Choice price(const Chain&c,u w,u phase){
        auto&k=arm.kept;k.lines=c.lines;k.rows.clear();k.n=k.offers=0;
        Choice q;q.phase=phase;
        u at=0;
        auto update=[&](u i){
            assert(at<=i&&i-at<w);at=i+1;
            k.see(c.rows[i],true);
            q.hash=q.hash*509+i+1;
            q.sum+=arm.price[i];
        };
        if(phase==w){for(auto i:chosen)update(i);}
        else for(u i=phase;i<c.n;i+=w)update(i);
        assert(c.n-at<w);
        q.count=k.n;
        q.m1=arm.optimal(k,512);
        q.m2=arm.optimal(k,4096);
        q.work=q.count*4+q.m1*8+q.m2*24;
        return q;
    }
};
}
