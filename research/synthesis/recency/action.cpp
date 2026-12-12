#include "consume.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace session;
long long runs=0,accepted=0,identities=0;
void tiny(){
    diag::synthetic([](const Column& c){
        Tape t=make_tape(c);Raw a(t);Sizes k;Layout h(t,8,k);
        auto d=Dense(c);auto w=d.scalar(c.primary);bool good=d.period==c.n&&w.has_value();
        for(int n:{1,4,32}){
            auto l=generate(t,a,n);l.audit(h);
            Delivery e;assert(e.run(l)==good);if(good){assert(*w==e.result);++accepted;}++runs;
        }
    });
    std::mt19937 rng(7830405);
    for(int i=0;i<40000;i++){
        int s=1+rng()%256;
        auto make=[&](Action& u,int n,int p,Action&z,int mark){
            for(int j=0;j<n;j++){
                int r=rng()%s,w=(i%2)?1+rng()%23:1+rng()%15000;
                u.event(r,w,p);z.event(r,w,mark);
            }
        };
        int mark=rng()%(i%2?192:60000);
        Action a,b,c,z;
        make(a,rng()%10,mark,z,mark);
        make(b,rng()%10,mark-a.n,z,mark);
        make(c,rng()%10,mark-a.n-b.n,z,mark);
        assert(a.join(b).join(c)==z&&a.join(b.join(c))==z);
        ++identities;
    }
    std::cerr<<"synthetic "<<runs<<" accepted "<<accepted<<" both parenthesizations "<<identities<<'\n';
}
int main(int argc,char**argv){
    tiny();if(argc<2)return 0;
    std::cout<<"block,n,m,runs,k,packets,uses,hot,cold,shift,spills,with_thin,stores,pages,wires,joins,visits,edits,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Raw a(t);Sizes k;Layout h(t,4096,k);
        auto ref=file(p+".block");h.audit(read(p));
        for(int size:{1,2,4,8,16,32}){
            auto l=generate(t,a,size);l.audit(h);auto b=l.b;
            Delivery e;
            assert(e.run(l));
            assert(e.result.size()+4==ref.size()&&std::equal(e.result.begin(),e.result.end(),ref.begin()+4)&&crc(e.result)==t.crc);
            std::cout<<i<<','<<l.n<<','<<l.m<<','<<a.rank.size()<<','<<size<<','<<b.steps<<','<<b.uses<<','<<b.hits<<','<<b.cold<<','<<b.shifts<<','<<b.evict<<','<<b.holes<<','<<b.stores<<','<<b.flush<<','<<l.g.thick.size()<<','<<e.joins<<','<<e.visits<<','<<e.patches<<','<<e.result.size()<<','<<t.crc<<'\n';
        }
    }
}
