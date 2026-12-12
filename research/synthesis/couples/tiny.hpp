#pragma once
#include "geometry.hpp"
#include <random>
namespace adjacent {
template<class Probe>void tiny(Probe probe){
    std::mt19937 g(941270);
    int tests=0;
    for(int i=0;i<3000;i++){
        Data d{};
        d.m=1+g()%600;d.mark=g()%d.m;
        int alphabet=1+g()%21;
        std::array<int,256> hist{};
        for(int j=0;j<d.m;j++){
            int c=g()%alphabet;
            d.letters.push_back(c);hist[c]++;
        }
        vector<int> order;
        int k=0;
        for(int c=0;c<alphabet;c++){
            d.dict.push_back(Bytes{Byte(c)});
            while(hist[c]){
                int n=1+g()%std::min(30,hist[c]);
                order.push_back(d.bands.size());
                d.bands.push_back({k+n,0,c});hist[c]-=n;k+=n;
            }
        }
        std::shuffle(order.begin(),order.end(),g);
        int s=0;
        for(int t:order){
            d.bands[t].source=s;
            s+=d.bands[t].end-(t?d.bands[t-1].end:0);
        }
        assert(s==d.m);
        for(int r:{2,4,8}){
            int h=1+g()%64;
            Colour f{r,h};
            int k=1<<(g()%5);bool pack=g()%2;
            probe(d,f,k,pack);
            tests++;
        }
    }
    std::cout<<"synthetic maps "<<tests<<"\n";
}
}
