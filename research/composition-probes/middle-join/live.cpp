// Inserted directly after each final H store in an isolated copy of I's reader.
// Only k carries operational state. entered and published audit information dates.
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <vector>

using Id=uint32_t;
constexpr Id vacant=~0u, limit=1u<<18;
static std::vector<Id> k(limit,vacant),entered(limit),published(limit);
static Id tick;
static int pending,peak;
static uint64_t waiting=0,immediate=0;
struct Entry {Id x,w,h,op;};
static std::vector<Entry> events;
static bool save;

static void record(Id x,Id w,Id h,Id op) {
    if (save) events.push_back({x,w,h,op});
}
static void assign_k(Id x,Id answer) {
    assert(entered[x] && !published[x]);
    k[x]=answer;
    published[x]=tick;
}
static void advance(const std::vector<Id>& h,Id x,Id answer) {
    assert(!entered[x] && !published[x] && answer==h[x]);
    entered[x]=++tick;
    Id origin=k[x];
    if (origin!=vacant) {
        assert(origin<limit && (h[origin]&(limit-1))==x);
        assign_k(origin,answer);
        --pending;
    }
    const Id y=answer&(limit-1);
    if (h[y]<0xfffc0000u) {
        assign_k(x,h[y]);
        immediate+=save;
    } else {
        assert(!entered[y] && !published[y] && k[y]==vacant);
        k[y]=x;
        ++pending;
        waiting+=save;
    }
    if (save) peak=std::max(pending,peak);
}

#include "resident.hpp"

static std::ofstream logdata;
static void put(Id x) {
    for (int i=0;i<4;++i) logdata.put(char((x>>(8*i))&255));
}
static void dump(const diag::Bytes& v) {
    logdata.write(reinterpret_cast<const char*>(v.data()),v.size());
}
static void test(const Column& c,int number,const std::string& path="") {
    save=number>=0;
    tick=0;
    events.clear();
    feedback::GraphInput e;
    e.load(c);
    physical::Machine m(e);
    auto raw=m.run();
    auto& p=m.p;
    assert(tick==Id(p.count) && pending==0);
    diag::Dense d(c);int z=c.primary;
    for (auto b:raw){assert(b==d.f[z]);z=d.psi[z];}
    diag::Bytes again;
    Id first=p.read(0,again,c.n),cursor[2]={0,first},i=0;
    while (int(again.size())<c.n) {
        auto& x=cursor[i++%2];
        assert(published[x]);
        Id word=k[x],op=p.span[word>>16];
        auto from=p.pool.begin()+(op&0x1fffff);
        Id take=std::min(Id(c.n-again.size()),op>>21);
        assert(take>0);
        again.insert(again.end(),from,from+take);
        x=word&physical::mask;
    }
    assert(again==raw);
    for (Id b=0;b<4;++b) for (Id j=0;j<p.slots[b];++j) {
        Id x=(b<<16)+j,y=p.location[x]&physical::mask;
        assert(k[x]==p.location[y] && published[x]==std::max(entered[x],entered[y]));
    }
    for (Id b=0;b<4;++b) for (Id j=0;j<p.slots[b];++j) {
        Id x=(b<<16)+j;
        k[x]=vacant;
        entered[x]=published[x]=0;
    }
    if (!save) return;
    assert(d.period==c.n && p.count==m.probes && events.size()==size_t(p.entries));
    auto out=d.scalar(c.primary);
    assert(out && diag::crc(*out)==c.crc);
    auto truth=diag::file(path+".block");
    assert(truth.size()==out->size()+4 && std::equal(out->begin(),out->end(),truth.begin()+4));
    put(number);put(c.n);put(c.crc);put(p.count);put(p.entries);put(p.pool.size());
    for (Id s:p.slots) put(s);
    for (auto v:events) {put(v.x);put(v.w);put(v.h);put(v.op);}
    dump(p.pool);dump(raw);
    std::cout<<number<<','<<c.n<<','<<p.count<<','<<p.opened<<','<<p.entries<<','<<m.word.size()
        <<','<<m.moves<<','<<p.pool.size()<<','<<*std::max_element(p.slots,p.slots+4)
        <<','<<*std::max_element(p.words,p.words+4)<<','<<p.head.probes<<','<<p.head.furthest<<'\n';
}
int main(int argc,char** argv) {
    assert(argc==3);
    logdata.open(argv[2],std::ios::binary);
    int tiny=0;
    diag::synthetic([&](const Column& c){test(c,-1);++tiny;});
    assert(tiny==48110);
    std::cout<<"block,n,live,cuts,words,peak,moves,spells,slots,records,probes,far\n";
    for (int b=0;b<431;++b) {
        std::string file=diag::stem(argv[1],b);
        test(diag::read(file),b,file);
    }
    logdata.close();
    assert(logdata.good() && immediate+waiting==35995092);
    std::cerr<<"synthetic "<<tiny<<" immediate "<<immediate<<" deferred "<<waiting<<" peak "<<peak<<'\n';
}
