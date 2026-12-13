#pragma once
#include "inventory.hpp"
namespace views{
using namespace inventory;
struct Tags{
    V<u> tag;
    u n=0;
    void build(const Block&z,const Lap&l){
        auto thin=late::colour(z.l);
        n=z.n;tag.resize(n);
        for(u y=0;y<n;y++){
            u i=l.when[y];
            tag[i]=l.raw[i]|u(thin[l.psi[y]])<<8|u(l.raw[i])<<10|1u<<18;
        }
        for(u i:late::Collector::counts(l.raw,0,n)){
            auto x=l.raw[i];
            tag[i]=(tag[i]&511)|1u<<9|(x?u(l.raw[i-1])<<10:0u)|u(x)<<18;
        }
    }
    u agreement(const Twist&t,u limit)const{
        assert(t.c<n&&t.a<t.c);
        u j=0;
        for(;j<limit;j++)if(tag[(t.a+j)%n]!=tag[(t.c+j)%n])break;
        return j;
    }
};
inline V<Choice> filter(const V<Choice>&a,const Lap&l,const samegaps::Ledger&s,const Tags&t,u k){
    V<Choice> out;
    for(auto&x:a)if(Profile::of(x.twist,l,s).spelling&&t.agreement(x.twist,k)==k)out.push_back(x);
    return out;
}
}
