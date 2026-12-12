#pragma once
#include "payload.hpp"
#include <immintrin.h>
namespace ragged{
using namespace payload;
using Poly=__m128i;
static_assert(std::endian::native==std::endian::little);
inline Poly load(const b*x){return _mm_loadu_si128(reinterpret_cast<const Poly*>(x));}
inline Poly zero(){return _mm_setzero_si128();}
inline Poly plus(Poly a,Poly b){return _mm_xor_si128(a,b);}
constexpr u forward(u x){return (x<<1)^((0u-(x>>31))&poly);}
constexpr u mul(u x,u y){
    u z=0;
    for(;y;y>>=1){if(y&1)z^=x;x=forward(x);}
    return z;
}
constexpr u power(u n){
    u z=1;
    for(u x=256;n;n>>=1){if(n&1)z=mul(z,x);x=mul(x,x);}
    return z;
}
constexpr u inverse(u seed){
    for(u j=0;j<32;j++){u v=seed&1;seed=((seed^((0u-v)&poly))>>1)|(v<<31);}
    return seed;
}
struct Table{
    Poly k[4][65],shorten[17],start;
    Table(){
        for(u i=0;i<4;i++)for(u j=0;j<=64;j++){
            u n=j<<(i*6);
            k[i][j]=_mm_set_epi64x(power(n+8),power(n));
        }
        for(u i=0;i<=16;i++){
            b v[16];for(u j=0;j<16;j++)v[j]=j<i?b(i-1-j):0x80;
            shorten[i]=load(v);
        }
        start=_mm_cvtsi32_si128(inverse(~0u));
    }
};
inline const Table tab{};
inline Poly chunk(const b*ptr,u n){
    // A real 16B load even for a partial. The owner provides >=15
    // allocated, initialized guard bytes at end of the storage.
    return _mm_shuffle_epi8(load(ptr),tab.shorten[n]);
}
inline Poly pair(Poly v,Poly k){
    return plus(_mm_clmulepi64_si128(v,k,0x00),_mm_clmulepi64_si128(v,k,0x11));
}
inline Poly shift(Poly v,u n){
    if(n<=64)return pair(v,tab.k[0][n]);
    // Full-range support for the supplied pin. At most four
    // nonzero radix-64 digits up to 16,777,215 bytes.
    assert(n<(1<<24));
    for(u i=0;n;n>>=6,i++)if(n&63)v=pair(v,tab.k[i][n&63]);
    return v;
}
constexpr wide mu(){
    // quotient of x^64 by P. Begin by cancelling the leading term.
    wide x=wide(poly)<<32,q=wide(1)<<32;
    for(int i=31;i>=0;i--)if((x>>(32+i))&1){
        q^=wide(1)<<i;x^=((wide(1)<<32)|poly)<<i;
    }
    return q;
}
inline u finish(Poly v){
    // v*x^32 -> degree <=94, then <=63. In a 64-bit polynomial
    // z, quotient by P is high32(high32(z) * floor(x^64/P)).
    Poly x=pair(v,tab.k[0][4]);
    auto y=plus(x,_mm_clmulepi64_si128(x,tab.k[0][0],0x11));
    auto z=_mm_clmulepi64_si128(_mm_srli_epi64(y,32),_mm_cvtsi64_si128(mu()),0);
    auto q=_mm_srli_epi64(z,32);
    return u(_mm_cvtsi128_si32(plus(y,_mm_clmulepi64_si128(q,_mm_cvtsi32_si128(poly),0))));
}
inline Poly seed(u init){return init==~0u?tab.start:_mm_cvtsi32_si128(inverse(init));}
struct Line{
    Poly state;
    explicit Line(Poly v):state(v){}
    void add(const b*p,u n){
        for(;n>=16;n-=16,p+=16)state=plus(pair(state,tab.k[0][16]),chunk(p,16));
        if(n)state=plus(pair(state,tab.k[0][n]),chunk(p,n));
    }
};
// Four partial remainders. Ages in bytes, oldest first in low
// bits. A single packed add is valid since no age ever exceeds 64.
struct Four{
    Poly a,c,d,e;
    u ages;
    explicit Four(Poly v):a(v),c(zero()),d(zero()),e(zero()),ages(0){}
    void take(const b*p,u n){
        u all=ages+0x01010101u*n;
        Poly w=plus(pair(a,tab.k[0][all&255]),chunk(p,n));
        a=c;c=d;d=e;e=w;ages=all>>8;
    }
    void add(const b*p,u n){
        if(n>=64){
            take(p,16);take(p+16,16);take(p+32,16);take(p+48,16);
            p+=64;n-=64;
            auto k=tab.k[0][64];
            for(;n>=64;n-=64,p+=64){
                a=plus(pair(a,k),chunk(p,16));c=plus(pair(c,k),chunk(p+16,16));
                d=plus(pair(d,k),chunk(p+32,16));e=plus(pair(e,k),chunk(p+48,16));
            }
        }
        for(;n>=16;n-=16,p+=16)take(p,16);
        if(n)take(p,n);
    }
    Poly close()const{
        return plus(plus(pair(a,tab.k[0][ages&255]),pair(c,tab.k[0][(ages>>8)&255])),
                    plus(pair(d,tab.k[0][ages>>16]),e));
    }
};
// No seed or scalar reductions on a piece. When possible, take
// the first full chunk directly rather than advancing zero.
inline Poly residue(const b*p,u n){
    if(n<=16)return n?chunk(p,n):zero();
    if(n<=64){
        Line s(chunk(p,16));s.add(p+16,n-16);return s.state;
    }
    Four v(zero());v.add(p,n);return v.close();
}
// Comparator matching the stock four-lane/table-finishing formula.
struct Slice{
    std::array<std::array<u,256>,16> table{};
    Slice(){
        table[0]=crctab;
        for(u i=1;i<16;i++)for(u j=0;j<256;j++)table[i][j]=feed(table[i-1][j],0);
    }
    template<u N>u unit(u v,const b*p)const{
        const auto&t=table;
        u z=t[N-1][(v>>24)^p[0]]^t[N-2][(v>>16&255)^p[1]]
                 ^t[N-3][(v>>8&255)^p[2]]^t[N-4][(v&255)^p[3]];
        for(u i=4;i<N;i++)z^=t[N-1-i][p[i]];
        return z;
    }
    u update(u v,const b*p,u n)const{
        for(;n>=16;n-=16,p+=16)v=unit<16>(v,p);
        if(n>=8){v=unit<8>(v,p);p+=8;n-=8;}
        for(;n;n--,p++)v=feed(v,*p);
        return v;
    }
    u apply(u v,const b*p,u n)const{
        if(n<128)return update(v,p,n);
        Poly a[4];
        for(u j=0;j<4;j++)a[j]=chunk(p+j*16,16);
        a[0]=plus(a[0],_mm_set_epi32(v,0,0,0));
        p+=64;n-=64;
        auto k=tab.k[0][64];
        for(;n>=64;n-=64,p+=64)for(u j=0;j<4;j++)a[j]=plus(pair(a[j],k),chunk(p+j*16,16));
        b tail[64];
        for(u j=0;j<4;j++)_mm_storeu_si128(reinterpret_cast<Poly*>(tail+16*j),
           _mm_shuffle_epi8(a[j],tab.shorten[16]));
        return update(update(0,tail,64),p,n);
    }
};
inline const Slice sliced{};
}
