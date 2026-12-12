#include "conditional.hpp"
using namespace adjacent;
int main(int argc,char**argv){
    if(argc<3)return 2;
    std::cout<<"block,m,r,step,parts,classes";
    for(int g=1;g<=32;g*=2)std::cout<<",max"<<g<<",sum"<<g;
    std::cout<<"\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto hash=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands"))continue;
        auto d=Data::load(argv[2],hash);
        for(int r:{2,4,8,16})for(int h:{0,8192,4096,2048,1024,512,256}){
            Colour f{r,h?h:(d.m+r-1)/r};
            AtlasPlan a;
            a.build(f,count(d.letters,f),d.bands,d.dict.size());
            std::cout<<i<<","<<d.m<<","<<r<<","<<h<<","<<a.u.size()<<","<<a.nodes;
            vector<std::array<int,6>> totals(r*r);
            for(int q=0;q<r;q++)for(int w=0;w<a.D;w++)if(a.need[a.id(q,w)]){
                int j=a.id(q,w)*r;
                for(int p=0;p<r;p++){
                    int x=a.hist[j+p];if(!x)continue;
                    for(int g=1,k=0;g<=32;g*=2,k++)totals[p*r+q][k]+=(x+g-1)/g*g;
                }
            }
            for(int k=0;k<6;k++){
                int mx=0,sum=0;
                for(auto&v:totals){mx=std::max(mx,v[k]);sum+=v[k];}
                std::cout<<","<<mx<<","<<sum;
            }
            std::cout<<"\n";
        }
    }
}
