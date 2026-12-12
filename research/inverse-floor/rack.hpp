#pragma once
#include "shelf.hpp"
namespace racks{
using namespace shelves;
constexpr u index_mask=0x3fffffff;
inline u descriptor(Spell s){
    return (s.d<<24)|(s.word>>16)|(s.word&0xff00)|((s.word&255)<<16);
}
// A joined reference. The same 32 bits name both a link slot
// and a four-byte spelling. The two uses never share a slot.
struct Rack{
    u limit=0,f=0,used=0,heads=0,total=0;
    u words[4]{};
    explicit Rack(u k):limit(k){assert(k&&k<=4);}
    struct Added{u code;bool wrote;};
    Added add(u word){
        u j=0;while(j<heads&&words[j]!=word)j++;
        if(j==limit||used+heads+(j==heads)>=16){
            f++;used=heads=j=0;
        }
        bool put=j==heads;
        if(put){words[heads++]=word;total++;}
        auto y=15-used++;
        assert(j<heads&&heads<=limit&&y>=heads&&words[j]==word);
        return {(j<<30)+(f<<4)+y,put};
    }
    static u name(u z){return ((z&index_mask)&~15u)|(z>>30);}
    static u link(u z){return z&index_mask;}
};
struct Trial:Layout{
    V<Spell> mix;
    V<u> tags;
    u lower=0,distinct=0;
    void before(){
        order(false);lower=distinct=0;mix.clear();
        for(u i=0;i<k;){
            u j=i;while(j<k&&ordered[j].equal(ordered[i]))j++;
            auto n=j-i;
            lower+=(n+14)/15;distinct++;
            auto left=n%15;
            mix.insert(mix.end(),ordered.begin()+i,ordered.begin()+j-left);
            i=j;
        }
        for(u i=0;i<k;){
            u j=i;while(j<k&&ordered[j].equal(ordered[i]))j++;
            auto left=(j-i)%15;
            mix.insert(mix.end(),ordered.begin()+j-left,ordered.begin()+j);i=j;
        }
        assert(mix.size()==k);
    }
    void record(u cap,u how,u i,u rule,std::ostream&out){
        Rack h(cap);
        tags.clear();
        auto emit=[&](Spell x){
            auto j=position[x.rank];auto w=descriptor(x);
            auto z=h.add(w);site[j]=z.code;
            if(z.wrote){
                auto y=Rack::name(z.code);if(tags.size()<=y)tags.resize(y+1);
                tags[y]=w;
            }
        };
        if(how==0)for(auto z:prefix)emit(words[z]);
        else for(auto x:how==1?ordered:mix)emit(x);
        auto&c=pr.kept;c.rows.clear();c.n=c.offers=0;c.lines=h.f+1;
        Bytes visited(16*c.lines,0);
        u prevailing=~0u,old=~0u,changes=0;
        u repeat=0,one=0,joint=0;
        V<b> presence(c.lines,0);
        for(u j=k;j--;){
            auto z=site[j],x=Rack::link(z),y=Rack::name(z);
            assert(x/16==y/16&&x>y&&y<tags.size()&&tags[y]==descriptor(words[j]));
            assert(!visited[x]&&visited[y]!=1);visited[x]=1;visited[y]=2;
            c.see(x/16,true);
            presence[x/16]++;
            changes+=y!=prevailing;prevailing=y;
            repeat+=x/16==old;old=x/16;
        }
        for(u n:presence){assert(n);one+=n==1;}
        assert(std::count(visited.begin(),visited.end(),b(2))==h.total);
        for(u x=0;x<visited.size();x+=16)joint+=visited[x+1]==2;
        auto a=pr.optimal(c,512),b=pr.optimal(c,4096);
        auto floor=(k+lower+15)/16;
        assert(floor<=c.lines&&h.total>=lower);
        out<<i;
        for(u x:{rule,how,cap,n,k,c.lines,h.total,lower,distinct,floor,16*c.lines-h.total-k,changes,repeat,one,joint,a,b,4*k+8*a+24*b})
            out<<'\t'<<x;
        out<<'\n';
    }
};
}
