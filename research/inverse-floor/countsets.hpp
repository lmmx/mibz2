#pragma once
#include "fibre.hpp"
namespace countsets {
using namespace boundary;
struct Cyclic {
    Bounds q;
    V<u> d;
    void fill(const V<layers::Input>&r){
        q.make(r);d.clear();
        for(u c:q.alphabet)if(q.num[c]){
            auto lo=q.c[c];
            for(u j=1;j<4;j++)lo=q.c[c]+q.count(c,lo);
            for(u k=0;k<q.num[c];k++){
                u x=lo+k;
                for(u j=0;j<4;j++)x=q.at(c,x);
                d.push_back(x);
            }
        }
        std::sort(d.begin(),d.end());
        assert(std::adjacent_find(d.begin(),d.end())==d.end());
    }
    b letter(u y)const{return b(std::upper_bound(q.c.begin(),q.c.end(),y)-q.c.begin()-1);}
    bool has(u y)const{return std::binary_search(d.begin(),d.end(),y);}
    struct Test{
        u prefix=0,holes=0,end=0,ranges=0,head=0;
        u mixed=0,exceptions=0,hist=0;
    };
    Test profile()const{
        Test t;
        if(d.empty())return t;
        t.end=d.back()+1;
        std::array<u,256> f{};
        for(u y:d){
            if(y==t.prefix)t.prefix++;
            if(y!=t.head)t.holes+=y-t.head;
            if(y!=t.head||!t.head)t.ranges++;
            ++f[letter(y)];t.head=y+1;
        }
        assert(t.head==t.end&&t.ranges&&t.holes+d.size()==t.end);
        for(u c:q.alphabet)if(f[c]){
            t.hist++;
            if(f[c]<q.h[c]){
                t.mixed++;t.exceptions+=std::min(f[c],q.h[c]-f[c]);
            }
        }
        return t;
    }
};
}
