#pragma once
#include "payload.hpp"
#include <cmath>
namespace blinds{
using namespace payload;
using Triple=std::array<b,3>;
using Tape=V<u>;
struct Variant{
    Triple order; // actual touched slots in order, not their arriving names
    Tape words;
    bool operator==(const Variant&)const=default;
};
struct Choice{
    V<Variant> items;
    u j=0,x=0,actual=0;
    // A local alphabet is the identity on *slot numbers*. No query
    // about the true letters, histogram, MTF entry or downstream order.
    void classify(const Block&z,u at,u first,std::span<const u> v){
        assert(v.size()>=4&&v.size()<=50);
        j=at;x=first;actual=0;items.clear();
        for(u k=0;k<4;k++)if(v[k]<2)return;
        if(v[2]<3)return;
        Front identity;identity.n=z.used.n;
        std::iota(identity.s.begin(),identity.s.end(),0);
        Front out=identity;
        std::array<b,50> names;
        for(u k=0;k<v.size();k++)names[k]=out.pop(v[k]<2?0:v[k]-1);
        Triple orig{names[0],names[1],names[2]};
        Triple t=orig;std::sort(t.begin(),t.end());
        assert(t[0]<t[1]&&t[1]<t[2]);
        // Avoid the generic vectorised reverse inside next_permutation
        // on a three-byte array (GCC 14 warns of invalid wide stores).
        const Triple ascending=t;
        static constexpr b order[6][3]={{0,1,2},{0,2,1},{1,0,2},
                                         {1,2,0},{2,0,1},{2,1,0}};
        for(auto&ix:order){
            t={ascending[ix[0]],ascending[ix[1]],ascending[ix[2]]};
            if(!t[0]||t[2]==names[3])continue;
            std::array<u,50> seq;
            Front candidate=identity;
            bool ok=true;
            for(u k=0;k<v.size();k++){
                u a=candidate.rank(k<3?t[k]:names[k]);
                if(v[k]<2){
                    assert(!a);seq[k]=v[k];
                }else{
                    if(!a){ok=false;break;}
                    auto&book=z.book(at+k);seq[k]=a+1;
                    if(book.len[a+1]!=book.len[v[k]]){ok=false;break;}
                }
            }
            if(ok&&candidate==out){
                if(t==orig)actual=items.size();
                items.push_back({t,Tape(seq.begin(),seq.begin()+v.size())});
            }
        }
        assert(items.size()&&items[actual].order==orig);
        assert(std::equal(v.begin(),v.end(),items[actual].words.begin()));
    }
    bool cyclic()const{
        const Triple&t=items[actual].order;
        for(auto&i:items)if(t[0]!=i.order[0]&&t[1]!=i.order[1]&&t[2]!=i.order[2])return true;
        return false;
    }
    void check(const Block&z)const{
        Choice other;
        for(u i=0;i<items.size();i++){
            other.classify(z,j,x,items[i].words);
            assert(other.actual==i&&other.items==items);
        }
    }
    bool common(u p,const Bytes&f,const Bytes&l)const{
        if(p-x<3||f[x]!=f[x+2])return false;
        for(u k=0;k<3;k++)if(l[x+k]==f[x])return false;
        return true;
    }
    bool safe(const Bytes&l,const Tape&lf)const{
        for(u k=0;k<3;k++){
            bool four=true;
            u a=x+k;
            for(u r=1;r<=3;r++){
                a=lf[a];
                if(l[x+k]!=l[a]){four=false;break;}
            }
            if(four)return false;
        }
        return true;
    }
};
struct Basis{
    Bytes f;Tape lf,where;
    void build(const Bytes&l,const Tape&symbols){
        u x=0,place=1;where.resize(symbols.size());
        for(u j=0;j+1<symbols.size();j++){
            u v=symbols[j];where[j]=x;
            x+=v<2?place*(v+1):1;
            place=v<2?place*2:1;
        }
        assert(x==l.size());where.back()=x;
        std::array<u,256> hist{};for(auto a:l)hist[a]++;
        f.clear();for(u a=0;a<256;a++)f.insert(f.end(),hist[a],b(a));
        std::exclusive_scan(hist.begin(),hist.end(),hist.begin(),0u);
        lf.resize(x);
        for(u i=0;i<x;i++)lf[i]=hist[l[i]]++;
    }
};
static constexpr u sizes[]={4,5,6,8,12,16,24,32,50};
}
