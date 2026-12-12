#include "ranges.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace namestack;
int calls=0,accepted=0;
void attempt(const Tape& t,const Column& c,int id=-1,const Bytes& ref={}){
    auto v=ColumnWord::source(t);
    Dense d(c);
    for(int k:{1,2,5,1000000}){
        if(id>=0&&k!=5&&k!=1000000)continue;
        Ranges x(k,v);x.run(v);++calls;
        Collect y(v.n,k);y.run(v);x.check(v,y);
        auto b=x.b;std::optional<Bytes> z;
        if(k==1000000){
            z=x.emit(v);auto direct=d.scalar(t.p);
            assert(bool(z)==bool(d.period==c.n&&direct));
            if(z){assert(z==direct);++accepted;}
            if(id>=0)assert(z&&z->size()+4==ref.size()&&std::equal(z->begin(),z->end(),ref.begin()+4)&&crc(*z)==t.crc);
        }
        if(id<0)continue;
        std::cout<<id<<','<<v.n<<','<<k<<','<<b.steps<<','<<b.unit<<','<<b.joins<<','<<b.marks<<','<<b.lower<<','<<b.peak<<','<<b.read<<','<<b.inner<<','<<b.deep<<','<<b.mid<<','<<b.puts<<','<<b.lost<<','<<b.claims<<','<<b.aliases<<','<<b.maxd<<','<<b.maxchain<<','<<x.yield.size()<<','<<b.published<<','<<b.roots<<','<<(z?z->size():0)<<','<<(z?crc(*z):0)<<'\n';
    }
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(make_tape(c),c);});
    std::mt19937 g(33189);
    for(int i=0;i<1500;i++){
        Bytes x;int h=1+g()%24;
        for(int k=1+g()%32;k;k--)x.insert(x.end(),1+g()%22,Byte(g()%h));
        auto c=from(x,g()%x.size());attempt(make_tape(c),c);
    }
    std::cerr<<calls<<" tests "<<accepted<<" accepted\n";
    if(argc<2)return 0;
    std::cout<<"block,n,k,step,unit,joins,marks,higher,peak,read,inner,deep,mid,puts,lost,claims,alias,maxd,maxloop,parts,final,root,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto f=stem(argv[1],i);attempt(Tape::load(f),read(f),i,file(f+".block"));
    }
}
