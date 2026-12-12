#include "badge.hpp"
#include <random>
using namespace badge;
extern "C" [[gnu::noinline]] u residue32(wide d){
    auto z=_mm_clmulepi64_si128(value(u(d>>32)),_mm_cvtsi64_si128(mu()),0);
    auto q=_mm_srli_epi64(z,32);
    return u(d)^u(_mm_cvtsi128_si32(_mm_clmulepi64_si128(q,value(poly),0)));
}
extern "C" [[gnu::noinline]] wide chosen64(wide d,u m){return choose(d,m);}
extern "C" [[gnu::noinline]] u project32(Poly v,u h){return table<1>.norm({{v}},h)[0];}
extern "C" [[gnu::noinline]] wide project64(Poly v,u h,u m){return normal(v,h,m);}
int main(){
    std::mt19937_64 r(0xa6dd78e4);
    u count=0;
    for(u j=0;j<1000000;j++){
        wide d=j<2?0:j<4?~wide(0):j<68?wide(1)<<(j-4):r();
        u t=j<4?u(0u-(j&1)):j<68?u(1)<<(j&31):u(r());
        wide y=chosen64(d,t);
        assert(y>>32==t&&residue32(y)==residue32(d));
        wide f=d;
        for(int i=63;i>=32;i--)if((f>>i)&1)f^=((wide(1)<<32)|poly)<<(i-32);
        assert(f==residue32(d));
        Poly a=_mm_set_epi64x(r(),d);
        u h=j<68?j*127:u(r()&((1<<20)-1));
        u z=project32(a,h);
        wide b=project64(a,h,t);
        assert(b>>32==t&&residue32(b)==z&&finish(place(b,h))==finish(a));
        count++;
    }
    std::cout<<"one million quotient, high-field, position and independent reductions "<<count<<"\n";
}
