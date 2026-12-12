#pragma once
#include "../diagonal/test.hpp"
#include <bits/stdc++.h>
#include <immintrin.h>
namespace word {
using namespace std;
using U=uint64_t;
using C=uint32_t;
constexpr C g=0x04c11db7;
inline U low(int w){return w==64?~U(0):(U(1)<<w)-1;}
inline U carry(U a,U b){return _mm_cvtsi128_si64(_mm_clmulepi64_si128(_mm_cvtsi64_si128(a),_mm_cvtsi64_si128(b),0));}
// Polynomial reciprocal, x^64 div (x^32+g). The quotient of a
// 64-bit word u is the high half of u times this reciprocal.
constexpr U recip(){
    U r=U(g)<<32,q=U(1)<<32;
    for(int i=31;i>=0;i--)if((r>>(32+i))&1){q^=U(1)<<i;r^=((U(1)<<32)|g)<<i;}
    return q;
}
inline C reduce(U u){
    auto v=_mm_clmulepi64_si128(_mm_cvtsi64_si128(u),_mm_cvtsi64_si128(recip()),0);
    U q=_mm_cvtsi128_si64(_mm_srli_si128(v,8));
    return C(u^carry(q,g));
}
inline C mul(C a,C b){return reduce(carry(a,b));}
inline C eighth(C a){for(int i=0;i<3;i++)a=mul(a,a);return a;}
struct Crc {
    C rem=0,pow=1;
    void prepend(U flags,int n){
        rem^=mul(reduce(flags),pow);
        C k=n==64?mul(g,g):reduce(U(1)<<n);
        pow=mul(pow,k);
    }
    C finish()const{return ~(mul(eighth(rem),g)^mul(eighth(pow),~0u));}
};
// The last position of the entire input occupies the low bit.
struct Bits {
    int size;
    vector<U> v;
    explicit Bits(int n):size(n),v((n+63)/64+1){}
    explicit Bits(const diag::Bytes& a):Bits(int(a.size())){
        for(int i=0;i<size;i++){int j=size-1-i;v[j/64]|=U(a[i])<<(j%64);}
    }
    U load(int i,int n)const{
        assert(0<=i&&i+n<=size&&n>0&&n<=64);
        int t=i&63;
        U a=v[i>>6]>>t;
        if(t&&t+n>64)a|=v[(i>>6)+1]<<(64-t);
        return a&low(n);
    }
    void set(int i,int n,U u){
        assert(0<=i&&i+n<=size&&n>0&&n<64&&u<=low(n));
        int t=i&63,j=i>>6;
        v[j]=(v[j]&~(low(n)<<t))|(u<<t);
        if(t+n>64)v[j+1]=(v[j+1]&~low(n+t-64))|(u>>(64-t));
    }
};
struct Summary {
    int n=0,z=0,ones=0,bits=0,sweeps=0,terms=0,steps=0,read=0,peak=0;
    C crc=0;
};
using Hist=vector<pair<int,int>>;
template<class Check>
Summary backward(const Bits& packed,const Hist& hist,int word,Check check){
    Summary b;
    b.n=packed.size;int zero=0;
    for(auto [a,w]:hist){
        b.z+=w;
        if(a){b.bits+=32-__builtin_clz(w);++b.sweeps;}
        else zero=w;
    }
    Bits del(b.bits);
    int seen=0;
    Crc r;
    for(int end=b.z;end>0;){
        int size=min(word,end),start=end-size;
        U bits=packed.load(b.n-end,size),answer=0;
        auto take=[&](int lo,int hi){
            lo=max(lo,start);hi=min(hi,end);
            if(lo<hi)answer|=bits&(low(end-lo)^low(end-hi));
        };
        take(0,zero);
        int base=0,live=b.z-zero,prev=0,right=seen,off=0;
        int first=zero;
        seen+=__builtin_popcountll(bits);++b.terms;
        int power=0;
        for(auto [h,c]:hist){
            if(first>=end||!bits)break;
            if(!h)continue;
            int k=__builtin_popcountll(bits);
            base+=(h-prev)*live;
            int field=32-__builtin_clz(c);
            int before=del.load(off,field);
            assert(0<=before&&before<=c&&right>=before&&k<=live-right);
            U a=packed.load(b.n-b.z-base+right,k);
            bits=_pdep_u64(a,bits);
            int gone=k-__builtin_popcountll(a);
            assert(gone+before<=c);
            del.set(off,field,before+gone);
            take(first,first+c);
            off+=field;right-=before;first+=c;prev=h;live-=c;
            b.read+=k;++b.steps;++power;
        }
        b.peak=max(power,b.peak);
        b.ones+=__builtin_popcountll(answer);
        check(start,end,answer);
        r.prepend(answer,size);end=start;
    }
    assert(b.steps<=b.sweeps+(b.n-b.z)/word);
    b.crc=r.finish();return b;
}
}
