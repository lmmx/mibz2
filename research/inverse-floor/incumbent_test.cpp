#include "incumbent.hpp"
#include <random>
using namespace residence;
int main(){
    std::mt19937 g(717);
    wide trials=0;
    for(u z=0;z<500;z++){
        Promise p;u n=p.n=1+g()%11;
        p.row.resize(n);p.kept.resize(n);
        u a=g()%5,b=a+g()%4;
        u at=0;
        for(u j=0;j<n;j++){
            p.row[j]=g()%7;
            if(j-at==2||g()%2){p.kept[j]=1;at=j+1;}
        }
        auto x=p.quote(a,b);
        u target=inf;
        for(u mask=0;mask<(1u<<n);mask++){
            u s=0,t=x.base;
            Chain c;c.lines=7;bool valid=true;
            for(u i=0;i<n;i++)if(mask&(1u<<i)){
                if(i-s>=3)valid=false;
                s=i+1;t+=p.cost[i];c.see(p.row[i],true);
            }
            if(n-s>=3)valid=false;
            if(valid)target=std::min(t,target);
            Intervals q;q.build(c);V<u> m;
            q.best(c,a,m);u cost=4*c.n+8*m.back();
            q.best(c,b,m);cost+=24*m.back();
            assert(cost<=t);trials++;
        }
        p.advance(x);assert(x.target==target);
    }
    std::cout<<trials<<" all-subset upper bound checks and 500 path optima\n";
}
