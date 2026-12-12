#pragma once
#include "separate.hpp"
namespace chords{
using namespace separate;
using Bits=std::array<u,Half::cap>;
struct Family{
    Bits adjacent{};
    std::array<u,2*Half::cap> bit{},mate{};
    u m=0;
    void build(const Half&h){
        adjacent={};m=h.times.size()/2;
        assert(m<=Half::cap);
        Bits seen{};u live=0;
        for(u j=0;j<2*m;j++){
            auto id=h.times[j].second;
            u mask=bit[j]=1u<<id;
            if(live&mask){mate[j]=seen[id];mate[seen[id]]=j;}
            else seen[id]=j;
            live^=mask;
            adjacent[id]^=live;
        }
        assert(!live);
        for(u j=0;j<m;j++){
            adjacent[j]^=1u<<j;
            assert(!(adjacent[j]>>j&1));
            for(u k=0;k<j;k++)assert((adjacent[k]>>j&1)==(adjacent[j]>>k&1));
        }
    }
    u cycles(u s)const{
        u seen=0,n=2*m,count=0;
        wide visited=0;
        for(u j=0;j<n;j++)if(!(visited>>j&1)){
            count++;u i=j;
            do{
                assert(!(visited>>i&1));visited|=wide(1)<<i;seen++;
                u k=s&bit[i]?mate[i]:i;i=k+1==n?0:k+1;
            }while(i!=j);
        }
        assert(seen==n);return count;
    }
    u nullity(u s)const{
        Bits pivot{};u d=0;
        for(u i=0;i<m;i++)if(s>>i&1){
            u v=adjacent[i]&s;
            while(v&&pivot[std::countr_zero(v)])v^=pivot[std::countr_zero(v)];
            if(v)pivot[std::countr_zero(v)]=v;
            else d++;
        }
        return d;
    }
    // Emit the current choice (empty extension) and branch on
    // the least selected remaining row and its least selected
    // neighbor. A single alternating 2-by-2 principal pivot.
    template<class F>static bool visit(const Bits&rows,u available,u chosen,F&f){
        if(!f(chosen))return false;
        while(available){
            u i=std::countr_zero(available);available&=available-1;
            u a=rows[i]&available,nb=a,keep=available;
            while(nb){
                u j=std::countr_zero(nb);nb&=nb-1;
                keep^=1u<<j;
                u mask=chosen|(1u<<i)|(1u<<j);
                if(std::popcount(keep)<2){
                    if(!f(mask))return false;
                    continue;
                }
                Bits updated;
                auto b=rows[j]&keep;
                for(u h=keep;h;h&=h-1){
                    u k=std::countr_zero(h);
                    u left=(0u-((b>>k)&1))&a;
                    u right=(0u-((a>>k)&1))&b;
                    updated[k]=rows[k]^left^right;
                }
                if(!visit(updated,keep,mask,f))return false;
            }
        }
        return true;
    }
    template<class F>bool run(F f)const{return visit(adjacent,(1u<<m)-1,0,f);}
};
struct Tests{
    void run(){
        std::mt19937 g{172941};
        wide tried=0,got=0,graphs=0;
        Half h;Family a;
        auto trial=[&](){
            a.build(h);u n=1u<<a.m;
            Bytes hit(n);u count=0;
            auto accept=[&](u x){assert(!hit[x]++&&a.cycles(x)==1);count++;return true;};
            assert(a.run(accept));assert(count==h.count());
            for(u s=0;s<n;s++){
                auto c=a.cycles(s);
                assert(c==1+a.nullity(s));
                assert(hit[s]==(c==1));
            }
            tried+=n;got+=count;graphs++;
        };
        for(u n=1;n<=14;n++){
            h.times.clear();for(u j=0;j<2*n;j++)h.times.emplace_back(j,j/2);
            if(n<=4){
                do{trial();}while(std::next_permutation(h.times.begin(),h.times.end(),
                    [](const auto&x,const auto&y){return x.second<y.second;}));
            }else for(u i=0;i<250;i++){std::shuffle(h.times.begin(),h.times.end(),g);trial();}
        }
        std::cerr<<"chord graphs "<<graphs<<" tested "<<tried<<" assignments, single "<<got<<'\n';
    }
};
}
