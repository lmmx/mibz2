#include <cstring>
#include "geometry.hpp"
using namespace adjacent;
int main(int argc,char**argv){
    if(argc<3)return 2;
    std::cout<<"block,m,bands,codes,r,step,tallies,parts,nonempty,types";
    for(int k=1;k<=32;k*=2)std::cout<<",sum"<<k<<",max"<<k;
    std::cout<<"\n";
    for(int j=0;j<(argc>3?atoi(argv[3]):431);j++){
        auto hash=key(argv[1],j);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands")) continue;
        Data d=Data::load(argv[2],hash);
        for(int r:{2,4,8,16})for(int h:{0,4096,1024,256}){
            Colour f{r,h?h:(d.m+r-1)/r};
            Tallies t=count(d.letters,f);
            AtlasPlan p;
            p.build(f,t,d.bands,d.dict.size());
            std::cout<<j<<","<<d.m<<","<<d.bands.size()<<","<<d.dict.size()<<","<<r<<","<<h<<","<<t.size()<<","<<p.u.size()<<","<<p.nodes<<","<<p.valid;
            for(int k=1;k<=32;k*=2){
                auto z=p.price(k);
                std::cout<<","<<std::accumulate(z.begin(),z.end(),0)<<","<<*std::max_element(z.begin(),z.end());
            }
            std::cout<<"\n";
        }
    }
}
