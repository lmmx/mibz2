#include "pair.hpp"
#include <sys/mman.h>
#include <chrono>
#include <random>
using namespace paired;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();}
inline u next(u base,u index){
    // The scaled index is truncated as part of effective address
    // formation. No instruction to examine the tag on this path.
    __asm__ volatile("movl (%k1,%k0,4),%k0":"+r"(index):"r"(base):"memory");
    return index;
}
struct Low{
    Slot*s;
    u base;
    Low(){
        auto v=mmap(nullptr,1u<<22,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS|MAP_32BIT,-1,0);
        assert(v!=MAP_FAILED&&uintptr_t(v)+(1u<<22)<(1ULL<<32));
        base=u(uintptr_t(v));s=static_cast<Slot*>(v);
    }
    ~Low(){assert(munmap(s,1u<<22)==0);}
};
struct Emitter:Low{
    std::array<u,2> start{};
    u n=0,k=0,observation=0;
    Bytes raw,v;
    bool run(u expected){
        raw.clear();v.clear();
        u crc=~0u,a=256,same=0;
        auto spell=[&](u cur){
            u h=cur&address;assert(h<n);
            auto z=decode(s[h>>4],h&15,h>>4,observation);
            for(u j=0;j<z.d;j++){
                u x=b(z.word>>16);z.word<<=8;raw.push_back(b(x));
                if(same==4){
                    for(u t=0;t<x;t++){v.push_back(b(a));crc=feed(crc,b(a));}
                    a=256;same=0;
                }else{
                    v.push_back(b(x));crc=feed(crc,b(x));
                    same=a==x?same+1:1;a=x;
                }
            }
        };
        u l=start[0],r=start[1];
        for(u i=0;i<k/2;i++){
            // Independent, tagged addresses feeding the next pair.
            auto x=next(base,l),y=next(base,r);
            spell(l);spell(r);l=x;r=y;
        }
        if(k&1){
            auto x=next(base,l);
            spell(l);l=r;r=x;
        }
        return (l&address)==start[0]&&(r&address)==start[1]&&raw.size()==n&&same!=4&&~crc==expected;
    }
};
struct Bench{
    paired::Machine m;
    Emitter e;
    std::ifstream mask;
    std::ofstream program;
    wide sum=0;
    void run(u i,const Block&z,const Lap&l){
        u n;mask.read((char*)&n,4);assert(mask&&n==z.n);
        Bytes bits((n+7)/8);mask.read((char*)bits.data(),bits.size());assert(mask);
        auto a=Clock::now();
        m.select(z.l,z.p,bits);
        auto init=ns(a);a=Clock::now();
        m.pack(e.s);
        e.k=m.p.k;e.n=n;e.start={m.id(z.p),m.id(m.p.to(z.p))};
        auto pack=ns(a);a=Clock::now();
        assert(e.run(z.crc));
        auto emit=ns(a);a=Clock::now();
        sum+=consume(e.v);auto read=ns(a);
        assert(e.v==l.decoded&&e.raw==l.raw);
        m.verify(e.s);
        auto cursors=e.start;
        u x=z.p;
        for(u j=0;j<e.k;j++){
            auto&cur=cursors[j&1];
            assert(m.id(x)==(cur&address));
            cur=next(e.base,cur);
            assert(cur==e.s[x>>4].a[m.id(x)&15]);
            x=m.p.to(x);
        }
        assert(x==z.p);
        for(u j=0;j<2;j++)assert((cursors[j]&address)==e.start[(j+e.k)%2]);
        assert(!e.run(z.crc^1u));
        u head[6]{i,n,e.start[0],e.start[1],e.k,z.crc};
        program.write((const char*)head,sizeof(head));program.write((const char*)e.s,64*m.p.L);assert(program);
        std::cout<<i;
        for(u v:{n,u(e.v.size()),e.k,e.k&1,m.active,u(m.sq.groups.size()),u(m.sq.tie.size()),m.first_unknown,
                 m.rounds,m.trials,m.again,u(m.flipped.size())})std::cout<<'\t'<<v;
        for(wide v:{m.space,init,pack,emit,read})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==4||argc==5);Bench b;
    if(argc==5){
        auto mode=std::stoi(argv[4]);assert(mode==1||mode==2);
        b.m.sq.observation=b.e.observation=u(mode);
    }
    b.mask.open(argv[2],std::ios::binary);b.program.open(argv[3],std::ios::binary);
    std::cout<<"i\tn\tdecoded\tk\todd\tactive\tgroups\tedges\tunknown\trounds\ttrials\tretries\tflips\tspace\tinit\tpack\temit\tread\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){b.run(i,z,l);});
    assert(b.mask.peek()==EOF&&4*b.sum==2207528678264994632ULL);
    std::cerr<<"all distance-two visits, spellings, bodies, checks, fold "<<4*b.sum<<"\n";
}
