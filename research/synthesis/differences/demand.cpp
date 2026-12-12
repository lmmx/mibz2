#include "../diagonal/test.hpp"
#include "demand.hpp"
using namespace crossing;
#ifdef PERIODIC
constexpr bool wrap=true;
#else
constexpr bool wrap=false;
#endif
#ifdef ADJACENT
constexpr bool use_extreme=false;
#else
constexpr bool use_extreme=true;
#endif
int main(int argc,char** argv) {
    int total=0,admitted=0;
    synthetic([&](const Column& c){
        Dense d(c);
        auto expected=d.scalar(c.primary);
        crossing::Stats s;Bytes z;Requests u;
        bool good=direct<use_extreme,wrap>(c,z,s,u);
        ++total;
        assert(good==(d.period==c.n&&expected.has_value()));
        if(good){++admitted;assert(*expected==z);}
    });
    std::cerr<<"synthetic "<<total<<" accepted "<<admitted<<"\n";
    if(argc<2)return 0;
    std::cout<<"block,n,chains,intervals,steps,main,nested,depth,bytes,extra,overlap,directory,advance,edges,decoded,crc\n";
    for(int i=0;i<(argc==2?431:std::atoi(argv[2]));i++){
        auto base=stem(argv[1],i);
        auto c=read(base);
        auto ref=file(base+".block");
        crossing::Stats s;Bytes z;Requests u;
        bool ok=direct<use_extreme,wrap>(c,z,s,u);
        assert(ok&&z.size()+4==ref.size()&&std::equal(z.begin(),z.end(),ref.begin()+4)&&crc(z)==c.crc);
        std::cout<<i<<','<<c.n<<','<<s.chains<<','<<s.intervals<<','<<s.steps<<','<<u.main<<','<<u.nested<<','<<u.peak<<','<<u.bytes<<','<<u.extra<<','<<u.both<<','<<u.directory<<','<<u.checks<<','<<u.edges<<','<<z.size()<<','<<c.crc<<'\n';
    }
}
