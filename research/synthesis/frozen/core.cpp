#include "check.hpp"
#include <random>
using namespace frozen;
int tests=0,stages=0;
void test(const Column& c,const Tape& t,int id=-1,const Bytes& ref={}){
    if(id<0&&Dense(c).period!=c.n)return;
    ++tests;
    auto u=ColumnWord::source(t);
    Initial a(u);Network h(a);
    for(int k=1;k<=(id>=0?5:u.n);k++){
        if(k==1)h.first();else h.sweep(k);
        ++stages;
        if(id<0)audit(h,c,k);
        assert(!h.closed);auto b=h.b;
        if(id>=0)std::cout<<id<<','<<u.n<<','<<c.runs.size()<<','<<k<<','<<b.initial<<','<<b.vertices<<','<<b.edges<<','<<b.slots<<','<<b.paths<<','<<b.price<<','<<b.joined<<','<<b.waves<<','<<b.test<<','<<b.retry<<','<<b.scans<<','<<b.rank<<','<<b.propose<<','<<b.again<<','<<b.multi<<','<<b.finds<<','<<b.probes<<','<<b.peak<<'\n';
        if(h.root()>=0)break;
    }
    assert(h.root()>0&&h.words.len(h.root())==u.n);
    Bytes x;h.words.spell(h.root(),x);
    if(id>=0){
        auto y=finish(x);
        assert(y.size()+4==ref.size()&&std::equal(y.begin(),y.end(),ref.begin()+4)&&crc(y)==t.crc);
    }
}
int main(int argc,char**argv){
    synthetic([](const Column& c){test(c,make_tape(c));});
    std::mt19937 g(92117);
    for(int it=0;it<5000;it++){
        Bytes x;int m=2+g()%18;
        for(int k=1+g()%34;k;k--)x.insert(x.end(),1+g()%8,Byte(g()%m));
        auto c=it%3?encode(x):from(x,g()%x.size());
        test(c,make_tape(c));
    }
    std::cerr<<tests<<" primitive trials "<<stages<<" stages\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,k,initial,vertices,edges,mass,opened,price,smooth,waves,visits,retries,scans,rank,offered,duplicate,multi,find,probes,peak\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);test(read(p),Tape::load(p),i,file(p+".block"));
    }
}
