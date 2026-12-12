#include "separate.hpp"
using namespace separate;
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\tm\tn\tfirst\tlast\tcandidates\tleft\tright\tstart\tend\n";
    Segregate s;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if(z.n<=450000)return;
        auto y=prepare(z,l);
        for(u m:{20,22,24}){
            s.reset(z);
            u j=0;
            while(s.cut(y,m)){
                auto&v=s.part;
                std::cout<<i;
                for(u val:{m,j++,v.lo,v.hi,u(v.group.size()),v.orders(0),v.orders(1),v.a,v.b})std::cout<<'\t'<<val;
                std::cout<<'\n';
            }
        }
    });
}
