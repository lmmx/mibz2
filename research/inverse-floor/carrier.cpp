#include "carrier.hpp"
#include <sys/mman.h>
#include <chrono>
#include <random>
using namespace carrier;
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
            auto step=Code::read(s[here>>4],here&15);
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
void verify(const Group&g,const Slot&s){
    for(u j=0;j<g.k;j++){
        auto x=Code::read(s,j);
        assert(x.d==g.a[j].d&&x.high(x.d)==g.a[j].high(x.d));
    }
}
void small(){
    for(u a=0;a<=16;a++)for(u b=0;a+b<=16;b++)
        for(u j=0;j<16;j++)assert(length(cuts(a,b),j)==u(1+(j>=a)+(j>=a+b)));
    std::mt19937 rng{0xabcd7781};
    for(u t=0;t<100000;t++){
        u k=1+rng()%16,prefix=rng()%4;Group g;
        u v=rng()&0xffffff,q=0xffffffu>>(prefix*8);
        for(u j=0;j<k;j++){
            u d=1+rng()%3,w=(v&~q)|(rng()&q);
            if(j&&rng()%4==0)w=g.a[j-1].word;
            g.push({j,d,w});
        }
        Group l,r;split(g,l,r);
        for(auto f:{l,r})if(f.k){
            Slot s{};Code c;assert(c.fit(f));c.store(f,s);verify(f,s);
        }
    }
}
struct Bench{
    Emit receiver;
    V<u> group,slot;
    Paths p;
    Make make;Table table;Marked m;Bytes grant;
    std::ifstream input,masks;
    std::ofstream output;
    wide sum=0;
    void block(u i,const Block&z,const Lap&l){
        m.receive(input,masks,0);assert(m.raw==l.raw);
        grant.resize(z.n);for(u j=0;j<z.n;j++)grant[j]=bool(m.d[j]);
        make.solve(z.l,z.p,grant,table);
        auto&t=make.p;
        auto&r=receiver;
        auto n=t.n,L=(n+15)/16;
        r.n=n;group.clear();slot.assign(n,~0u);
        u moved=0,splits=0,mono=0,multi=0,run=0,permuted=0;
        auto begin=Clock::now();
        auto pack=[&](const Group&g,u index){
            assert(index<65536);
            auto&line=r.s[index];line={};
            Code c;assert(c.fit(g));c.store(g,line);
            if(c.mono)mono+=g.k;else if(c.rle)run+=g.k;else multi+=g.k;
            group.push_back(index);
            for(u j=0;j<g.k;j++){
                auto x=g.a[j].id;
                assert(slot[x]==~0u&&t.d[x]);
                slot[x]=index*16+j;
                permuted+=t.id(x)!=slot[x];
            }
        };
        for(u h=0;h<L;h++){
            Group g,a,b;
            for(u x=h*16;x<std::min(n,h*16+16);x++)if(t.d[x])
                g.push({x,t.d[x],t.spell[x]});
            if(!g.k){r.s[h]={};continue;}
            moved+=split(g,a,b);pack(a,h);
            if(b.k)pack(b,L+splits++);
        }
        r.lines=L+splits;r.start=slot[z.p];
        for(u x=0;x<n;x++)if(t.d[x]){
            auto h=slot[x];auto&v=r.s[h>>4].a[h&15];
            assert(!(v&0x3fffffff)&&slot[t.next[x]]<=address);
            v|=slot[t.next[x]];
        }
        auto encoding=ns(begin);begin=Clock::now();
        assert(r.run(z.crc));auto execution=ns(begin);begin=Clock::now();
        sum+=consume(r.v);auto drain=ns(begin);
        assert(t.k==r.events&&r.v==l.decoded&&t.k==mono+multi+run);
        assert(!r.run(z.crc^1u));
        auto&path=p.kept;path.rows.clear();path.n=path.offers=0;path.lines=r.lines;
        u x=r.start,dist=0;
        while(dist<z.n){
            auto old=m.rank[dist],h=x&address;assert(h==slot[old]);
            auto&line=r.s[h>>4];auto j=h&15;
            auto step=Code::read(line,j);
            assert(step.d==t.d[old]&&step.high(step.d)==t.spell[old]>>(8*(3-step.d)));
            x=next(r.base,x);
            assert(x==line.a[j]&&(x&address)==slot[t.next[old]]);
            path.see(h>>4,true);dist+=step.d;
        }
        assert(dist==n&&path.n==r.events&&(x&address)==r.start);
        auto m1=p.optimal(path,512),m2=p.optimal(path,4096),work=4*path.n+8*m1+24*m2;
        u h[5]{i,n,r.start,z.crc,r.lines};
        output.write((const char*)h,sizeof(h));output.write((const char*)r.s,64*r.lines);assert(output);
        std::cout<<i;
        for(auto v:{z.n,u(r.v.size()),u(group.size()),r.events,r.lines,splits,moved,permuted,
                    mono,multi,run,m1,m2,work})std::cout<<'\t'<<v;
        for(auto v:{encoding,execution,drain})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==5);small();
    Bench b;b.input.open(argv[2],std::ios::binary);b.masks.open(argv[3],std::ios::binary);
    b.output.open(argv[4],std::ios::binary);
    std::cout<<"i\tn\tdecoded\tactive\tk\tlines\tsplits\tmoved\tpermuted\tmono\tmulti\trle\tm1\tm2\twork\tpack\temit\tdrain\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){b.block(i,z,l);});
    assert(b.sum*4==2207528678264994632ULL&&b.input.peek()==EOF&&b.masks.peek()==EOF);
    std::cerr<<"100000 tests and actual pin, fold "<<b.sum*4<<"\n";
}
