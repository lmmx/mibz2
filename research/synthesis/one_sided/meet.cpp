#include "meet.hpp"
#include "../anonymous/marginal.hpp"
using namespace towers;
int trials=0,co=0,bad=0;
void attempt(const Atlas&g){
    auto z=Meet(g);z.check(Chart(g));
    if(!z.good){++bad;return;}
    ++trials;co+=z.cost;
}
#include "cases.hpp"
int main(int argc,char**argv){
    synthetic();std::cerr<<"failed area "<<bad<<"\n";
    if(argc<2)return 0;
    std::cout<<"block,n,m,wires,bands,initial,peak,total,u,v,shrink,none,small,immediate,scans,hits,more,settle,split,lookup,collide,max_live,rules,hits5,edits,probes,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes h;Layout l(t,4096,h,true);
        Meet d(l.g);assert(d.good);
        d.check(Chart(l.g));
        marginal::Observer obs(l,d.s);assert(obs.discover());
        auto rules=d.s.rules.size()-257;
        Network net(l,std::move(d.s));
        marginal::Output out;
        assert(out.emit(net,obs.edits,obs.length));
        auto ref=file(p+".block");
        assert(ref.size()==out.data.size()+4&&std::equal(out.data.begin(),out.data.end(),ref.begin()+4)&&crc(out.data)==t.crc);
        auto b=d.b;
        std::cout<<i<<','<<l.n<<','<<l.m<<','<<l.g.thick.size()<<','<<d.order.size()<<','<<d.ready<<','<<d.peak<<','<<b.steps()<<','<<b.expanded[0]<<','<<b.expanded[1]<<','<<b.shrink<<','<<b.none<<','<<b.at_most_one<<','<<b.fast<<','<<b.scans<<','<<b.joined<<','<<b.cross<<','<<b.joins<<','<<b.turns<<','<<b.reads<<','<<b.multi<<','<<b.maxslots<<','<<rules<<','<<obs.hits.size()<<','<<obs.edits.size()<<','<<out.probes<<','<<out.data.size()<<','<<t.crc<<'\n';
    }
}
