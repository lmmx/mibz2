#pragma once
#include "ragged.hpp"
namespace position{
using namespace ragged;
using i64=std::int64_t;
constexpr u undo(u x){
    for(u i=0;i<8;i++){
        u bit=x&1;
        x=((x^((0u-bit)&poly))>>1)|(bit<<31);
    }
    return x;
}
constexpr u signedpower(i64 n){
    if(n>=0)return power(u(n));
    u v=1;wide t=wide(-n);
    for(u x=undo(1);t;t>>=1){if(t&1)v=mul(v,x);x=mul(x,x);}
    return v;
}
inline Poly value(u a){return _mm_cvtsi32_si128(int(a));}
struct Reg{Poly v;};
struct Factors{
    static constexpr u rad=1024,mask=rad-1,limit=rad*rad;
    struct Entry{Poly lo,hi;};
    Entry pos[rad];u repeats[256];
    Factors(){
        for(u i=0;i<rad;i++){
            pos[i]={_mm_set_epi64x(power(i+8),power(i)),value(power(i*rad))};
        }
        repeats[0]=0;
        for(u i=1;i<256;i++)repeats[i]=mul(repeats[i-1],256)^1;
    }
    static Poly step(Poly s,i64 n){
        u a=signedpower(n);
        return pair(s,_mm_set_epi64x(mul(a,power(8)),a));
    }
    Poly moved(Poly s,u distance)const{
        if(distance>=limit)return step(s,distance);
        auto a=pos[distance&mask].lo;
        auto c=pos[distance/rad].hi;
        auto l=_mm_clmulepi64_si128(a,c,0x00);
        auto h=_mm_clmulepi64_si128(a,c,0x01);
        return plus(_mm_clmulepi64_si128(s,l,0x00),_mm_clmulepi64_si128(s,h,0x01));
    }
    Poly ink(u offset,b letter,u count)const{
        Poly word=value(letter);
        if(count!=1)word=_mm_clmulepi64_si128(word,value(repeats[count]),0x00);
        if(offset>=limit)return step(word,offset);
        Poly k=_mm_clmulepi64_si128(pos[offset&mask].lo,pos[offset/rad].hi,0x00);
        return _mm_clmulepi64_si128(word,k,0x00);
    }
    Poly relocate(Poly delta,i64 offset)const{
        return offset>=0?moved(delta,u(offset)):step(delta,offset);
    }
    static u end(Poly total,u n){return ~finish(plus(total,step(tab.start,n)));}
};
inline const Factors powerbook{};
}
