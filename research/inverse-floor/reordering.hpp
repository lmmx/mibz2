#pragma once
#include "reconnect.hpp"
namespace payload {
struct Reordering{
    u moved=0,places=0,groups=0,lost=0,stays=0;
    void check(const Block&z,const Lap&l,const V<Flip>&selected,const Lap&alt){
        *this=Reordering{};
        // Old row boundary -> new row boundary after the reconnect.
        V<u> crossed(z.n);std::iota(crossed.begin(),crossed.end(),0u);
        V<u> cuts{z.p};
        for(auto&t:selected)for(u i=0;i<3;i++){
            auto x=t.row[i];assert(l.cut[x]);
            crossed[x]=t.row[(i+1)%3];cuts.push_back(x);
        }
        // Every off-support successor stays identical. Check the
        // singleton-width identity used for the thick-colour claim.
        for(u x=0;x<z.n;x++){
            auto y=l.psi[x],u=alt.psi[x];assert(crossed[y]==u);
            if(y!=u){
                assert(y&&z.l[y-1]!=z.l[y]&&(y+1==z.n||z.l[y]!=z.l[y+1]));
                ++moved;
            }
        }
        std::sort(cuts.begin(),cuts.end(),[&](u x,u y){return l.when[x]<l.when[y];});
        // Exact partition into strings with unchanged raw AND decoded
        // spelling at the new locations. Including the finite break.
        u total=0;V<std::pair<u,u>> p;
        for(u i=0;i<cuts.size();i++){
            auto x=cuts[i],y=i+1<cuts.size()?cuts[i+1]:z.p;
            u a=l.when[x],b=alt.when[x],length=(y==z.p?z.n:l.when[y])-a;
            assert(length&&b+length<=z.n);
            assert(b+length==(y==z.p?z.n:alt.when[crossed[y]]));
            assert(!std::memcmp(l.raw.data()+a,alt.raw.data()+b,length));
            u d=l.before[x],e=alt.before[x],m=(y==z.p?u(l.decoded.size()):l.before[y])-d;
            assert(e+m<=l.decoded.size()&&m);
            assert(e+m==(y==z.p?u(l.decoded.size()):alt.before[crossed[y]]));
            assert(!std::memcmp(l.decoded.data()+d,alt.decoded.data()+e,m));
            total+=m;++groups;
            places+=m*(d!=e);stays+=d==e;
            p.push_back({e,m});
            lost+=m%8;
        }
        std::sort(p.begin(),p.end());
        u s=0;for(auto [x,y]:p){assert(x==s);s+=y;}
        assert(s==total&&s==l.decoded.size()&&moved==3*selected.size());
    }
};
}
