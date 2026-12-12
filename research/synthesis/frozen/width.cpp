#include "check.hpp"
#include "width.hpp"
#include <random>
using namespace frozen;
int trials=0;
void test(const Column& c,const Tape& t,int id=-1,const Bytes& ref={}){
    if(id<0&&Dense(c).period!=c.n)return;
    ++trials;
    auto u=ColumnWord::source(t);
    Initial a(u);Width w(a);bool ok=w.run();assert(ok);
    Network h(a,true);w.pass(h);auto v=w.b;
    if(id<0){
        audit(h,c,1);
        Network oracle(a);oracle.first();
        assert(oracle.b.price==v.price&&oracle.b.joined==v.merged);
        for(auto x:h.v){
            auto z=oracle.v.at(oracle.d[0].id[x.l]);
            assert(z.l==x.l&&z.f==x.f&&z.w==x.w);
        }
    }
    int k=1;
    while(h.root()<0){
        ++k;assert(k<=(id>=0?5:c.n));
        h.sweep(k);
        if(id<0)audit(h,c,k);
    }
    if(id<0)return;
    Bytes b;h.words.spell(h.root(),b);auto y=finish(b);
    assert(y.size()+4==ref.size()&&std::equal(y.begin(),y.end(),ref.begin()+4)&&crc(y)==t.crc);
    std::cout<<id<<','<<u.n<<','<<c.runs.size()<<','<<h.b.initial<<','<<v.init<<','<<v.groups<<','<<v.straight<<','<<v.join<<','<<v.fork<<','<<v.dead<<','<<v.one<<','<<v.chains<<','<<v.mono<<','<<v.again<<','<<v.cross<<','<<v.order<<','<<v.longest<<','<<v.price<<','<<v.merged<<','<<v.unit<<','<<v.edge<<','<<v.stored<<','<<v.mass<<','<<k<<','<<h.b.joined<<','<<h.b.test<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column& c){test(c,make_tape(c));});
    std::mt19937 g(6192);
    for(int it=0;it<3000;it++){
        Bytes x;int m=2+g()%18;
        for(int k=1+g()%34;k;k--)x.insert(x.end(),1+g()%8,Byte(g()%m));
        auto c=it%3?encode(x):from(x,g()%x.size());test(c,make_tape(c));
    }
    std::cerr<<trials<<" width trials\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,initial,components,all,straight,join,fork,dead,unit,chains,one,recheck,comp,widths,longest,open,first,unitjoin,edges,vertices,mass,k,smooth,scan\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);test(read(p),Tape::load(p),i,file(p+".block"));
    }
}
