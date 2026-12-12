#pragma once
#include "../anonymous/tape.hpp"
#include <immintrin.h>
namespace recency {
using namespace anonq;
struct Raw {
    Bytes rank;
    vector<int> width;
    int n=0;
    Raw()=default;
    explicit Raw(const Tape& t){
        int i=0;
        auto read=[&](){
            int v=0,p=1;
            while(t.a[i]<2){assert(p<=900000);v+=p*(t.a[i++]+1);p*=2;}
            return v;
        };
        auto add=[&](int r,int w){
            assert(r>=0&&r<int(t.alphabet.size()));
            width.push_back(w);rank.push_back(r);n+=w;
        };
        int lead=read();if(lead)add(0,lead);
        while(i<int(t.a.size())-1){
            int r=t.a[i++]-1;assert(r>0);add(r,1+read());
        }
    }
};
// Previous use is within lag K iff the rank falls to zero before
// inverting K moves. Continue decrementing below zero to encode its lag.
// Prepend rank-zero dummies. A dummy predecessor is an ordinary miss.
template<int K> inline Bytes lag(const Bytes& r){
    static_assert(1<=K&&K<=125);
    int n=r.size();
    Bytes dat(n+K+32,1),t(n+32);
    for(int i=0;i<n;i++)dat[i+K]=std::min(125,int(r[i]))+1;
    auto one=_mm256_set1_epi8(1);
    for(int i=0;i<n;i+=32){
        auto read=[&](int j){return _mm256_loadu_si256((const __m256i*)(dat.data()+K+i-j));};
        auto u=_mm256_sub_epi8(read(0),one);
        for(int j=1;j<K;j++)u=_mm256_add_epi8(u,_mm256_cmpgt_epi8(read(j),u));
        auto hit=_mm256_cmpgt_epi8(one,u);
        auto x=_mm256_and_si256(hit,_mm256_add_epi8(u,_mm256_set1_epi8(K)));
        _mm256_storeu_si256((__m256i*)(t.data()+i),x);
    }
    t.resize(n);
    for(int i=0;i<std::min(n,K);i++)if(t[i]>i)t[i]=0;
    return t;
}
// Independently identify which events expire without another near use.
// The live stack index advances each time a deeper name is moved.
// Freeze it at a high sentinel on an exact match.
template<int K> inline Bytes reuse(const Bytes& r){
    int n=r.size();
    Bytes dat(n+K+32,255),t(n+32);
    for(int i=0;i<n;i++)dat[i]=std::min(125,int(r[i]));
    for(int i=0;i<n;i+=32){
        auto u=_mm256_setzero_si256();
        for(int j=1;j<=K;j++){
            auto a=_mm256_loadu_si256((const __m256i*)(dat.data()+i+j));
            auto v=_mm256_cmpeq_epi8(a,u);
            u=_mm256_sub_epi8(u,_mm256_cmpgt_epi8(a,u));
            u=_mm256_blendv_epi8(u,_mm256_set1_epi8(126),v);
        }
        _mm256_storeu_si256((__m256i*)(t.data()+i),_mm256_cmpeq_epi8(u,_mm256_set1_epi8(126)));
    }
    t.resize(n);return t;
}
struct Meter {
    int miss=0,shorts=0,pushes=0,top=0,moves=0,least=0,peak=0,jumps=0;
    int deep=0,free=0,unit=0,local=0,longest=0;
    long long spaces=0;
};
struct Threads {
    vector<int> pred;
    Meter b;
    template<int K> void build(const Bytes& r,int sigma,bool forward=false){
        auto p=lag<K>(r);
        int n=r.size();
        pred.assign(n,0);
        Bytes out(n);
        for(int j=0;j<n;j++)if(p[j]){assert(!out[j-p[j]]);out[j-p[j]]=255;}
        if(forward)assert(out==reuse<K>(r));
        // Oldest first. A negative predecessor names an initial slot.
        vector<int> cold;
        for(int i=sigma;i>0;i--)cold.push_back(-i);
        for(int i=0;i<n;i++){
            int h=i-1-K;
            if(h>=0&&!out[h]){cold.push_back(h);++b.pushes;}
            assert(int(cold.size())<=sigma);
            if(p[i]){
                ++b.shorts;pred[i]=i-p[i];continue;
            }
            ++b.miss;
            int a=sigma-1-r[i],m=int(cold.size())-a-1;
            assert(a>=0&&m>=0);
            b.moves+=m;b.least+=std::min(a,m);b.top+=m==0;
            b.deep+=r[i]>=K;b.free+=m<8;
            b.peak=std::max(b.peak,m);
            pred[i]=cold[a];
            cold.erase(cold.begin()+a);
        }
        int depth=0;
        vector<int> len(n);
        for(int i=0;i<n;i++){
            int j=pred[i];
            if(j<0){++b.unit;continue;}
            len[i]=(p[i]?1+len[j]:0);
            b.local+=len[i]>8;
            depth=std::max(depth,len[i]);
            b.spaces+=i-j;b.longest=std::max(b.longest,i-j);
            b.jumps+=(i>>5)!=(j>>5);
        }
        chain=depth;
    }
    int chain=0;
    void audit(const Bytes& r,int sigma)const{
        vector<int> a;
        for(int i=0;i<sigma;i++)a.push_back(-1-i);
        for(int i=0;i<int(r.size());i++){
            int j=r[i];assert(a[j]==pred[i]);
            a.erase(a.begin()+j);a.insert(a.begin(),i);
        }
    }
};
}
