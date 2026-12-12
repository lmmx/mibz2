#include "forest.hpp"
#include <random>
using namespace towers;
int trials=0,co=0;
void attempt(const Atlas&g,int id=-1){
    Chart q(g);if(!q.good)return;
    Tree a(g,0,Partition(g,0)),b(g,1,Partition(g,1));
    assert(a.area==g.n-g.ports&&b.area==a.area&&a.end.size()==q.b.size()&&b.end.size()==q.b.size());
    auto x=test(g,q,a,b);
    for(auto& t:a.c)t.wide=t.wire<0;
    for(auto& t:b.c)t.wide=t.wire<0;
    auto y=test(g,q,a,b,true);
    assert(x.matched==y.matched&&x.selected[0]>=y.selected[0]);
    ++trials;co+=x.matched;
    if(id<0)return;
    std::cout<<id<<','<<g.n<<','<<g.ports<<','<<g.thick.size()<<','<<q.b.size()<<','<<q.bytes.size()<<','<<a.size()<<','<<b.size()<<','<<x.matched<<','<<x.local<<','<<x.arcs<<','<<x.both<<','<<x.both_steps<<','<<x.selected[0]<<','<<x.selected[1]<<','<<y.selected[0]<<','<<y.selected[1]<<','<<x.wide[0]<<','<<x.wide[1]<<','<<y.wide[0]<<','<<y.wide[1]<<','<<x.simples<<','<<x.mixed<<','<<x.overlap<<','<<x.back<<','<<x.none<<','<<y.overlap<<'\n';
}
#include "cases.hpp"
int main(int argc,char**argv){
    synthetic();
    if(argc<2)return 0;
    std::cout<<"block,n,m,wires,bands,traced,u,v,opt,whole,arcs,overlaps,overlap_mass,max_u,rest_v,min_u,rest2_v,big_u,big_v,big2_u,big2_v,simple,mixed,joins,only_v,empty,joins2\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes b;Layout l(t,4096,b);
        attempt(l.g,i);
    }
}
