#include "circle.hpp"
#include <chrono>
using namespace switches;
int main(int argc,char**argv){
    assert(argc>=2);
    Hidden h;Search s;
    auto start=std::chrono::steady_clock::now();
    u split=argc>2?std::stoul(argv[2]):1,part=argc>3?std::stoul(argv[3]):0;
    u first=argc>4?std::stoul(argv[4]):0,stop=argc>5?std::stoul(argv[5]):431;
    std::cout<<"block\tmid1\tmid2\tbest\tattempts\tprofiles\tvalid\ta\tb\tbytes\ttail\tin\tout\tmatches\tflips\tselections\n";
    each(argv[1],[&](u id,const Block&z,const Lap&l,const Bytes&data){
        if(id%split!=part||id<first||id>=stop||z.n<=450000)return;
        auto side=h.project(z,z.symbol,96,false);assert(side.size()==96);
        s.init(h,l);s.run(l);
        std::cout<<id<<'\t'<<s.mid1<<'\t'<<s.mid2<<'\t'<<s.best<<'\t'<<s.attempts<<'\t'<<s.profiles<<'\t'<<s.successes;
        for(auto x:{s.a,s.b,u(l.decoded.size()),s.tail,u(s.inside.valid.size()),u(s.outside.valid.size()),s.matches,u(s.solution.size())})
            std::cout<<'\t'<<x;
        std::cout<<'\t';
        bool gap=false;for(u x:s.solution){if(gap)std::cout<<',';std::cout<<x;gap=true;side[x]^=1;}
        std::cout<<'\n';std::cout.flush();
        if(s.matches){
            Tape v=h.reconstruct(side);Bytes out=data;z.encode(out,v);
            Cursor c{out,z.start};assert(c.marker());Block q;q.parse(c);
            assert(q.end==z.end&&q.bits==z.bits&&q.symbol==v);
            Lap other;other.trace(q);assert(other.decoded!=l.decoded);
        }
        if(id%10==1||!s.matches)std::cerr<<"block "<<id<<" attempts "<<s.attempts
            <<" matches "<<s.matches<<" elapsed "<<std::chrono::duration<double>(std::chrono::steady_clock::now()-start).count()<<'\n';
    });
}
