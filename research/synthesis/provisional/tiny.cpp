#include "order.hpp"
#include <random>
using namespace provisional;
// Search all increasing subsets for updates restricted to the initial and
// final values and to an indivisible half-store at each step.
int main(){
    std::mt19937 mt(252679);
    u wins=0,cases=0,longest=0;
    for(u n=2;n<=12;n++)for(u turn=0;turn<250;turn++){
        Form f;f.count=n;f.head=1;
        std::iota(f.perm,f.perm+16,0u);
        std::shuffle(f.perm,f.perm+16,mt);
        Slot truth{};u known=0,goal=0,x=0;
        for(u i=0;i<n;i++){
            if(i&&mt()%7==0){f.head|=bit(i);x=0;}
            u j=f.perm[i];
            x+=1+mt()%32;truth.a[j]=x;
            if(mt()%4==0)known|=bit(j);
            if(mt()%2==0)goal|=bit(j);
        }
        goal|=known;
        Slot from=truth,to=truth;
        f.fill(from,known);f.fill(to,goal);
        auto opt=steps(f,from,to);
        auto y=from;opt.apply(f,y,to);
        u d[2]{};
        u count=0;std::array<u,16> changes{};
        for(u j=0;j<16;j++)if(from.a[j]!=to.a[j]){
            changes[count]=j;
            d[j/8]|=bit(count++);
        }
        V<u> distance(bit(count),1000);
        distance[0]=0;
        for(u set=0;set<distance.size();set++){
            if(distance[set]==1000)continue;
            auto s=from;
            u cur=set;while(cur){auto j=changes[take(cur)];s.a[j]=to.a[j];}
            if(!f.good(s)){distance[set]=1000;continue;}
            for(auto b0:d){
                u candidates=b0&~set;
                for(u put=candidates;put;put=(put-1)&candidates){
                    auto &r=distance[put|set];r=min(r,1+distance[set]);
                }
            }
        }
        assert(distance.back()==opt.n);
        wins+=opt.n<count;longest=max(longest,opt.n);cases++;
    }
    std::cout<<"cases "<<cases<<" fewer than singles "<<wins<<" longest "<<longest<<'\n';
}
