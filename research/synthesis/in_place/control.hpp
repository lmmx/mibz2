#pragma once
#include "payload.hpp"
namespace shuffle_group{
// A matched control uses the four 16-byte shuffles from src/runs.rs,
// but the same trusted 8-bit symbols and full-width records as this test.
struct Single{
    __m128i aa,ab,ba,bb;
    void make(int r){
        alignas(16) B q[4][16];std::memset(q,0x80,sizeof q);
        for(int i=0;i<32;i++){
            int k=i==0?r:(i<=r?i-1:i);
            q[(i/16)*2+k/16][i%16]=k%16;
        }
        aa=_mm_load_si128((__m128i*)q[0]);ab=_mm_load_si128((__m128i*)q[1]);
        ba=_mm_load_si128((__m128i*)q[2]);bb=_mm_load_si128((__m128i*)q[3]);
    }
};
struct Unit{
    alignas(64) Single steps[32];
    Unit(){for(int i=0;i<32;i++)steps[i].make(i);}
};
extern const Unit seq;
struct Mtf{
    __m128i a,b;B rest[256]{};
    explicit Mtf(const Bytes&alpha){
        B x[32]{};
        std::memcpy(x,alpha.data(),min(alpha.size(),size_t(32)));
        if(alpha.size()>32)std::memcpy(rest,alpha.data()+32,alpha.size()-32);
        a=_mm_loadu_si128((__m128i*)x);b=_mm_loadu_si128((__m128i*)(x+16));
    }
    __attribute__((noinline)) D outside(unsigned r){
        B x=rest[r-32];
        std::memmove(rest+1,rest,r-32);rest[0]=_mm_extract_epi8(b,15);
        b=_mm_alignr_epi8(b,a,15);a=_mm_insert_epi8(_mm_slli_si128(a,1),x,0);
        return x;
    }
    inline D read(unsigned r){
        if(__builtin_expect(r>=32,0))return outside(r);
        auto&m=seq.steps[r];
        auto s=_mm_or_si128(_mm_shuffle_epi8(a,m.aa),_mm_shuffle_epi8(b,m.ab));
        b=_mm_or_si128(_mm_shuffle_epi8(a,m.ba),_mm_shuffle_epi8(b,m.bb));a=s;
        return _mm_extract_epi8(s,0);
    }
};
inline D* convert(const B*s,int n,D*z,const Bytes&alpha){
    Mtf mtf(alpha);--n;
    unsigned i=0;D lead=1;
    while(int(i)<n&&s[i]<2){lead=digit(lead,s[i]+1);++i;}
    if(lead!=1)*z++=(D(alpha[0])<<24)|(lead-1);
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
            *z++=count|(mtf.read(s[l+p]-1)<<24);
        }
    }
    return z;
}
template<int W>struct BaseLine{
    Decoder<W,3,WHOLE> decoder;
    Bytes temp=Bytes(910000);Totals f;
    template<bool Stats>Result run(const Block&x,D*z){
        auto a=decoder.template run<Stats>(x,temp.data());
        if constexpr(Stats)static_cast<Report&>(f)=decoder.f;
        return {z,convert(temp.data(),a.second,z,x.alpha),unsigned(a.first)};
    }
};
template<int W>struct Prior{
    Pack<W> t;Totals f;
    template<bool Stats>Result run(const Block&x,D*z){
        auto r=t.template run<Stats>(x,z);Mtf mtf(x.alpha);
        if constexpr(Stats)f=t.f;
        for(auto p=r.first;p<r.last;p++)*p=(*p>>8)|(mtf.read(*p&255)<<24);
        return r;
    }
};
}
