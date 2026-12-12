#pragma once
#include "position.hpp"
#include <array>
namespace lift{
using namespace position;
template<u K>
struct Channels{
    static_assert(K==1||K==2||K==4);
    static constexpr u stride=8/K,max_word=4*K,base=1024,limit=base*base;
    struct States{Poly z[K];};
    using Check=std::array<u,K>;
    using Word=std::array<b,max_word>;
    Poly lo[base],hi[base],back[base],hiBack[base];
    Check ch[256];
    u repeats[256];
    static constexpr wide spreadmask=~wide(0)/((1u<<K)-1);
    static constexpr u undo_bits(u x,u n){
        for(u i=0;i<n;i++){
            u bit=x&1;x=((x^((0u-bit)&poly))>>1)|(bit<<31);
        }
        return x;
    }
    Channels(){
        u t=1,h=1,inv=undo_bits(1,32),rev=1;
        u scale=power(base/K),inverse=undo_bits(1,8*base/K);
        for(u i=0;i<base;i++){
            lo[i]=value(t);hi[i]=value(h);
            back[i]=_mm_set_epi64x(mul(inv,power(8)),inv);hiBack[i]=value(rev);
            t=mul(t,1u<<stride);h=mul(h,scale);inv=undo_bits(inv,stride);rev=mul(rev,inverse);
        }
        repeats[0]=0;
        for(u i=1;i<256;i++)repeats[i]=mul(repeats[i-1],1u<<stride)^1;
        for(u a=0;a<256;a++)for(u j=0;j<K;j++)ch[a][j]=u(_pext_u64(a,spreadmask<<j));
    }
    static States diff(const States&a,const States&c){
        States y;
        for(u i=0;i<K;i++)y.z[i]=plus(a.z[i],c.z[i]);
        return y;
    }
    static Poly cl(Poly a,Poly c){return _mm_clmulepi64_si128(a,c,0);}
    Poly weight(u h)const{
        assert(h<limit);return cl(lo[h&(base-1)],hi[h/base]);
    }
    void letter(States&v,u off,b a,u n)const{
        auto z=weight(off);
        if(n!=1){
            // Do not multiply z by the repeat code before multiplying
            // by the letter: the former may exceed 64 significant bits.
            for(u j=0;j<K;j++){
                auto x=cl(value(ch[a][j]),value(repeats[n]));
                v.z[j]=plus(v.z[j],cl(z,x));
            }
        }else for(u j=0;j<K;j++)v.z[j]=plus(v.z[j],cl(z,value(ch[a][j])));
    }
    void add(States&v,u off,const Check&res)const{
        auto z=weight(off);
        for(u j=0;j<K;j++)v.z[j]=plus(v.z[j],cl(z,value(res[j])));
    }
    Check norm(const States&v,u off)const{
        assert(off<limit);Check a;
        auto f=back[off&(base-1)],c=hiBack[off/base];
        auto loK=cl(f,c),hiK=_mm_clmulepi64_si128(f,c,0x01);
        for(u j=0;j<K;j++){
            auto z=plus(cl(loK,v.z[j]),_mm_clmulepi64_si128(hiK,v.z[j],0x10));
            a[j]=finish(z);
        }
        return a;
    }
    static u flatten(const Check&v){
        u t=0;
        for(u j=0;j<K;j++){
            u z=v[j];
            for(u k=1;k<K;k*=2)z=mul(z,z);
            for(u i=0;i<j;i++)z=forward(z);
            t^=z;
        }
        return t;
    }
    static Word unpack(const Check&v){
        Word word;
        if constexpr(K==1)std::memcpy(word.data(),&v[0],4);
        else{
            for(u k=0;k<max_word/8;k++){
                wide z=0;
                for(u j=0;j<K;j++)z|=_pdep_u64(v[j]>>(k*(64/K)),spreadmask<<j);
                std::memcpy(word.data()+8*k,&z,8);
            }
        }
        return word;
    }
    static u unseeded(const Check&v){return mul(flatten(v),power(4));}
    u end(const States&v,u n)const{
        return ~(unseeded(norm(v,0))^mul(~0u,power(n)));
    }
};
template<u K>inline const Channels<K> table{};
}
