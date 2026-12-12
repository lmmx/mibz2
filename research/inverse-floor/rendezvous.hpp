#pragma once
#include "difference.hpp"
#include <immintrin.h>
namespace burst {
// The absent rows are a disjoint union. Mark the two ends without an
// owner name. After the parity pass, a bit always means "present".
template<bool PACK>struct Slots{
    static constexpr u shift=PACK?9:6;
    V<wide> bits,samples;
    V<u> start;
    u mass=0,scans=0,hits=0,changes=0;
    void prepare(u n){
        bits.assign((n>>6)+1,0);
        start.resize((n>>shift)+1);
        if constexpr(PACK)samples.assign(start.size(),0);
        mass=scans=hits=changes=0;
    }
    void take(u x,u w){
        bits[x>>6]^=wide(1)<<(x&63);x+=w;
        bits[x>>6]^=wide(1)<<(x&63);
    }
    __attribute__((target("pclmul,popcnt")))
    void index(u n){
        wide prev=~wide(0);
        for(u j=0;j<bits.size();j++){
            auto x=bits[j];changes+=std::popcount(x);
            auto v=_mm_clmulepi64_si128(_mm_cvtsi64_si128(x),_mm_set1_epi64x(-1),0);
            auto y=wide(_mm_cvtsi128_si64(v))^prev;
            prev=0-(y>>63);
            if(j+1==bits.size())y&=(wide(1)<<(n&63))-1;
            bits[j]=y;
            if constexpr(PACK){
                u b=j>>3,k=j&7;
                if(!k)start[b]=mass;
                else samples[b]|=wide(mass-start[b])<<(9*(k-1));
            }else start[j]=mass;
            mass+=std::popcount(y);
        }
        assert(prev==~wide(0));
    }
    __attribute__((always_inline)) inline u rank(u x)const{
        u z=start[x>>shift];
        if constexpr(PACK){
            auto k=(x>>6)&7;
            if(k)z+=(samples[x>>shift]>>(9*(k-1)))&511;
        }
        return z+std::popcount(bits[x>>6]&((wide(1)<<(x&63))-1));
    }
    bool live(u x)const{return (bits[x>>6]>>(x&63))&1;}
    u next(u x,u end,bool want){
        u j=x>>6;
        while(x<end){
            ++scans;
            auto y=want?bits[j]:~bits[j];y&=~wide(0)<<(x&63);
            if(y)return std::min(end,(j<<6)+std::countr_zero(y));
            x=++j<<6;
        }
        return end;
    }
    wide bytes()const{return (bits.size()+samples.size())*8+start.size()*4;}
    wide capacity()const{return (bits.capacity()+samples.capacity())*8+start.capacity()*4;}
};
struct Bind {
    struct Match{u dest,key;};
    V<Match> edge;
    V<u> name;
    u m=0,mark=inf,active=0,whole=0,partial=0,frags=0,groups=0,visits=0,plain=0;
    void reset(){m=active=whole=partial=frags=groups=visits=plain=0;mark=inf;}
};
template<bool PACK>struct Meet : Bind{
    Slots<PACK>b;
    Ink *q=nullptr;
    V<u> remain;
    void init(Ink &r){
        reset();q=&r;b.prepare(q->n);remain.resize(q->p.size());
        for(u i=0;i<q->p.size();i++)remain[i]=q->p[i].w;
    }
    void skip(u j,u y,u w){
        auto t=q->p[j];assert(y>=t.to&&y+w<=t.to+t.w);
        b.take(t.from+(y-t.to),w);
        assert(remain[j]>=w);remain[j]-=w;
    }
    void seal(u,u,u){}
    void join(u j,u x,u w){
        assert(remain[j]==w&&q->p[j].from==x);
        b.take(x,w);remain[j]=0;
    }
    template<bool SINGLE=false>
    void issue(){
        m=b.mass;edge.resize(m);name.clear();
        std::array<u,256> next{},at{},left{};
        u dest=0;
        auto fill=[&](u x,u n,u label){
            assert(x+n<=m&&n);
            for(u i=0;i<n;i++)edge[x+i]={dest+i,label};
            dest+=n;
        };
        for(u j=0;j<q->p.size();j++){
            auto t=q->p[j];
            if(q->mark==j)mark=dest;
            if(t.a==256){
                ++plain;
                u a=t.to;
                if(!left[a]){
                    auto g=q->entrances[a][next[a]++];
                    left[a]=g.w;at[a]=SINGLE?g.x:b.rank(g.x);
                    ++groups;
                }
                assert(t.w<=left[a]);
                fill(SINGLE?b.rank(at[a]):at[a],t.w,a+1);
                left[a]-=t.w;at[a]+=t.w;
                continue;
            }
            u w=remain[j];
            if(!w)continue;
            auto label=257+u(name.size());
            name.push_back(j);++active;visits+=w;
            if(w==t.w){
                ++whole;++frags;fill(b.rank(t.to),w,label);
                continue;
            }
            ++partial;
            u x=t.from,end=t.from+t.w,old=dest;
            for(;;){
                x=b.next(x,end,true);if(x==end)break;
                u y=b.next(x,end,false);
                ++frags;fill(b.rank(t.to+(x-t.from)),y-x,label);x=y;
            }
            assert(dest-old==w);
        }
        assert(dest==m&&mark<m&&name.size()==active&&whole+partial==active);
    }
};
}
