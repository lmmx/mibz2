#pragma once
#include "pricing.hpp"
#include <immintrin.h>
namespace residence{
constexpr u half[]={0,1,2,3,4,6,8,10,12,14,16,20,24,28,32,36,
        40,48,56,64,80,96,128,160,192,256,384,512,1024,2048,4096,8192};
constexpr u prices[]={0,4,6,8,10,11,12,13,14,15,16,17,18,19,20,21,22,24,26,28,30,32,34};
using Gains=std::array<wide,std::size(half)>;
inline wide simple(const V<fee>&a,u lambda,u toll){
    i64 buy=-i64(toll),out=0;
    for(auto x:a){
        buy=std::max(buy,out-i64(toll))+x-lambda;
        out=std::max(buy,out);
    }
    return out;
}
inline Gains sweep(const V<fee>&a,u lambda){
    Gains q{};
    for(u j=0;j<q.size();j+=8){
        auto limit=_mm256_slli_epi32(_mm256_loadu_si256((const __m256i*)(half+j)),9);
        auto z=_mm256_setzero_si256(),w=limit;
        for(u base=0;base<a.size();base+=32768){
            auto b=z;
            for(u i=base;i<std::min(u(a.size()),base+32768);i++){
                auto x=_mm256_set1_epi32(int(a[i])-int(lambda));
                auto y=_mm256_sub_epi32(x,w);
                b=_mm256_add_epi32(b,_mm256_max_epi32(y,z));
                w=_mm256_min_epi32(limit,_mm256_max_epi32(z,_mm256_sub_epi32(z,y)));
            }
            u s[8];std::memcpy(s,&b,sizeof(s));
            for(u k=0;k<8;k++)q[j+k]+=s[k];
        }
    }
    return q;
}
}
