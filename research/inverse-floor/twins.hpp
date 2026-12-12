#pragma once
#include "payload.hpp"
#include <random>
namespace twins{
using namespace payload;
struct Twist{
    u i=0,x=0,a=0,c=0,t=inf;
    std::array<u,3> key{},val{};
    static bool make(const Block&z,const Lap&l,const V<u>&after,u k,Twist&h,bool equal=true){
        if(!k||k+2>=z.runs.size())return false;
        auto&r=z.runs[k];auto&s=z.runs[k+1];
        if(r.w!=1||s.w!=1)return false;
        u j=r.s,x=r.x;
        if(z.l[x-1]==z.l[x+1]||z.l[x]==z.l[x+2])return false;
        assert(z.symbol[j]>=2&&z.symbol[j+1]>=3&&s.s==j+1);
        for(u y:{x,x+1})if(!l.cut[y]||z.l[l.psi[y]]==z.l[x]||z.l[l.psi[y]]==z.l[x+1])return false;
        u a=z.symbol[j],b=z.symbol[j+1];
        // Original MTF ranks minus the offset for digits. Subtract
        // that offset on both sides of the comparison, then restore.
        u f=std::min(after[k],after[k+1]);
        u t=f==inf?inf:z.runs[f].s;
        if(t!=inf)assert(f>k+2&&z.symbol[t]>=2);
        u v=t==inf?0:z.symbol[t]+(f==after[k]?-1:1);
        assert(t==inf||(v>=2&&v<=z.used.n));
        h={k,x,std::min(l.when[x],l.when[x+1]),std::max(l.when[x],l.when[x+1]),t,
            {j,j+1,t},{b-(a>=b),a+(a<b),v}};
        if(equal)for(u m=0;m<3;m++)if(h.key[m]!=inf){
            auto&q=z.book(h.key[m]);
            if(q.len[z.symbol[h.key[m]]]!=q.len[h.val[m]])return false;
        }
        return true;
    }
    bool clear(const Bytes&busy)const{
        for(u j:key)if(j!=inf&&busy[j])return false;
        return true;
    }
    void take(Bytes&busy)const{
        for(u j:key)if(j!=inf)assert(!busy[j]++);
    }
    void set(V<u>&symbols)const{
        for(u j=0;j<3;j++)if(key[j]!=inf)symbols[key[j]]=val[j];
    }
    template<class F>void bits(const Block&z,F emit)const{
        for(u m=0;m<3;m++){
            u j=key[m];if(j==inf)continue;
            auto&r=z.book(j);auto a=z.symbol[j],b=val[m];
            assert(r.len[a]==r.len[b]);
            u v=r.code[a]^r.code[b];
            while(v){
                emit(z.bits[j+1]-1-std::countr_zero(v));v&=v-1;
            }
        }
    }
    std::pair<u,u> limits(const Block&z)const{
        u lo=inf,hi=0;
        bits(z,[&](u i){lo=std::min(lo,i);hi=std::max(hi,i);});
        assert(lo<=hi);return {lo,hi};
    }
};
inline V<u> next_letter(const Block&z){
    std::array<u,256> prev;prev.fill(inf);
    V<u> after(z.runs.size());
    for(u k=z.runs.size();k;){
        k--;b a=z.l[z.runs[k].x];after[k]=prev[a];prev[a]=k;
    }
    return after;
}
inline V<Twist> candidates(const Block&z,const Lap&l,u*prior=nullptr){
    auto after=next_letter(z);V<Twist> all;
    for(u k=1;k<z.runs.size();k++){
        Twist h;
        if(Twist::make(z,l,after,k,h))all.push_back(h);
        if(prior&&Twist::make(z,l,after,k,h,false))(*prior)++;
    }
    return all;
}
// Independently check simultaneous changes. This includes the
// alphabet at every move through ordinary full reparsing.
inline Block altered(const Block&z,const V<Twist>&which,Bytes&out){
    V<u> symbol=z.symbol;Bytes want=z.l,busy(symbol.size());
    for(auto&h:which){
        h.take(busy);h.set(symbol);std::swap(want[h.x],want[h.x+1]);
    }
    z.encode(out,symbol);
    Cursor cur{out,z.start};assert(cur.marker());Block a;a.parse(cur);
    assert(a.symbol==symbol&&a.l==want&&a.bits==z.bits&&a.end==z.end&&a.runs.size()==z.runs.size());
    for(u i=0;i<z.runs.size();i++){
        auto&u=z.runs[i];auto&v=a.runs[i];assert(u.w==v.w&&u.x==v.x&&u.s==v.s);
    }
    return a;
}
}
