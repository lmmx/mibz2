#include "paired.hpp"
#include "conditional.hpp"
#include "tiny.hpp"
using namespace adjacent;
int main(int argc,char**argv){
    if(argc<3){tiny([](Data&d,Colour f,int k,bool pack){
            AtlasPlan a;a.build(f,count(d.letters,f),d.bands,d.dict.size());
            Conditional b;assert(b.assign(a,k));(void)pack;
            adjacent::Reader u;u.assemble(d,a,b);u.verify(d,f,a,b);
        });
        return 0;}
    std::cout<<"block,n,m,bands,r,h,g,parts,names,extent,lines,code_lines,moves,bytes,crc\n";
    for(int j=0;j<(argc>3?atoi(argv[3]):431);j++){
        auto hash=key(argv[1],j);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands")) continue;
        Data d=Data::load(argv[2],hash);
        auto gold=file(stem(argv[1],j)+".block");
        for(auto [r,h]:std::array<std::pair<int,int>,2>{{{8,4096},{4,1024}}}){
            Colour f{r,h?h:(d.m+r-1)/r};
            AtlasPlan a;a.build(f,count(d.letters,f),d.bands,d.dict.size());
            for(int g:{4,8,16,32}){
                Conditional b;
                if(!b.assign(a,g)){assert(r==4&&g>8);continue;}
                adjacent::Reader u;u.assemble(d,a,b);
                u.verify(d,f,a,b);
                assert(u.lines<=b.lines()&&u.codeLines==b.code_lines());
                Bytes out=u.decode(d,b);
                assert(out.size()+4==gold.size()&&std::equal(out.begin(),out.end(),gold.begin()+4)&&crc(out)==hash);
                std::cout<<j<<","<<d.n<<","<<d.m<<","<<d.bands.size()<<","<<r<<","<<h<<","<<g<<","<<a.u.size()<<","<<std::accumulate(b.used.begin(),b.used.end(),0)<<","<<u.links.size()<<","<<u.lines<<","<<u.codeLines<<","<<u.moves<<","<<out.size()<<","<<hash<<"\n";
            }
        }
    }
}
