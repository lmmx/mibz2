#include "../diagonal/test.hpp"
#include "emit.hpp"
using namespace crossing;
#ifdef EXTREME
constexpr bool extreme=true;
constexpr int modes[]={0};
#else
constexpr bool extreme=false;
constexpr int modes[]={0,1};
#endif
int main(int argc,char** argv) {
    int total=0,admitted=0;
    synthetic([&](const Column& c){
        Dense d(c);
        auto expected=d.scalar(c.primary);
        for(int change:modes){
            crossing::Stats s;Bytes out;
            bool good=solve<extreme>(c,change,out,s);
            ++total;
            assert(good==(d.period==c.n&&expected.has_value()));
            if(good){++admitted;assert(*expected==out);}
        }
    });
    std::cerr<<"synthetic "<<total<<" accepted "<<admitted<<"\n";
    if(argc!=2)return 0;
    std::cout<<"block,n,switch,r,refined,switched,chains,intervals,units,steps,ties,splices,copies,copied,pieces,waves,peak,maxspan,tests,probes,scanned,decoded,crc\n";
    for(int i=0;i<431;i++){
        auto base=stem(argv[1],i);
        auto c=read(base);
        auto ref=file(base+".block");
        for(int change:modes){
            crossing::Stats s;Bytes z;
            bool good=solve<extreme>(c,change,z,s);
            assert(good&&z.size()+4==ref.size()&&std::equal(z.begin(),z.end(),ref.begin()+4)&&crc(z)==c.crc);
            std::cout<<i<<','<<c.n<<','<<change<<','<<c.runs.size()<<','<<s.tiles<<','<<s.switches<<','<<s.chains<<','<<s.intervals<<','<<s.units<<','<<s.steps<<','<<s.ties<<','<<s.lists<<','<<s.copies<<','<<s.copied<<','<<s.pieces<<','<<s.waves<<','<<s.peak<<','<<s.maxspan<<','<<s.tests<<','<<s.probes<<','<<s.scanned<<','<<z.size()<<','<<c.crc<<'\n';
        }
    }
}
