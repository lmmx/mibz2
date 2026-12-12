#include "islands_bound.hpp"
#include <omp.h>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==3);u workers=std::stoul(argv[2]);assert(workers<=3);
    std::ifstream input(argv[1],std::ios::binary);assert(input);
    V<Gains> total(std::size(prices));wide labels=0;
    for(u i=0;i<431;i++){
        u n;input.read((char*)&n,4);assert(input);
        V<fee> a(n);input.read((char*)a.data(),2*n);assert(input);
        labels+=std::accumulate(a.begin(),a.end(),wide(0));
        #pragma omp parallel for schedule(static) num_threads(workers)
        for(u j=0;j<std::size(prices);j++){
            u x=prices[j]*1024;
            auto z=sweep(a,x);
            u test=(j+i)%z.size();
            assert(simple(a,x,half[test]*512)==z[test]);
            for(u k=0;k<z.size();k++)total[j][k]+=z[k];
        }
        if(i%50==0)std::cerr<<"through "<<i<<"\n";
    }
    assert(input.peek()==EOF);
    std::cout<<"lambda\ttoll\tlabels\tgain\n";
    for(u j=0;j<total.size();j++)for(u k=0;k<total[j].size();k++)
        std::cout<<prices[j]*1024<<'\t'<<half[k]*512<<'\t'<<labels<<'\t'<<total[j][k]<<'\n';
}
