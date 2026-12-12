#include "islands_bound.hpp"
#include <random>
using namespace residence;
int main(){
    std::mt19937 rng(102415);
    Primitive p;wide masks=0,checks=0,gaps=0;
    for(u run=0;run<1000;run++){
        u m=1+rng()%16;
        Coupled::Price at[17];at[0]={};
        u magn=1+rng()%16384;
        for(u i=1;i<=m;i++){
            auto z=at[i-1];at[i]={u(z.x+rng()%magn),u(z.y+rng()%magn)};
        }
        p.reset(m,at);p.assign();p.audit();
        // Explicit interval coverage weights in consecutive appearances.
        struct Item{u set,cost;};
        V<Item> terms;
        for(u a=1;a<=m;a++){
            u width=0;
            auto z=[&](u b){
                if(b>m)return 0u;
                return p.g[a-1][b]-(b==a?p.base:p.g[a][b]);
            };
            for(u b=a;b<=m;b++){
                assert(z(b)>=z(b+1));
                width|=1u<<(b-1);
                if(z(b)>z(b+1))terms.push_back({width,z(b)-z(b+1)});
            }
        }
        u charge=rng()%(40*1024),best=inf;
        for(u mask=0;mask<(1u<<m);mask++){
            u gain=0,prev=0,k=std::popcount(mask);
            wide label=0;
            for(u j=1;j<=m;j++)if(mask&(1u<<(j-1))){
                gain+=p.g[prev][j];prev=j;label+=p.label[j];
            }
            u value=k*p.base;
            for(auto&q:terms)if(q.set&mask)value+=q.cost;
            assert(value==gain&&label<=wide(value)*p.factor&&p.best[k]<=gain);
            best=std::min(best,gain+charge*(m-k));masks++;
        }
        assert(p.answer(charge)==best);
        V<fee> a(m);
        for(auto&f:a)f=fee(4*1024+rng()%(32*1024+1));
        auto gains=sweep(a,charge);
        for(u j=0;j<gains.size();j++){
            wide z=simple(a,charge,half[j]*512);assert(z==gains[j]);checks++;
            if(run>=200||m>12)continue;
            i64 hi=0;
            for(u bits=0;bits<(1u<<m);bits++){
                i64 cost=0;
                for(u k=0;k<m;k++)if(bits&(1u<<k))cost+=i64(a[k])-charge;
                auto groups=std::popcount(bits&~(bits<<1));
                hi=std::max(hi,cost-i64(groups)*half[j]*512);
                gaps++;
            }
            assert(wide(hi)==z);
        }
    }
    std::cout<<masks<<" subset coverage, "<<checks<<" scalar chain, "<<gaps<<" exhaustive chain assignments\n";
}
