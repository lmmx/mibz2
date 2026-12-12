#pragma once
#include "ragged.hpp"
namespace observe{
using namespace ragged;
struct Shuffles{
    alignas(32) b masks[8][33][32];
    wide last[9];
    Shuffles(){
        for(u p=0;p<8;p++)for(u n=0;n<=32;n++)for(u j=0;j<32;j++){
            u k=(j&~7u)+((j-p)&7);
            masks[p][n][j]=k<n?b(k&15):128;
        }
        for(u i=0;i<=8;i++)last[i]=i==8?~wide(0):(wide(1)<<(8*i))-1;
    }
};
inline const Shuffles sh{};
inline wide word(const b*p){wide v;std::memcpy(&v,p,8);return v;}
inline wide sum2(Poly x){return wide(_mm_cvtsi128_si64(x))+wide(_mm_extract_epi64(x,1));}
using Vec=__m256i;
inline Vec read32(const b*p){return _mm256_loadu_si256(reinterpret_cast<const Vec*>(p));}
struct Result{u crc;wide sum;};
template<int W,bool Joint=false,class P>
Result read(const P&p){
    static_assert(W==8||W==16||W==32);
    static_assert(!Joint||W==16);
    u pos=0,complete=p.count&~7u;
    wide sum=0;Poly a=zero(),r=tab.start;Vec v=_mm256_setzero_si256();
    for(auto piece:p.logical){
        auto s=p.loan.data()+piece.pos;
        u n=piece.len;
        u normal=std::min(n,complete-std::min(complete,pos));
        u phase=pos&7;pos+=n;
        if constexpr(W==8){
            for(u j=0;j<(normal&~7u);j+=8)
                sum+=std::rotl(word(s+j),int(phase*8));
            if(normal&7)sum+=std::rotl(word(s+(normal&~7u))&sh.last[normal&7],int(phase*8));
        }else if constexpr(W==32){
            u i=0;
            for(;i+32<=normal;i+=32){
                auto x=_mm256_shuffle_epi8(read32(s+i),read32(sh.masks[phase][32]));
                v=_mm256_add_epi64(v,x);
            }
            if(normal>i){
                auto x=_mm256_shuffle_epi8(read32(s+i),read32(sh.masks[phase][normal-i]));
                v=_mm256_add_epi64(v,x);
            }
        }else{
            u i=0;
            for(;i+16<=normal;i+=16){
                auto z=load(s+i);
                a=_mm_add_epi64(a,_mm_shuffle_epi8(z,load(sh.masks[phase][16])));
                if constexpr(Joint)r=plus(pair(r,tab.k[0][16]),_mm_shuffle_epi8(z,tab.shorten[16]));
            }
            if(normal>i){
                auto z=load(s+i);
                a=_mm_add_epi64(a,_mm_shuffle_epi8(z,load(sh.masks[phase][normal-i])));
                if constexpr(Joint)r=plus(pair(r,tab.k[0][normal-i]),_mm_shuffle_epi8(z,tab.shorten[normal-i]));
            }
        }
        for(u i=normal;i<n;i++)sum+=s[i];
        if constexpr(Joint)if(n>normal)r=plus(pair(r,tab.k[0][n-normal]),chunk(s+normal,n-normal));
    }
    assert(pos==p.count);
    if constexpr(W==32)sum+=sum2(_mm_add_epi64(_mm256_castsi256_si128(v),_mm256_extracti128_si256(v,1)));
    if constexpr(W==16)sum+=sum2(a);
    if constexpr(Joint)return {~finish(r),sum};
    return {0,sum};
}
}
