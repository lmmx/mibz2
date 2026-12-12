#include "marginal.hpp"
#include "../anonymous/test_tape.hpp"
#include "../suffix/forced.hpp"
#include <random>
using namespace grove;
int cases=0;
void attempt(const Tape& t,int id=-1,bool reverse=true){
    auto f=ColumnWord::source(t);Book g;
    Input raw(f);
    Inventory a(g);a.run<true>(f,raw);
    auto& h=a.out;auto v=a.b;
    if(reverse){a.t.mirror(h.size.size());h.mirror();}
    // No h.runs has been built. All second-level input comes
    // from h's sorted inventory and the first choice sequences.
    assert(h.runs.empty());
    Batches c(a.t,h.size.size());
    Inventory z(g);z.run<false>(h,c);c.check();
    auto& y=z.out;
    if(reverse){a.t.mirror(h.size.size());h.mirror();}
    Expand ex(a.t);ex.flat(h);
    f.audit(h,g);
    if(reverse)h.mirror();
    // Independent occurrence-level builder with full arrival order.
    Book ref;
    Input check(f);Inventory r(ref);r.run<false>(f,check);
    Level truth(h,ref);truth.run();
    auto& k=truth.v;
    assert(k.n==y.n&&k.size==y.size&&k.p==y.p&&k.offset==y.offset);
    // Prefix rules may have different names, compare spellings.
    for(int j=0;j<int(y.value.size());j++){
        Bytes b,d;g.spell(y.value[j],b);ref.spell(k.value[j],d);assert(b==d);
    }
    ++cases;
    if(id<0)return;
    std::cout<<id<<','<<f.n<<','<<f.runs.size()<<','<<v.choices<<','<<h.n<<','<<h.runs.size()<<','<<c.queries<<','<<c.calls<<','<<c.visits<<','<<c.groups<<','<<c.forks<<','<<c.cut<<','<<c.partials<<','<<z.b.nodes<<','<<z.b.leaves<<','<<y.n<<','<<truth.b.step<<','<<truth.b.transposed<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column&c){for(bool a:{false,true})attempt(make_tape(c),-1,a);});
    std::mt19937 g(9116);
    for(int j=0;j<2000;j++){
        Bytes x;int m=2+g()%36;
        for(int k=1+g()%40;k;k--)x.insert(x.end(),1+g()%20,Byte(g()%m));
        auto c=from(x,g()%x.size());attempt(make_tape(c));
    }
    std::cerr<<cases<<" projected inventories\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,choices,m,flat,queries,calls,visits,groups,forks,unary,partials,nodes,leaves,remain,step,zip\n";
    if(std::string(argv[1])=="forced"){
        for(int i=16;i<=1024;i*=2)attempt(make_tape(forced::family(i)),i);
    }else for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)attempt(Tape::load(stem(argv[1],i)),i);
}
