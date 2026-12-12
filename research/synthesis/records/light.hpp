#pragma once
#include "transfer.hpp"
namespace records{
struct Narrow:Result{
    alignas(16) Byte shift[16][16];
    Narrow(){
        for(int i=0;i<16;i++)for(int j=0;j<16;j++)shift[i][j]=j==0?i:j<=i?j-1:j;
    }
    [[gnu::noipa]] void run(const Raw&r,int m){
        Byte a[256];std::iota(a,a+256,0);
        U clock[256]={},end=0;
        auto top=_mm_loadu_si128((const __m128i*)a);
        int n=int(r.rank.size());
        for(int i=0;i<n;i++){
            int k=r.rank[i];
            if(k<16)top=_mm_shuffle_epi8(top,_mm_load_si128((const __m128i*)shift[k]));
            else{
                Byte b=a[k];
                std::memmove(a+17,a+16,k-16);
                a[16]=_mm_extract_epi8(top,15);top=_mm_insert_epi8(_mm_slli_si128(top,1),b,0);
            }
            U t=_mm_cvtsi128_si32(top)&255;
            answer[i]=(t<<24)+(end-clock[t]);end+=r.width[i];clock[t]=end;
        }
        (void)m;
    }
};
struct Layer:Sweep{
    struct Op{int t,u,amount,d;};
    template<class On>inline void issue(const Raw&r,int m,On apply){
        assert(m<128);
        auto h0=_mm_set1_epi8(m),b0=h0;
        std::fill_n(h,m,m);std::fill_n(bias,m+1,m);
        auto ones=_mm_set1_epi8(1);
        int n=int(r.rank.size());
        for(int i=0;i<n;i++){
            int k=r.rank[i];
            auto v=_mm_set1_epi8(k);
            auto gt=_mm_cmpgt_epi8(h0,v);
            int mask0=_mm_movemask_epi8(gt);
            auto rest=_mm_slli_si128(gt,1);
            auto g=_mm_blendv_epi8(_mm_add_epi8(_mm_min_epu8(h0,v),ones),h0,rest);
            auto b1=_mm_add_epi8(b0,_mm_andnot_si128(rest,ones));
            int d,a,t,u;
            if(mask0){
                d=__builtin_ctz(mask0);
                auto pos=_mm_add_epi8(_mm_setr_epi8(0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0),_mm_set1_epi8(d));
                int bt=_mm_cvtsi128_si32(_mm_shuffle_epi8(b0,pos));
                a=_mm_cvtsi128_si32(_mm_shuffle_epi8(h0,pos))&255;
                t=bt&255;u=d<15?(bt>>8)&255:bias[16];
            }else{
                d=16;
                while(h[d]<=k){h[d]++;bias[d]++;d++;}
                a=h[d];h[d]=k+1;t=bias[d]++;u=bias[d+1];
            }
            h0=g;b0=b1;
            apply(i,Op{t-a,u-a,a-k-1,d});
        }
    }
    template<bool over>inline void payload(int i,Op p,U&end,const Raw&r,int m){
        int j=p.d,t=p.t&255,u=p.u&255,q=p.amount;
        U v=load(j,t+q);
        if constexpr(over){
            if(q<=8&&t<=248&&u<=248){
                _mm256_storeu_si256((__m256i*)(area[j+1]+u),_mm256_loadu_si256((const __m256i*)(area[j]+t)));
            }else carry(j,t,u,q);
        }else carry(j,t,u,q);
        use(v,i,end,r.width[i]);
        set(0,m+i,v);
    }
    template<bool over>[[gnu::noipa]] void go(const Raw&r,int m){
        U end=0;
        for(int j=0;j<m;j++)set(0,m-j-1,init(j));
        issue(r,m,[&](int i,Op p){payload<over>(i,p,end,r,m);});
    }
};
} // records
