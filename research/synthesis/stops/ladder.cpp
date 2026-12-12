#include "stops.hpp"
#include "chain_read.hpp"
#include <iostream>
using namespace chains;
// A one-vertex graph with L packets named 0..h. In increasing F
// order name 0 is v_h, 1 is v_0 and j+1 names v_j (1<=j<h).
int main(){
    std::cout<<"h,n,r,events,packets,moves,depth,chunks\n";
    for(u h:{2,4,8,16,32,64,128,255,512,1024,2048,4096}){
        auto name=[h](u j){return j==h?0:j+1;};
        Net base;
        for(u a=0;a<=h;++a){
            u j=a?a-1:h,width=2+j;
            base.a.push_back({0,0,width,1,base.mass,a,a});base.mass+=width;
        }
        base.v.push_back({0,base.mass,0,h+1,0,0});
        for(u a=0;a<=h;++a){
            u j=a?a-1:h;
            if(j)base.emit(base.v[0],name(j-1),1+j);
            base.emit(base.v[0],0,j?1:2);
        }
        Lift x(base,{0,0,0});
        Stops r(x.h,x.pin);
        assert(r.def[1]==none&&r.h.mass==h+2&&r.moves==uint64_t(h)*(h+1)/2);
        Link tour(r.h);
        V<bool> seen(r.h.mass);
        u i=0;
        for(u k=0;k<r.h.mass;++k){assert(!seen[i]);seen[i]=true;i=tour.slots[i].next;}
        assert(i==0);
        if(h<=255){
            V<u> v;
            for(auto q:base.r)v.push_back(q.id+(q.width<<8));
            Builder b(v);Net real(b);Lift y(real,pin(b,0));
            Stops t(y.h,y.pin);assert(t.moves==r.moves&&t.h.mass==r.h.mass);
            Truth check(v,false);u i=0;
            for(u w=0;w<base.mass;++w){i=check.P[i];assert((i==0)==(w+1==base.mass));}
        }
        std::cout<<h<<','<<base.mass<<','<<base.r.size()<<','<<r.h.mass<<','<<r.h.a.size()<<','<<r.moves<<','<<r.maxdepth<<','<<r.atoms<<'\n';
    }
}
