#pragma once
#include "../lengths/source.hpp"
#include <array>
namespace acts {
using namespace codeword;
using std::array;
struct Trie {
    // Negative edges encode emitted symbols by bitwise complement.
    vector<array<int,2>> child={{0,0}};
    explicit Trie(const Tree& t){
        for(int i=0;i<=t.end();i++){
            int h=0;
            for(int d=t.lengths[i]-1;d>=0;d--) {
                int b=(t.codes[i]>>d)&1;
                assert(h>=0);
                if(!d){
                    assert(!child[h][b]);child[h][b]=~i;
                }else if(!child[h][b]){
                    child[h][b]=int(child.size());child.push_back({0,0});
                }
                h=child[h][b];
            }
        }
        for(auto a:child)assert(a[0]&&a[1]);
    }
    struct Result {
        vector<array<int,2>> arcs;
        vector<int> name;
        int size()const{return int(arcs.size());}
    };
    template<class Kind> Result reduce(Kind kind)const{
        std::map<array<int,2>,int> ids;
        Result z;z.name.resize(child.size());
        for(int i=int(child.size());i-->0;){
            auto a=child[i];
            for(int& x:a)x=x<0?~int(kind(~x)):z.name[x];
            auto p=ids.emplace(a,z.size());
            if(p.second)z.arcs.push_back(a);
            z.name[i]=p.first->second;
        }
        assert(z.name[0]==z.size()-1);
        return z;
    }
};
struct Shape {
    using Pair=std::pair<int,int>;
    vector<array<int,2>> next;
    int start()const{return int(next.size())-1;}
    int size()const{return int(next.size());}
    explicit Shape(const Tree& t):next(Trie(t).reduce([](int){return 0;}).arcs){}
    struct Action {int end,count;unsigned mask;};
    Action step(int s,unsigned key,int width)const {
        Action z{s,0,0};
        while(width){
            int bit=(key>>--width)&1;
            z.end=next[z.end][bit];
            if(z.end<0){
                ++z.count;z.end=start();
                z.mask|=1u<<width;
            }
        }
        return z;
    }
};
}
