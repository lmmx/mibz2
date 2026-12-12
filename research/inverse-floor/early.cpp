#include "early.hpp"
#include <chrono>
#include <iomanip>
using namespace early;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();}
struct Example{
    Delivery d;Demand demand;Profile p;
    BinWriter writer;BinReader reader;
    std::ifstream input,records;
    std::ofstream lists;
    wide hash=0;
    void run(u i,const Block&z,const Lap&l){
        u n;input.read((char*)&n,4);assert(n==z.n);
        Bytes bits((n+7)/8);input.read((char*)bits.data(),bits.size());assert(input);
        auto t=Clock::now();p.init(z.l,bits);auto init=ns(t);
        d.load(records,i);d.charge(512,8);d.charge(4096,24);
        for(u hot:{0,1}){
            if(hot)for(auto q:d.first)d.ticks[q]=4;
            t=Clock::now();
            p.prepare(z.l,z.p,bits,hot);
            auto cuts=p.backward();
            auto screen=ns(t);t=Clock::now();
            writer.run(p,cuts);
            auto write=ns(t);t=Clock::now();
            reader.run(writer.stream,p.size,p.active);
            auto read=ns(t);
            assert(reader.at==writer.bits);p.confirm(d,d.ticks);
            auto relaxed=p.backward(true);
            auto normal=p.cost(cuts),optimistic=p.cost(relaxed);
            assert(optimistic<=normal+0.0001);
            auto work=std::accumulate(p.costs.begin(),p.costs.end(),0u);
            demand.derive(d,d.ticks);auto check=demand.price(d,2);
            assert(check.needed==p.contacts);
            assert(check.gaps==0&&check.groups==cuts.size()-1);
            check.order=reader.order;
            demand.replay(d,d.ticks,2,check);
            assert(demand.output==l.decoded);
            for(u h:reader.order)hash=hash*1000003+h;
            lists.write((const char*)writer.stream.data(),writer.stream.size());
            std::cout<<i;
            for(u v:{hot,p.m,u(p.active.size()),p.steps,p.raw,p.contacts,p.fall,u(cuts.size()-1),work,
                     writer.bits,u(writer.stream.size())})std::cout<<'\t'<<v;
            std::cout<<'\t'<<normal<<'\t'<<optimistic;
            for(wide v:{init,screen,write,read})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==5);Example ex;ex.input.open(argv[2],std::ios::binary);ex.records.open(argv[3],std::ios::binary);
    ex.lists.open(argv[4],std::ios::binary);
    std::cout<<"i\thot\tm\tf\tsteps\traw\tcontacts\tfalls\tgroups\twork\tbits\tbytes\tprice\tbound\tinit\tscreen\twrite\tread\n";
    std::cout<<std::setprecision(14);
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){ex.run(i,z,l);});
    assert(ex.input.peek()==EOF&&ex.records.peek()==EOF&&ex.lists);
    std::cerr<<"order hash "<<ex.hash<<"\n";
}
