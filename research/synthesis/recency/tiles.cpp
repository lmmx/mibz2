#include "tiles.hpp"
#include "../anonymous/marginal.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace tiles;
int calls=0,accepted=0;
void attempt(const Tape& t,const Column& c,int id=-1,const Bytes& ref={}){
    Raw a(t);State q(t.alphabet);q.run<true>(a,t.p);
    auto& h=q.h;
    // The auditor materializes dense occurrence lists, never passed to q.
    Sizes p;Layout direct(t,4096,p);direct.audit(c);
    assert(h.root==direct.root&&h.m==direct.m&&h.at==direct.at&&h.counts==direct.counts&&h.g.order==direct.g.order);
    for(int i=0;i<int(h.g.thick.size());i++){
        auto f=h.g.thick[i],g=direct.g.thick[i];
        assert(f.l==g.l&&f.f==g.f&&f.a==g.a&&f.w==g.w);
    }
    for(int b=0;b<256;b++){
        vector<int> x;
        for(auto& y:h.queue[b])for(auto z:y.data){
            assert(z.prior==int(x.size()));
            for(U r=z.bits;r;r&=r-1)x.push_back(z.tile*64+ctz(r));
        }
        int j=0;for(auto& u:direct.queue[b])for(auto z:u.q)assert(x.at(j++)==z+u.base);
        assert(j==int(x.size()));
    }
    Dense d(c);auto g=d.scalar(c.primary);++calls;
    bool valid=d.period==c.n&&g.has_value();
    Spine s;
    if(!s.build(h.g)){assert(!valid&&id<0);return;}
    marginal::Observer obs(h,s);
    if(!obs.discover()){assert(!valid&&id<0);return;}
    Network net(h,std::move(s));
    marginal::Output out;
    bool ok=out.emit(net,obs.edits,obs.length);assert(ok==valid);
    if(ok){++accepted;assert(out.data==*g);}
    if(id<0)return;
    assert(ok&&ref.size()==out.data.size()+4&&std::equal(out.data.begin(),out.data.end(),ref.begin()+4)&&crc(out.data)==t.crc);
    auto b=q.b;
    std::cout<<id<<','<<h.n<<','<<h.m<<','<<b.tiles<<','<<b.events<<','<<b.vector<<','<<b.tails<<','<<b.deep<<','<<b.overflow<<','<<b.split<<','<<b.heavy<<','<<b.uses<<','<<b.groups<<','<<b.fragments<<','<<b.posts<<','<<b.hot<<','<<b.cold<<','<<b.shifts<<','<<b.evict<<','<<net.s.steps<<','<<net.one.v.arcs<<','<<obs.edits.size()<<','<<out.probes<<','<<out.data.size()<<','<<t.crc<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 gen(5032);
    for(int i=0;i<600000;i++){
        Byte r[16];int w=1+gen()%110;
        for(auto&v:r)v=gen()%(w+1);
        Names a,b;
        a.vector(_mm_loadu_si128((const __m128i*)r));
        b.scalar(r,16);assert(a.same(b,16));
    }
    diag::synthetic([](const Column&c){attempt(make_tape(c),c);});
    for(int i=0;i<1400;i++){
        Bytes x;
        int m=1+gen()%256;
        for(int k=10+gen()%160;k;k--){
            int n=gen()%5?1+gen()%8:1+gen()%122;
            x.insert(x.end(),n,gen()%m);
        }
        auto c=from(x,gen()%x.size());attempt(make_tape(c),c);
    }
    std::cerr<<"local 600000 synthetic "<<calls<<" accepted "<<accepted<<'\n';
    if(argc<2)return 0;
    std::cout<<"block,n,m,tiles,events,vector,tail,deep,short,split,heavy,uses,groups,masks,posts,hot,cold,shifts,evict,joins,arcs,edits,probes,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);
        attempt(Tape::load(p),read(p),i,file(p+".block"));
    }
}
