// Offline issue trace over the verified program, using actual partially filled lines.
// Each event can be advanced into earlier free slots. No source reads before deposit.
#include "model.hpp"
#include <sstream>
#include <omp.h>
using namespace lead;
namespace patch {
constexpr u poison=0x3fffffff;
struct Given {
    const Delivery& d;
    const Link& link;
    const Demand& a;
    const Clock& t;
    u k;
    V<Slot> blank;
    V<u> owner;
    Given(const Delivery& src, const Link& f, const Demand& answers, const Clock& time, u power)
        : d(src), link(f), a(answers), t(time), k(power),
          blank(f.table), owner(16*blank.size(),~0u) {
        for (u x:d.cursor) {
            u v=link.id[x];
            assert(owner[v]==~0u && x/16==v/16);
            owner[v]=x;
            blank[v/16].a[v%16]|=poison;
        }
    }
};

struct Run {
    const Given& g;
    V<Slot> src, dest;
    Bytes available, installed;
    V<u> width;
    u sources=0, lines=0, patches=0, patchbytes=0, missing=0, open=0, peak=0;
    u patched_before_peak=0;
    Bill bill;
    explicit Run(const Given& given):g(given),src(g.blank.size()),dest(src.size()),
        available(src.size(),0),installed(src.size(),0),width(src.size(),0) {}

    // Only the demanded group can introduce a native deposit, two stores
    // per newly touched source line. A miss in another group leaves poison.
    u resolve(u v,bool mandatory) {
        u x=g.owner[v];
        assert(x!=~0u);
        for (u p=0; p<g.k; ++p) {
            u line=x/16;
            if (!available[line]) {
                if (!mandatory) return poison;
                src[line]=g.d.s[line];
                ++sources;
                available[line]=1;
            }
            x=Link::get(src,x);
            assert(x<g.d.n);
        }
        return g.link.id[x];
    }
    void publish(u v,u group,u limit) {
        u line=v/16;
        bool first=!installed[line];
        if (first) {
            ++lines;
            bool hard=(g.blank[line].header()&255)>=248;
            width[line]=(hard || (limit && lines>limit)) ? 16 : group;
        }
        u w=width[line], start=v/w*w;
        if (!first && w==16) return;
        if (!first) {
            bool known=true;
            for (u j=start; j<start+w; ++j)
                if (g.owner[j]!=~0u && (dest[line].a[j%16]&poison)==poison)
                    known=false;
            if (known) return;
        }
        auto next=first?g.blank[line]:dest[line];
        for (u j=start; j<start+w; ++j) {
            if (g.owner[j]==~0u) continue;
            auto& word=next.a[j%16];
            if ((word&poison)!=poison) continue;
            auto value=resolve(j,true);
            assert(value<g.d.n);
            word=(word&~poison)|value;
            if (!first) { assert(open); --open; }
        }
        if (first) {
            for (u j=16*line; j<16*line+16; ++j) {
                if (g.owner[j]==~0u) continue;
                auto& word=next.a[j%16];
                if ((word&poison)!=poison) continue;
                u target=resolve(j,false);
                word=(word&~poison)|target;
                if (target==poison) { ++missing; ++open; }
            }
            peak=std::max(peak,open);
            dest[line]=next;
            installed[line]=1;
        } else {
            assert(w<=8 && start%16+w<=16);
            std::memcpy(dest[line].a+start%16,next.a+start%16,4*w);
            ++patches;
            patchbytes+=4*w;
        }
    }
    void verify(u group,u limit) {
        const auto& d=g.d;
        u lane[4]{}, count=0, prev=256;
        for (u j=0; j<g.k; ++j) lane[j]=g.link.id[d.cursor[j%d.m]];
        Bytes output;
        output.reserve(g.a.output.size());
        for (u i=0; i<d.m; ++i) {
            u v=lane[i%g.k];
            assert(v<d.n && v==g.link.id[d.cursor[i]]);
            publish(v,group,limit);
            u issued=2*(sources+lines)+patches;
            u was=bill.lead;
            bill.due(issued,g.t.free[i],i);
            if (bill.lead>was) patched_before_peak=patches;
            auto& line=dest[v/16];
            u next=line.a[v%16]&poison;
            assert(next<d.n && next==Link::get(g.link.table,v));
            lane[i%g.k]=next;
            auto answer=reorder::decode(line,v%16);
            auto check=reorder::decode(g.link.table[v/16],v%16);
            assert(answer.d==check.d && answer.high(answer.d)==check.high(check.d));
            for (u j=0; j<answer.d; ++j) {
                b c=b(answer.word>>16);
                answer.word<<=8;
                if (count==4) {
                    output.insert(output.end(),c,b(prev));
                    count=0; prev=256;
                } else {
                    output.push_back(c);
                    count=c==prev?count+1:1;
                    prev=c;
                }
            }
        }
        assert(!open && sources==d.active && lines==d.active && count!=4 && output==g.a.output);
        for (u j=0; j<g.k; ++j) assert(lane[(d.m+j)%g.k]==g.link.id[d.cursor[j%d.m]]);
        for (u i:d.first) {
            u line=d.cursor[i]/16;
            assert(!std::memcmp(&dest[line],&g.link.table[line],64));
        }
    }
};

std::string block(u i,Delivery& d) {
    d.charge(512,8); d.charge(4096,24);
    Demand a;
    a.derive(d,d.ticks);
    u pending=0;
    for (u j=0; j<d.m; ++j) {
        assert(pending<=d.ticks[j]);
        a.ready[j+1]=a.ready[j]+d.ticks[j]-pending;
        u n=a.amount[j];
        pending=n && n<4 ? 1 : n/32+std::popcount(n%32);
        a.bytes[j+1]=a.bytes[j]+pending;
    }
    std::ostringstream out;
    for (u k:{1,2,4}) {
        Link link;
        assert(link.bind(d,k)==0);
        Clock t(d,a,k);
        Cover base(d,t,k);
        Given g(d,link,a,t,k);
        for (u group:{16,8,4,2,1}) for (u limit:{0,4096}) {
            if (group==16 && limit) continue;
            Run r(g);
            r.verify(group,limit);
            assert(r.bill.lead>=base.lazy.lead);
            if (group==16 || k==1)
                assert(!r.patches && !r.missing && r.bill.lead==base.eager.lead);
            out<<i<<'\t'<<k<<'\t'<<group<<'\t'<<limit<<'\t'<<d.m<<'\t'<<d.active
               <<'\t'<<base.lazy.lead<<'\t'<<base.eager.lead<<'\t'<<r.bill.lead
               <<'\t'<<r.bill.at<<'\t'<<r.patched_before_peak<<'\t'<<r.patches
               <<'\t'<<r.patchbytes<<'\t'<<r.missing<<'\t'<<r.peak<<'\n';
        }
    }
    return out.str();
}
}
int main(int argc,char** argv) {
    assert(argc==2);
    std::ifstream in(argv[1],std::ios::binary);
    assert(in);
    std::cout<<"i\tk\tgroup\tlimit\tvisits\tlines\tlazy\teager\tlead\tat\tnear\tpatches\tbytes\tmissing\tpeak\n";
    for (u i=0; i<431; i+=12) {
        int n=std::min(12u,431-i);
        V<Delivery> work(n);
        V<std::string> rows(n);
        for (int b0=0; b0<n; ++b0) work[b0].load(in,i+b0);
        #pragma omp parallel for schedule(dynamic,1)
        for (int b0=0; b0<n; ++b0) rows[b0]=patch::block(i+b0,work[b0]);
        for (auto& row:rows) std::cout<<row;
        std::cerr<<i+n<<" blocks\n";
    }
    assert(in.peek()==EOF && std::cout);
}
