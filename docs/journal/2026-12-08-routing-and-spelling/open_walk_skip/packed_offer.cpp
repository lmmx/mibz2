// Test a concrete 32-bit edge overlay on the completed-donor walk.
// Uses Graph for initial edges and for assertions. The chooser never reads
// an oracle offer or a saved decision. Trusted single-cycle inputs only.
#define main oracle_main
#include "lane_reuse.cpp"
#undef main

using Word=std::uint32_t;
using Record=unsigned __int128;
static_assert(sizeof(Word)==4 && sizeof(Record)==16);
constexpr Word ANCHOR=1u<<31, LOW=(1u<<29)-1;
constexpr Word ESC=(1u<<29)-(1u<<21); // reserve 2^19 records times four states
constexpr Word MASK18=(1u<<18)-1, MASK20=(1u<<20)-1;
bool tagged(Word w) { return (w&LOW)>=ESC; }
int index_of(Word w) { assert(tagged(w)); return ((w&LOW)-ESC)>>2; }

Record pack(Offer u, Word old) {
    assert(Word(u.off)<=MASK20 && Word(u.size)<=MASK20 && Word(u.d)<=MASK18);
    assert(Word(u.land)<=MASK18 && Word(u.last)<=MASK18 && Word(u.seg)<16 && old<=LOW);
    return Record(u.off) | Record(u.size)<<20 | Record(u.d)<<40 | Record(u.land)<<58
        | Record(u.last)<<76 | Record(u.seg)<<94 | Record(old)<<98;
}
Offer unpack_offer(Record v) {
    return {int(v>>94&15),int(v&MASK20),int(v>>20&MASK20),int(v>>40&MASK18),
            int(v>>58&MASK18),int(v>>76&MASK18)};
}
Word previous(Record v) { return Word(v>>98); }

struct Observation { int start=-1, physical=0, ordinary=0; };
struct Live {
    int seg=-1, x=-1, logical=0, ordinary=0, last=-1;
    array<Observation,2> open{};
};
struct Pick { Word plain; int which=-1; Offer u{}; };
struct Packed {
    const Replay& ref;
    const Graph& g;
    int bits=1, tick=0, jobs=0, next=0;
    vector<Word> edge;
    vector<Record> log;
    array<Live,K> lane;
    array<Word,K> issued;
    array<vector<Byte>,A> data;
    int twin=0, hit=0, both=0, declined=0, nested=0, forwarded=0, changed=0;
    int cuts=0, armed=0, short_runs=0, canceled=0, reads=0;
    int last_slot=0;

    Word base(int x) const { return (Word(g.dict.code[x])<<bits)|Word(g.f[x]); }
    explicit Packed(const Replay& r) : ref(r), g(r.g), edge(g.m) {
        while ((1<<bits)<g.m) ++bits;
        assert(bits<=18 && (g.dict.entries.size()<<bits)<=ESC);
        for (int x=0; x<g.m; ++x) {
            edge[x]=base(x);
            if (g.bar[x]>=0) edge[x]|=ANCHOR;
        }
        // Derive cut flags from decoded neighbours. This reference pass is
        // NOT a claim that production wiring can hide these comparisons.
        for (int x=0; x<g.m; ++x) for (int j : {0,1}) {
            int z=dir(j), y=x+z;
            bool cut=y<0 || y>=g.m || (edge[y]&ANCHOR)
                || (edge[y]&LOW)>>bits!=(edge[x]&LOW)>>bits
                || int(edge[y]&((1u<<bits)-1))!=int(edge[x]&((1u<<bits)-1))+z;
            assert(cut==bool(g.cut[j][x]));
            if (cut) edge[x]|=1u<<(29+j);
        }
    }

    // A second offer displaces the first header. The first displaces
    // the raw edge. Neither requires chasing a different rank.
    Pick choose(Word w, bool audit) {
        Pick p{w&LOW};
        if (!tagged(w)) return p;
        int depth=0;
        do {
            ++depth;
            int j=p.plain&1;
            Record v=log.at(index_of(p.plain));
            Offer u=unpack_offer(v);
            assert(bool(p.plain&2)==tagged(previous(v)));
            if (p.plain&2) assert((previous(v)&1)!=Word(j));
            if ((!ref.policy->aged || tick-u.last>=H) &&
                (u.d>p.u.d || (u.d==p.u.d && j<p.which))) {
                p.which=j;
                p.u=u;
            }
            p.plain=previous(v);
        } while (tagged(p.plain));
        assert(depth<=2);
        if (audit) {
            ++hit;
            reads+=depth;
            both+=depth==2;
            declined+=p.which<0;
        }
        return p;
    }

    void publish(int i, int j, int key, Offer u) {
        Word old=edge.at(key);
        assert(!(old&ANCHOR) && log.size()<(1u<<19));
        if (tagged(old)) {
            assert(!(old&2) && (old&1)!=Word(j));
            ++twin;
        }
        Word w=(old&~LOW) | (ESC+Word(log.size())*4+2*tagged(old)+j);
        log.push_back(pack(u,old&LOW));
        edge[key]=w;
        // Single worker. A lower-slot publication must update a matching
        // pending register if we want the earlier tape's decisions.
        for (int k=i; k<last_slot; ++k) if (key==lane[k].x) {
            issued[k]=w;
            ++forwarded;
        }
    }

    void step(int i, Word snapshot) {
        auto& l=lane[i];
        int x=l.x;
        assert(ref.read_at[x]==tick);
        auto& dst=data[l.seg];
        for (int j : {0,1}) if ((issued[i]>>(29+j))&1) {
            ++cuts;
            auto& v=l.open[j];
            if (v.start<0) continue;
            ++armed;
            int d=l.ordinary-v.ordinary;
            if (d<2) { ++short_runs; continue; }
            int z=dir(j);
            publish(i,j,v.start+z,{l.seg,v.physical,int(dst.size())-v.physical,d,x+z,l.last});
        }
        assert(issued[i]==edge[x]);
        Pick p=choose(issued[i],true);
        assert(p.plain==base(x));
        if (p.which<0 && tagged(issued[i]))
            nested+=tagged(edge.at(x-dir(issued[i]&1)));
        if (snapshot!=issued[i]) changed+=choose(snapshot,false).which!=p.which;
        if (p.which>=0) {
            auto u=p.u;
            const auto& job=ref.jobs.at(jobs++);
            assert(job.dst==l.seg && job.off==l.logical);
            const auto& v=job.source;
            assert(u.seg==v.seg && u.size==v.size && u.d==v.d && u.last==v.last && u.land==v.land);
            const auto& src=data[u.seg];
            assert(u.off+u.size<=int(src.size()));
            assert(!std::memcmp(src.data()+u.off,ref.buf[v.seg].data()+v.off,u.size));
            assert(!std::memcmp(src.data()+u.off,g.text.data()+g.pos[x],u.size));
            for (int j : {0,1}) canceled+=l.open[j].start>=0 && !((issued[i]>>(29+j))&1);
            l.open={};
            l.x=u.land;
            l.logical+=u.size;
        } else {
            auto& w=g.dict.entries[p.plain>>bits].bytes;
            dst.insert(dst.end(),w.begin(),w.end());
            l.x=p.plain&((1u<<bits)-1);
            ++l.ordinary;
            l.logical+=int(w.size());
            l.last=tick;
            for (int j : {0,1}) if ((issued[i]>>(29+j))&1)
                l.open[j]={l.x,int(dst.size()),l.ordinary};
        }
        ++tick;
    }
    bool ended(int i) {
        auto& l=lane[i];
        if (!(edge[l.x]&ANCHOR)) return false;
        assert(ref.end[l.seg]==g.bar[l.x] && l.logical==int(ref.buf[l.seg].size()));
        return true;
    }
    bool start(int i) {
        while (next<A) {
            int a=next++;
            lane[i]=Live{};
            lane[i].seg=a;
            lane[i].x=g.anchor[a];
            for (auto& u : lane[i].open) u.start=lane[i].x;
            last_slot=i+1;
            issued[i]=edge[lane[i].x];
            step(i,issued[i]);
            if (!ended(i)) return true;
        }
        return false;
    }
    void run() {
        int k=0;
        while (k<K && start(k)) ++k;
        while (k) {
            // Aborted/control-only batches make no choices.
            last_slot=k;
            for (int i=0; i<k; ++i) {
                issued[i]=edge[lane[i].x];
                assert(!(issued[i]&ANCHOR));
            }
            auto snapshot=issued;
            for (int i=0; i<k; ++i) step(i,snapshot[i]);
            for (int i=0; i<k;) {
                if (ended(i) && !start(i)) { lane[i]=lane[--k]; continue; }
                ++i;
            }
        }
        assert(jobs==ref.t.jumps && tick==ref.cache.clock && int(log.size())==ref.t.pub);
        assert(hit==jobs+declined && hit==ref.t.ready);
        // Demonstrate restoration before a stock fallback or edge reuse.
        for (int x=0; x<g.m; ++x) {
            edge[x]=choose(edge[x],false).plain;
            assert(edge[x]==base(x));
        }
    }
    void report(int b, const Column& col) const {
        std::cout<<b<<','<<col.crc<<','<<ref.policy->name<<','<<g.m<<','<<bits<<','
                 <<g.dict.entries.size()<<','<<tick<<','<<log.size()<<','<<twin<<','<<hit<<','
                 <<both<<','<<reads<<','<<jobs<<','<<declined<<','<<nested<<','<<forwarded<<','
                 <<changed<<','<<cuts<<','<<armed<<','<<short_runs<<','<<canceled<<'\n';
    }
};

int main(int argc, char** argv) {
    if (argc<2) return 2;
    std::cout<<"block,crc,arm,m,bits,codes,dispatch,pub,twin,tagged,double,read_records,jobs,"
               "declined,nested,forwarded,changed,cuts,armed,short_runs,canceled\n";
    int blocks=0;
    for (int i=1; i<argc; ++i) {
        std::ifstream src(argv[i],std::ios::binary);
        if (!src) throw std::runtime_error(argv[i]);
        vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};
        std::uint64_t win=0;
        while (in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if (win!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch (Incomplete&) { break; }
            win=0;
            if (c.n<65536) continue;
            checked_bytes(c);
            Graph g(c);
            ++blocks;
            Base b(g.m);
            Replay(g,b,nullptr).walk(false);
            for (Policy p : {Policy{"both_aged",false,true,true},Policy{"both",false,false,true}}) {
                Replay ref(g,b,&p);
                ref.walk(false);
                Packed audit(ref);
                audit.run();
                audit.report(blocks,c);
            }
        }
    }
    return !blocks;
}
