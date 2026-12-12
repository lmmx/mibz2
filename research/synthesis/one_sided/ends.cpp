#include "ends.hpp"
#include "../anonymous/marginal.hpp"
using namespace towers;
int trials=0,co=0,bad=0;
void attempt(const Atlas&g){
    auto q=Chart(g);
    for(int f:{0,1}){
        auto z=Ends(g,f);z.check(q);
        if(!z.good){++bad;continue;}
        ++trials;co+=z.b.steps();
    }
}
#include "cases.hpp"
int main(int argc,char**argv){
    synthetic();std::cerr<<"failed area "<<bad<<"\n";
    if(argc<2)return 0;
    std::cout<<"block,n,m,tie,wires,bands,initial,peak,extra,total,u,v,follow,trim,end_hits,root_hits,tests,gated,look,splits,joins,dead,rules,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes h;Layout l(t,4096,h,true);
        auto q=Chart(l.g);
        for(int f:{0,1}){
            Ends d(l.g,f);assert(d.good);d.check(q);
            marginal::Observer obs(l,d.s);assert(obs.discover());
            auto rules=d.s.rules.size()-257;
            Network net(l,std::move(d.s));
            marginal::Output out;
            assert(out.emit(net,obs.edits,obs.length));
            auto ref=file(p+".block");
            assert(ref.size()==out.data.size()+4&&std::equal(out.data.begin(),out.data.end(),ref.begin()+4)&&crc(out.data)==t.crc);
            auto b=d.b;
            std::cout<<i<<','<<l.n<<','<<l.m<<','<<f<<','<<l.g.thick.size()<<','<<d.order.size()<<','<<b.starts<<','<<b.peak<<','<<b.waits<<','<<b.steps()<<','<<b.buy[0]<<','<<b.buy[1]<<','<<b.follow<<','<<b.over<<','<<b.nonroot<<','<<b.rootHit<<','<<b.tests<<','<<b.gated<<','<<b.look<<','<<b.splits<<','<<b.joins<<','<<b.dead<<','<<rules<<','<<out.data.size()<<','<<t.crc<<'\n';
        }
    }
}
