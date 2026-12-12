#include "prewire.hpp"
#include "tiny.hpp"
using namespace adjacent;
int main(int argc,char**argv){
    if(argc<3){
        tiny([](Data&d, Colour f,int k,bool pack){
            Forward u;
            assert(u.build(d,f,k,96,pack));u.verify(d,f,k);
        });
        return 0;
    }
    std::cout<<"block,n,m,bands,r,h,g,pack,parts,extent,lines,code_lines,room,bytes,crc\n";
    Forward u;
    for(int j=0;j<(argc>3?atoi(argv[3]):431);j++){
        auto hash=key(argv[1],j);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands")) continue;
        Data d=Data::load(argv[2],hash);
        auto gold=file(stem(argv[1],j)+".block");
        for(auto [r,h]:std::array<std::pair<int,int>,3>{{{8,4096},{4,1024},{4,4096}}}){
            Colour f{r,h};
            for(int g:{4,8,16})for(int pack=0;pack<=1;pack++){
                if(!u.build(d,f,g,96,pack))continue;
                u.verify(d,f,g);
                Bytes out=u.spell(d,g);
                assert(out.size()+4==gold.size()&&std::equal(out.begin(),out.end(),gold.begin()+4)&&crc(out)==hash);
                std::cout<<j<<","<<d.n<<","<<d.m<<","<<d.bands.size()<<","<<r<<","<<h<<","<<g<<","<<pack<<","<<u.parts<<","<<u.link.size()<<","<<u.spent<<","<<u.code<<","<<u.room<<","<<out.size()<<","<<hash<<"\n";
            }
        }
    }
}
