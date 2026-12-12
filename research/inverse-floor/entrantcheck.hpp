#pragma once
#include "entrant.hpp"
namespace entrant{
struct Exercises{
    std::mt19937 g{1486931};
    u roll(u n){return g()%n;}
    void run(){
        Truth t;Laboratory a;V<Stripe> p;V<u> perm,ids,units;
        u accepted=0,stalls=0,busy=0,cycles=0;
        wide steps=0;
        for(u j=0;j<90000;j++){
            u m=1+roll(60),n=0;
            p.clear();perm.clear();ids.clear();
            for(u k=0;k<m;k++){
                u w=roll(3)?(1+roll(10)):1;
                p.push_back({n,w,0,inf,b(k),b(roll(3)?roll(256):0)});
                ids.insert(ids.end(),w,k);perm.push_back(k);n+=w;
            }
            std::shuffle(perm.begin(),perm.end(),g);
            u y=0;
            for(u k:perm){p[k].to=y;y+=p[k].width;}
            Bytes seen(n);bool good=true;
            u c=0,id=0;
            for(u r=0;r<n;r++)if(!seen[r]){
                c++;y=r;units.clear();
                do{
                    assert(!seen[y]++);auto k=ids[y];auto&v=p[k];
                    if(v.width==1)units.push_back(k);
                    y+=v.to-v.from;
                }while(y!=r);
                if(units.empty()){good=false;break;}
                std::shuffle(units.begin(),units.end(),g);units.resize(1+roll(units.size()));
                for(auto k:units)p[k].cut=id++;
            }
            if(!good)continue;
            t.load(p);accepted++;cycles+=c;
            for(u i=0;i<3;i++){
                t.split(p,i==0?0:1+roll(8));t.shuffle(g);
                auto b=a.trial<true>(p,t,1+roll(24),&g);
                stalls+=b.wait;busy+=!!b.wait;steps+=b.actions;
            }
        }
        std::cerr<<"random tests "<<accepted<<" accepted, "<<cycles<<" cycles in three x "<<accepted
                 <<" schedules, "<<busy<<" with collisions, "<<stalls<<" blocked, "<<steps<<" successful\n";
        assert(stalls>0&&accepted>20000);
    }
};
}
