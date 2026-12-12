#pragma once
#include "address.hpp"
namespace early {
using B=const U*;
// Every arm issues the real loads. Only the wide and advance versions
// request different architectural slices of a slot independently.
struct Packed {
    B b;size_t x;
    inline U step(){
        U v=b[x];x=loc(v);return code(v);
    }
};
struct Large {
    const Wide*b;size_t x;
    inline U step(){
        const auto&a=b[x];x=a.y;return a.w;
    }
};
struct Advance {
    B b; B p0,p1;size_t x;
    Advance(B t,U s,U h):b(t),p0(t+tag(s)),p1(t+h),x(index(s)){}
    inline U step(){
        U v;
        asm("movl (%2,%1,4),%0\n\tmovzwl (%2,%1,4),%k1"
            :"=&r"(v),"+r"(x):"r"(p0),"m"(*(const U(*)[MASK+1])b));
        p0=p1;p1=b+tag(v);
        return code(v);
    }
};
template<typename T>[[gnu::noinline]]W run(T w,int m){
    W z=0;
    // One fixed ordered fold, eight visits before testing the back edge.
    for(;m>=8;m-=8){
        for(int j=0;j<8;j++)z=z*5+w.step();
    }
    for(int j=0;j<m;j++)z=z*5+w.step();
    return z;
}
inline W compact(const Scratch&w){return run(Packed{w.v.A.data(),w.seed},w.n);}
inline W packed(const Scratch&w){return run(Packed{w.split.data(),w.seed},w.n);}
inline W big(const Scratch&w){return run(Large{w.wide.data(),w.seed},w.n);}
inline W ahead(const Scratch&w){return run(Advance(w.split.data(),w.seed,w.b1),w.n);}
}
