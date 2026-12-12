#include "rootline.hpp"
#include "room.hpp"
#include <chrono>
using namespace rooted;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();}
struct TrialRoot{
    Constructor c;
    Program t;
    rooted::Result receiver;
    std::ofstream file[2];
    wide sum[2]{};
    void run(u i,const Block&z,const Lap&l){
        auto a=Clock::now();c.load(z.l,z.p);auto load=ns(a);
        a=Clock::now();c.discover();auto discover=ns(a);
        a=Clock::now();c.assign(t);auto assign=ns(a);
        for(u power=1;power<=2;power++){
            a=Clock::now();c.link(t,power);auto link=ns(a);
            a=Clock::now();assert(receiver.run(t,power,z.crc));auto emit=ns(a);
            a=Clock::now();sum[power-1]+=room::consume(receiver.out);auto read=ns(a);
            c.verify(t,l,power);
            assert(receiver.raw==l.raw&&receiver.out==l.decoded);
            assert(!receiver.run(t,power,z.crc^1));
            t.save(file[power-1],i,z.crc);
            std::cout<<i;
            for(u v:{power,c.n,c.k,u(l.decoded.size()),u(c.seed.size()),c.heads,u(t.lines.size())})std::cout<<'\t'<<v;
            for(auto v:{load,discover,assign,link,emit,read})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    TrialRoot b;
    for(u i=0;i<2;i++)b.file[i].open(argv[2+i],std::ios::binary);
    std::cout<<"i\tpower\tn\tk\tdecoded\tseeds\theads\tlines\tload\tdiscover\tassign\tlink\temit\tread\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){b.run(i,z,l);});
    for(wide v:b.sum){assert(v*4==2207528678264994632ULL);std::cerr<<"fold "<<4*v<<'\n';}
}
