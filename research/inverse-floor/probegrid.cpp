#include "spatial.hpp"
using namespace spatial;
int main(int argc,char**argv){
    assert(argc==4);
    u k=std::stoul(argv[2]),team=std::stoul(argv[3]);
    assert(k<team);
    Lookup e;Horizon h;
    u orders=0,tests=0,yes=0,skipped=0;
    wide moves=0;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if(i%team!=k||z.n<=450000)return;
        auto all=prepare(z,l);
        h.reset(z);u hit=0;
        while(h.next(all)){
            auto&v=h.p;
            bool found=e.trial(h,l);
            std::cout<<i;
            for(u x:{h.accept,v.lo,v.hi,u(v.take[0].size()),u(v.take[1].size()),h.volume[0],h.volume[1],
                e.tested[0],e.tested[1],e.moves})std::cout<<'\t'<<x;
            tests++;moves+=e.moves;
            if(found){
                auto w=e.selected(v);hit++;yes++;
                std::cout<<'\t'<<w.size()<<'\t';
                for(u j=0;j<w.size();j++){
                    if(j)std::cout<<',';
                    std::cout<<w[j].i;
                }
            }else std::cout<<"\t0\t-";
            std::cout<<'\n';
        }
        std::cout.flush();
        orders++;skipped+=h.skip;
        std::cerr<<i<<' '<<h.accept<<' '<<hit<<' '<<h.skip<<' '<<h.tries<<' '<<moves<<'\n';
    });
    std::cerr<<"shard "<<k<<" jobs "<<orders<<" groups "<<tests<<" certificates "<<yes
             <<" skipped "<<skipped<<" moves "<<moves<<'\n';
}
