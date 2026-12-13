#pragma once
#include "spatial.hpp"
#include "samegaps.hpp"
namespace inventory{
using namespace spatial;
struct Profile{
    u k=0;
    bool lengths=false,spelling=false;
    static Profile of(const Twist&t,const Lap&l,const samegaps::Ledger&s){
        Profile v;
        auto&x=l.raw;auto n=u(x.size());
        auto price=s.eval(t);
        while(v.k<256&&x[(t.a+v.k)%n]==x[(t.c+v.k)%n])v.k++;
        v.lengths=price.tail;
        if(v.lengths){
            auto d=price.first.suffix;
            assert(t.c+d<=n);
            v.spelling=!d||!std::memcmp(x.data()+t.a,x.data()+t.c,d);
        }
        return v;
    }
};
}
