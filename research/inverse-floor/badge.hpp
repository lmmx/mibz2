#pragma once
#include "lift.hpp"
namespace badge{
using namespace lift;
// D is a polynomial with degree at most 63. Only its high half
// participates in the quotient. The full monic divisor is essential
// when keeping more than the ordinary low 32 bits.
inline wide choose(wide d,u tag){
    auto hi=value(u(d>>32)^tag);
    auto q=_mm_clmulepi64_si128(hi,_mm_cvtsi64_si128(mu()),0);
    q=_mm_srli_epi64(q,32);
    constexpr wide divisor=(wide(1)<<32)|poly;
    return d^wide(_mm_cvtsi128_si64(_mm_clmulepi64_si128(q,_mm_cvtsi64_si128(divisor),0)));
}
inline wide normal(Poly v,u offset,u tag){
    auto&t=table<1>;
    assert(offset<t.limit);
    auto f=t.back[offset&(t.base-1)],c=t.hiBack[offset/t.base];
    auto l=t.cl(f,c),h=_mm_clmulepi64_si128(f,c,0x01);
    auto z=plus(t.cl(l,v),_mm_clmulepi64_si128(h,v,0x10));
    auto x=pair(z,tab.k[0][4]);
    auto y=plus(x,_mm_clmulepi64_si128(x,tab.k[0][0],0x11));
    return choose(wide(_mm_cvtsi128_si64(y)),tag);
}
inline Poly place(wide w,u offset){
    auto&t=table<1>;
    return t.cl(t.weight(offset),_mm_cvtsi64_si128(w));
}
}
