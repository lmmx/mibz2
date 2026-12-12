#include "forest.hpp"
#include "../anonymous/test_tape.hpp"
#include "../suffix/forced.hpp"
#include <random>
using namespace grove;
int cases=0;
void attempt(const Tape& z,int id=-1){
    auto f=ColumnWord::source(z);Book g;
    Input in(f);
    Inventory leaf(g);leaf.run<true>(f,in);auto& h=leaf.out;auto v=leaf.b;
    assert(in.i==int(f.runs.size()));
    Expand ex(leaf.t);ex.flat(h);
    f.audit(h,g);
    ++cases;
    if(id>=0){
        std::cout<<id<<','<<f.n<<','<<f.runs.size()<<','<<f.size.size()<<','<<v.steps<<','<<v.nodes<<','<<v.roots<<','<<v.leaves<<','<<v.peak<<','<<v.marked<<','<<h.n<<','<<v.raw<<','<<v.head<<','<<v.unary<<','<<v.dead<<','<<v.choices<<','<<v.branch<<','<<v.depth<<','<<v.weighted<<','<<ex.calls<<','<<h.runs.size()<<'\n';
    }else{
        Input in2(f);Book d;
        Inventory a(d);a.run<false>(f,in2);
        auto& x=a.out;
        assert(x.value==h.value&&x.size==h.size&&x.p==h.p&&x.offset==h.offset);
    }
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(make_tape(c));});
    std::mt19937 g(9117);
    for(int j=0;j<3000;j++){
        Bytes x;int m=2+g()%36;
        for(int k=1+g()%40;k;k--)x.insert(x.end(),1+g()%20,Byte(g()%m));
        auto c=from(x,g()%x.size());attempt(make_tape(c));
    }
    std::cerr<<cases<<" forest trials\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,abc,steps,nodes,roots,leaves,live,marked,m,raw,head,unary,dead,choices,branches,depth,weighted,pull,flat\n";
    if(std::string(argv[1])=="forced"){
        for(int i=16;i<=1024;i*=2)attempt(make_tape(forced::family(i)),i);
    }else for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)attempt(Tape::load(stem(argv[1],i)),i);
}
