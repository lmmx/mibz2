#pragma once
#include "entry.hpp"
namespace direct {
// z[0] simulated opening rank. s[0..n) including end marker.
// A literal sets the high bit of the preceding counter. For
// each literal at i use nonzero bits through the next literal.
// On trusted inputs spans are at most 20. Guard two vector loads.
inline D* convert(const B* s,int n,D* z){
    --n;  // index of end
    unsigned i=0;
    D lead=256;
    while(int(i)<n&&s[i]<2){lead=digit(lead,s[i]+1);++i;}
    if(lead!=256)*z++=lead-256;
    auto val=[](const B* s){return _mm256_loadu_si256((const __m256i*)s);};
    auto nz=[](__m256i x){return unsigned(~_mm256_movemask_epi8(_mm256_cmpeq_epi8(x,_mm256_setzero_si256())));};
    auto lit=[](__m256i x){return unsigned(~_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x,_mm256_set1_epi8(1)),x)));};
    for(unsigned l=0;int(l)<n;l+=32){
        auto front=val(s+l),back=val(s+l+32);
        U bits=(U(lit(back))<<32)|lit(front);
        U fill=((U(nz(back))<<32)|nz(front))>>1;
        unsigned m=(int(l+32)>=n)?_bzhi_u32(bits,n-l):unsigned(bits);
        while(m){
            int p=__builtin_ctz(m);
            m&=m-1;bits&=bits-1;
            int q=__builtin_ctzll(bits);
            D count=_bzhi_u64(fill,q)>>p;
            *z++=(count<<8)|(s[l+p]-1);
        }
    }
    return z;
}
template<int W>struct Bitmap{
    Decoder<W,3,WHOLE> decoder;
    Bytes temp=Bytes(910000);
    template<bool Stats> Result run(const Block& x,D* z){
        auto a=decoder.template run<Stats>(x,temp.data());
        return {z,convert(temp.data(),a.second,z),unsigned(a.first)};
    }
};
}
