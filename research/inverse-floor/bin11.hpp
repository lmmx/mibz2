#pragma once
#include "factor.hpp"
namespace shorten{
using namespace factor;
struct Bin11{
    static constexpr u tags[8]={153,168,183,198,213,228,243,244};
    static constexpr u values=5311735;
    static constexpr u choose(u n,u d){
        if(d>n)return 0;
        wide v=1;for(u j=1;j<=d;j++)v=v*(n+1-j)/j;
        return u(v);
    }
    static bool fit(const Group&g){
        if(!g.k||g.a[g.k-1].d!=1)return false;
        auto x=g.a[0].high(1),y=g.a[g.k-1].high(1);
        return x/11==y/11||(x>=32&&y<=42);
    }
    static void write(const Group&g,Slot&line){
        assert(fit(g));u a=g.a[0].high(1)/11,rank=0;
        if(g.a[g.k-1].high(1)/11!=a)a=24;
        u origin=a==24?32:11*a;
        for(u j=0;j<16;j++){
            auto v=g.a[std::min(j,g.k-1)].high(1);
            assert(v>=origin&&v<origin+11);rank+=choose(j+v-origin,j+1);
        }
        assert(rank<values);
        u code=a*values+rank;
        line.top(tags[code>>24]|(code<<8));
    }
    static int key(u tag){
        for(u j=0;j<8;j++)if(tags[j]==tag)return int(j);
        return -1;
    }
    static Unit read(u key,u h,u j){
        auto code=(key<<24)|(h>>8),bucket=code/values,rank=code%values;
        u v=25;
        for(u i=16;i;i--){
            while(choose(v,i)>rank)v--;
            rank-=choose(v,i);
            if(i==j+1){u word=(bucket==24?32:11*bucket)+v-j;assert(word<256);return {j,1,word<<16};}
            v--;
        }
        std::abort();
    }
};
static_assert(Bin11::choose(26,16)==Bin11::values&&Bin11::values*25<(1u<<27));
}
