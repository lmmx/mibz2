#pragma once
#include "form.hpp"
#include <immintrin.h>
namespace central{
struct Fast:Code{
    template<int mode>[[gnu::noipa]] void make(const Order&x){
        int n=x.widths.size(),m=x.m;
        int a=0;
        for(int j=0;j<n;j++){int e=x.out[j];src[e]=a;a+=x.widths[e];}
        assert(a==x.m);
        U*p=aux.data();int b=0;
        if constexpr(mode==2||mode==3)std::fill_n(p,m,0u);
        U last=~0u;
        const __m256i inc=_mm256_setr_epi32(0,1,2,3,4,5,6,7);
        for(int i=0;i<n;i++){
            int e=x.in[i];
            U v=(U(e)<<16)|U(src[e]);
            int w=x.widths[e];
            if constexpr(mode==0){
                for(int j=0;j<w;j++)p[b+j]=v+j;
            }else if constexpr(mode==1){
                for(int j=0;j<w;j+=8)
                    _mm256_storeu_si256((__m256i*)(p+b+j),_mm256_add_epi32(inc,_mm256_set1_epi32(v+j)));
            }else{
                U delta=v-U(b);
                p[b]=delta-last;last=delta;
            }
            b+=w;
        }
        assert(b==x.m);
        if constexpr(mode==2){
            U sum=~0u;
            for(int i=0;i<m;i++){sum+=p[i];p[i]=sum+U(i);}
        }
        if constexpr(mode==3){
            __m256i carry=_mm256_set1_epi32(-1);
            for(int i=0;i<m;i+=8){
                auto u=_mm256_loadu_si256((__m256i*)(p+i));
                u=_mm256_add_epi32(u,_mm256_slli_si256(u,4));
                u=_mm256_add_epi32(u,_mm256_slli_si256(u,8));
                auto ends=_mm256_shuffle_epi32(u,255);
                u=_mm256_add_epi32(u,_mm256_permute2x128_si256(ends,ends,8));
                u=_mm256_add_epi32(u,carry);
                carry=_mm256_permutevar8x32_epi32(u,_mm256_set1_epi32(7));
                _mm256_storeu_si256((__m256i*)(p+i),_mm256_add_epi32(u,_mm256_add_epi32(inc,_mm256_set1_epi32(i))));
            }
        }
        seed=p[0];
    }
    [[gnu::noipa]] void second(int m){
        for(int i=0;i<m;i++)link[i]=aux[uint16_t(aux[i])];
    }
};
} // central
