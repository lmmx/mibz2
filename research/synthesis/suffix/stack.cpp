#include "stack.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace namestack;
int tests=0;
void attempt(const Tape&t,int id=-1){
    ColumnWord u=ColumnWord::source(t);
    for(int k:{1,2,3,5,13,1000000}){
        if(id>=0&&k!=2&&k!=5&&k!=1000000)continue;
        Collect s(u.n,k);s.run(u);s.check(u);++tests;
        if(id<0)continue;
        auto b=s.b;
        std::cout<<id<<','<<u.n<<','<<k<<','<<s.out.size()<<','<<b.joins<<','<<b.peak<<','<<b.higher<<','<<b.maxd<<','<<b.depthsum<<','<<b.maxloop<<','<<b.root<<'\n';
    }
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(make_tape(c));});
    std::mt19937 g(9983);
    for(int it=0;it<1000;it++){
        Bytes x;int n=3+g()%25;
        for(int k=1+g()%60;k;k--)x.insert(x.end(),1+g()%12,Byte(g()%n));
        attempt(make_tape(from(x,g()%x.size())));
    }
    std::cerr<<tests<<" marked key tests\n";
    if(argc<2)return 0;
    std::cout<<"block,n,k,final,joins,peak,higher,maxd,depthsum,maxloop,root\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)attempt(Tape::load(stem(argv[1],i)),i);
}
