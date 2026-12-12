#include "reorder.hpp"
#include <sys/mman.h>
#include <chrono>
#include <random>
using namespace reorder;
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
struct Emit:Low{
    u n=0,start=0,lines=0;
    Bytes v;
    u events=0;
    bool run(u expect){
        v.clear();
        u x=start,left=n,crc=~0u,a=256,count=0;events=0;
        while(left){
            u here=x&address;if(here/16>=lines||(events&&here==start))return false;
            x=next(base,x);
            auto step=decode(s[here>>4],here&15);
            if(step.d>left)return false;
            events++;left-=step.d;
            for(u j=0;j<step.d;j++){
                auto c=b(step.word>>16);step.word<<=8;
                if(count==4){
                    for(u i=0;i<c;i++){v.push_back(b(a));crc=feed(crc,b(a));}
                    a=256;count=0;
                }else{
                    v.push_back(c);crc=feed(crc,c);
                    count=c==a?count+1:1;a=c;
                }
            }
        }
        return (x&address)==start&&count!=4&&~crc==expect;
    }
};
struct Bench{
    Emit receiver;
    Bind compiler;
    Paths model;
    std::ifstream grant;
    std::ofstream out;
    wide sum=0;
    void block(u i,const Block&z,const Lap&l){
        u n;grant.read((char*)&n,4);assert(n==z.n);
        Bytes mask((n+7)/8);grant.read((char*)mask.data(),mask.size());assert(grant);
        auto&r=receiver;auto&c=compiler;
        auto t=Clock::now();
        c.solve(z.l,z.p,mask,r.s);
        r.n=n;r.start=c.id[z.p];r.lines=c.p.L;
        auto prepare=ns(t);t=Clock::now();
        assert(r.run(z.crc));auto emit=ns(t);t=Clock::now();
        sum+=consume(r.v);auto take=ns(t);
        assert(r.events==c.p.k&&r.v==l.decoded);
        assert(!r.run(z.crc^1));
        c.verify(r.s);
        auto&path=model.kept;path.n=path.offers=0;path.lines=r.lines;path.rows.clear();
        u x=r.start,visit=z.p,j=0;
        while(j<n){
            auto here=x&address;assert(here==c.id[visit]&&here/16==visit/16);
            auto&s=r.s[here>>4];auto v=decode(s,here&15);
            for(u w=0;w<v.d;w++)assert(b(v.word>>(16-8*w))==l.raw.at(j+w));
            path.see(here>>4,true);j+=v.d;
            x=next(r.base,x);
            assert(x==s.a[here&15]);visit=c.p.to(visit);
        }
        assert((x&address)==r.start&&visit==z.p&&j==n&&path.n==r.events);
        auto a=model.optimal(path,512),b=model.optimal(path,4096),work=4*path.n+8*a+24*b;
        u h[4]{i,n,r.start,z.crc};
        out.write((const char*)h,sizeof(h));out.write((const char*)r.s,64*r.lines);assert(out);
        std::cout<<i;
        for(auto u1:{n,u(l.decoded.size()),c.p.k,c.active,c.bins,u(c.requested.size()),c.hidden,c.permuted,
                c.touched,c.spill,c.o.depth,a,b,work})std::cout<<'\t'<<u1;
        for(auto t1:{prepare,emit,take})std::cout<<'\t'<<t1;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==4);Bench bench;
    bench.grant.open(argv[2],std::ios::binary);bench.out.open(argv[3],std::ios::binary);
    std::cout<<"i\tn\tdecoded\tk\tactive\tbins\tpermutation\thidden\tmoved\tslots\tspill\tdepth\tm1\tm2\twork\tprepare\temit\ttake\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){bench.block(i,z,l);});
    assert(bench.sum*4==2207528678264994632ULL&&bench.grant.peek()==EOF);
    std::cerr<<"all steps, bytes, checks, ranks and fold "<<bench.sum*4<<"\n";
}
