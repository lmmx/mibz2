#include "cross.hpp"
using namespace cut;
int main(int argc,char**argv){
    assert(argc>=2);
    std::cout<<"block,tree,paid,h,absolute,countOffset,addBoth,clockOnly,widthEnd,widthOnly,widthEndOffset,widthOffset,all";
    for(auto c:{"clock","both","width"})for(int j=1;j<=5;j++)std::cout<<","<<c<<j;
    std::cout<<'\n';
    for(int i=0;i<(argc>2?atoi(argv[2]):431);++i){
        Block b(argv[1],i);V mass(b.trees.size());
        for(int j=0;j<int(b.code.size());++j)mass[b.which.at(j/50)]+=b.pos[j+1]-b.pos[j];
        for(int j=0;j<int(b.trees.size());++j)if(mass[j]){
            Model m(b.trees[j]);Low z(m);
            for(int h=5;h<=12;h++){
                auto u=m.high(h);Keys k(u,z,h);
                std::cout<<i<<','<<j<<','<<mass[j]<<','<<h<<','<<k.full.size()<<','<<k.shift.size()<<','<<k.quotient.size()<<','<<k.clocks.size()<<','<<k.now.size()<<','<<k.early.size()<<','<<k.add.size()<<','<<k.split.size()<<','<<k.all.size();
                for(auto v:{&k.index,&k.z,&k.y})for(int q=1;q<=5;q++)std::cout<<','<<contexts(*v,q);
                std::cout<<'\n';
            }
        }
    }
}
