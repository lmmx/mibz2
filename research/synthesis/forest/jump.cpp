#include "jump.hpp"
#include "../suffix/forced.hpp"
#include <random>
using namespace grove;
int cases=0;
void attempt(const Tape& z,int id=-1){
    auto f=ColumnWord::source(z);Book d;
    Inventory a(d);Input raw(f);a.run<true>(f,raw);
    auto& h=a.out;
    Contract j(a.t);j.run(h.size.size());
    assert(j.height<=(32-__builtin_clz(unsigned(h.size.size()))));
    // The reduced forest is itself a valid input to the next inventory.
    auto& c=j.c;
    c.mirror(h.size.size());h.mirror();
    Batches batches(c,h.size.size());
    Inventory next(d);next.run<false>(h,batches);batches.check();
    c.mirror(h.size.size());h.mirror();
    Expand x(c);x.flat(h);
    f.audit(h,d);
    h.mirror();
    Input check(h);Inventory ctrl(d);ctrl.run<false>(h,check);
    auto& p=next.out;auto& q=ctrl.out;
    assert(p.n==q.n&&p.size==q.size&&p.offset==q.offset&&p.p==q.p);
    // Spell against independently constructed names, whose ids depend
    // on the order in which each parent enumerated its children.
    for(int k=0;k<int(q.size.size());k++){
        Bytes b,e;d.spell(p.value[k],b);d.spell(q.value[k],e);assert(b==e);
    }
    ++cases;
    if(id<0)return;
    std::cout<<id<<','<<f.n<<','<<f.runs.size()<<','<<a.b.choices<<','<<a.b.branch<<','<<a.b.depth<<','<<j.forms<<','<<j.parts<<','<<j.longest<<','<<j.bill.work<<','<<j.bill.splits<<','<<c.e.size()<<','<<c.v.size()<<','<<j.height<<','<<x.calls<<','<<x.pieces<<','<<batches.calls<<','<<batches.visits<<','<<batches.groups<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(make_tape(c));});
    std::mt19937 g(9116);
    for(int j=0;j<2000;j++){
        Bytes x;int m=2+g()%36;
        for(int k=1+g()%40;k;k--)x.insert(x.end(),1+g()%20,Byte(g()%m));
        auto c=from(x,g()%x.size());attempt(make_tape(c));
    }
    std::cerr<<cases<<" heavy paths\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,choices,branches,old,chain,edits,top,merge,split,kept,left,depth,pull,flat,calls,visits,groups\n";
    if(std::string(argv[1])=="forced"){
        for(int i=16;i<=1024;i*=2)attempt(make_tape(forced::family(i)),i);
    }else for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)attempt(Tape::load(stem(argv[1],i)),i);
}
