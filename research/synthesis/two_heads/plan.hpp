#pragma once
#include "../rotate/authority.hpp"
#include "optimize.hpp"
namespace tworeg {
using namespace policy;
inline U seed(const Delivery &d,const A &available,U forward=1){
    U lead=0;
    for(U k=1;k<=d.active;k++){
        U need=2*(k+min(d.active,k+forward)),room=available[d.first[k-1]];
        if(need>room)lead=max(lead,need-room);
    }
    return lead;
}
inline A horizon(const Delivery &d,const A &available,U credit){
    U f=d.active;
    A h(f+1,f);
    for(U k=f;k;k--){
        U cap=(credit+available[d.first[k-1]])/2;
        assert(cap>=k*2);
        h[k]=min(k==f?f:h[k+1],cap-k);
    }
    return h;
}
struct Fixed {
    U least=0;
    B choice;
    U probes=0;
    Fixed(const Delivery &d,const Layout &l,const Time&t){
        Constraints must(t.issue,d.ticks);
        assert(must.ok);
        U a=seed(d,t.free,0),b=4*l.f;
        while(a<b){
            U mid=a+(b-a)/2;
            auto h=horizon(d,t.free,mid);
            auto s=must.match(l.q,h);
            if(!s.empty())b=mid;
            else a=mid+1;
            probes++;
        }
        least=a;
        choice=must.match(l.q,horizon(d,t.free,a));
        assert(choice.size()==d.m);
    }
};
} // namespace tworeg
