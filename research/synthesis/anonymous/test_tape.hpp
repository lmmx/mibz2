#pragma once
#include "tape.hpp"
namespace anonq {
inline Tape make_tape(const Column& c){
    Tape t;t.p=c.primary;
    for(auto r:c.runs)t.alphabet.push_back(r.symbol);
    std::sort(t.alphabet.begin(),t.alphabet.end());
    t.alphabet.erase(std::unique(t.alphabet.begin(),t.alphabet.end()),t.alphabet.end());
    auto a=t.alphabet;
    for(auto r:c.runs){
        auto i=std::find(a.begin(),a.end(),r.symbol);
        int x=i-a.begin();
        if(x){t.a.push_back(x+1);std::rotate(a.begin(),i,i+1);}
        for(int h=r.len-(x!=0);h;h=(h-1)>>1)t.a.push_back((h-1)&1);
    }
    t.a.push_back(int(a.size())+1);
    return t;
}
}
