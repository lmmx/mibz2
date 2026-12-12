// A pending cell contains the first side of one join. Its type follows
// from the type of the other side when that side arrives.
#include <cassert>
#include <cstdint>
#include <vector>

using Code = uint32_t;
constexpr Code empty = ~Code(0), slots = 1u<<18;
struct Joins {
    std::vector<Code> first, k, at;
    int pending=0,peak=0;
    Code clock=0;
    Joins():first(slots,empty),k(slots,empty),at(slots,empty){}
    void side(Code pivot,Code data,bool past) {
        auto& v=first[pivot];
        if (v==empty) {
            v=data;
            if (++pending>peak) peak=pending;
        } else {
            Code x=past?data:v;
            Code answer=past?v:data;
            assert(k[x]==empty && answer!=empty);
            k[x]=answer;
            at[x]=clock;
            v=empty;
            --pending;
        }
    }
    void arrive(Code x,Code h) {
        side(x,h,false);
        side(h&(slots-1),x,true);
    }
};
static Joins* trace;
static void observe(Code x,Code h){trace->arrive(x,h);}
static void observe_read(){++trace->clock;}

#include "resident.hpp"
#include <fstream>

static void test(const std::string& path,int block, std::ostream& obs) {
    const auto c=diag::read(path);
    feedback::GraphInput e;e.load(c);
    physical::Machine m(e);
    Joins j;
    trace=&j;
    auto raw=m.run();
    trace=nullptr;
    const auto& p=m.p;
    assert(j.pending==0 && p.count==m.probes && int(j.clock)==p.count);
    for (Code x=0;x<slots;++x) {
        Code h=p.location[x];
        assert(j.first[x]==empty);
        if (h==empty) {assert(j.k[x]==empty);continue;}
        assert(h<physical::private_tag && j.k[x]==p.location[h&physical::mask]);
    }
    // The seed emits the first word. Cursors start at the two consecutive roots.
    diag::Bytes again;
    Code first=p.read(0,again,c.n);
    Code cursor[2]={0,first};
    Code ahead[6]{},letters[6]{},exposure[6]={1,2,4,8,16,64};
    for (Code t=1;t<j.clock;++t) {
        auto& x=cursor[(t-1)%2];
        Code h=j.k[x];
        assert(h<physical::private_tag && j.at[x]<=t);
        Code span=p.span[h>>16], n=span>>21;
        auto from=p.pool.begin()+(span&0x1fffff);
        assert(n>0 && size_t(c.n)>=again.size()+n);
        again.insert(again.end(),from,from+n);
        for (int b=0;b<6;++b) if (t-j.at[x]>=exposure[b]) {
            ahead[b]++; letters[b]+=n;
        }
        x=h&physical::mask;
    }
    assert(again==raw);
    diag::Dense d(c);int x=c.primary;
    for (auto b:again) {assert(b==d.f[x]);x=d.psi[x];}
    assert(d.period==c.n && x==c.primary);
    auto out=d.scalar(c.primary);
    assert(out && diag::crc(*out)==c.crc);
    auto truth=diag::file(path+".block");
    assert(truth.size()==out->size()+4 && std::equal(out->begin(),out->end(),truth.begin()+4));
    std::cout<<block<<','<<c.n<<','<<p.count<<','<<p.opened<<','<<p.entries<<','<<m.word.size()
        <<','<<m.moves<<','<<p.pool.size()<<','<<*std::max_element(p.slots,p.slots+4)
        <<','<<*std::max_element(p.words,p.words+4)<<','<<p.head.probes<<','<<p.head.furthest<<'\n';
    obs<<block<<','<<j.clock-1<<','<<c.n-(p.span[p.location[0]>>16]>>21)<<','<<j.peak;
    for (int b=0;b<6;++b) obs<<','<<ahead[b]<<','<<letters[b];
    obs<<'\n';
}

int main(int argc,char** argv) {
    assert(argc==3);
    std::ofstream obs(argv[2]);
    obs<<"block,nonseed,letters,peak";
    for (int b:{1,2,4,8,16,64}) obs<<",v"<<b<<",b"<<b;
    obs<<'\n';
    std::cout<<"block,n,live,cuts,words,peak,moves,spells,slots,records,probes,far\n";
    for (int b=0;b<431;++b) test(diag::stem(argv[1],b),b,obs);
    obs.close(); assert(obs.good());
}
