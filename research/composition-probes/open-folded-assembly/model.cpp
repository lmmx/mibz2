// Derived from round-68 lane_reuse.cpp. Costed M2 storage; no holes or repair pass.
// One-worker lane order from src/open/lanes.rs. Separate edge-only and mixed
// reference models retained for policy auditing. Memory prices the complete new ledger.
#include "bzip_column.hpp"
#include <cstring>
#include <numeric>
#include <utility>
#ifdef NDEBUG
#error "Run the audits with assertions enabled"
#endif

using std::array;
using std::vector;
constexpr int A = 16, K = 4, H = 4096, R = 16; // anchors, lanes, lines, ranks/line
constexpr int dir(int j) { return j ? -1 : 1; }

#include "lane_dictionary.hpp"

struct Graph {
    Dictionary dict;
    int m = 0, mark;
    vector<Byte> text;
    vector<int> f, pos, len, bar;
    array<int,A> anchor;
    array<vector<Byte>,2> cut, probe;

    explicit Graph(const Column& c) : text(c.n) {
        // Scalar Psi oracle. The decoder decisions below receive no text coordinates.
        vector<int> psi(c.n), rank(c.n,-1);
        vector<Byte> L(c.n);
        rank[c.primary] = 0;
        for (auto r : c.runs) for (int i=0; i<r.len; ++i) {
            psi[r.dest+i] = r.source+i;
            L[r.source+i] = r.symbol;
            if (r.len <= 16) rank[r.source+i] = 0;
        }
        for (int& x : rank) if (x == 0) x = m++;
        assert(m >= 256);
        mark = rank[c.primary];
        pos.resize(m); len.resize(m); f.resize(m);
        int row=c.primary, prev=-1;
        for (int i=0; i<c.n; ++i) {
            assert(!i || row!=c.primary);
            int x=rank[row];
            if (x>=0) {
                if (prev>=0) { f[prev]=x; len[prev]=i-pos[prev]; }
                pos[x]=i;
                prev=x;
            }
            row=psi[row];
            text[i]=L[row];
        }
        assert(row==c.primary);
        f[prev]=mark; len[prev]=c.n-pos[prev];
        dict.build(c,L,rank,f,text,pos,len);
        bar.assign(m,-1);
        for (int a=0; a<A; ++a) {
            anchor[a]=(mark+a*m/A)%m;
            bar[anchor[a]]=a;
        }
        for (int j : {0,1}) {
            int z=dir(j);
            cut[j].resize(m);
            probe[j].resize(m);
            for (int x=0; x<m; ++x) {
                int y=x+z;
                cut[j][x]=y<0 || y>=m || bar[y]>=0 || f[y]!=f[x]+z ||
#ifdef BYTES
                    len[x]!=len[y] || std::memcmp(&text[pos[x]],&text[pos[y]],len[x]);
#else
                    dict.code[x]!=dict.code[y];
#endif
            }
            // Two ordinary good steps required. Check the shifted key only there.
            for (int x=0; x<m; ++x) {
                int s=f[x];
                if ((cut[j][x] || bar[s]>=0) && !cut[j][s] &&
                    bar[f[s]]<0 && !cut[j][f[s]]) probe[j][s+z]=1;
            }
        }
    }
};

// Timestamp of last real edge read and fully associative LRU state. No insertion
// for skipped interiors. Padded sentinel links head (MRU) to tail (LRU).
struct Model {
    struct Line { int last=-1, prev=-1, next=-1; };
    int head, used=0, clock=0, cold=0, misses=0;
    vector<Line> l;
    explicit Model(int m) : head((m+R-1)/R), l(head+1) {
        l[head].next=l[head].prev=head;
    }
    int age(int x) const {
        int t=l[x/R].last;
        return t<0 ? -1 : clock-t;
    }
    void unlink(int i) {
        auto& a=l[i];
        l[a.prev].next=a.next;
        l[a.next].prev=a.prev;
        a.prev=-1;
    }
    bool read(int x) {
        int i=x/R;
        auto& a=l[i];
        bool miss=a.prev<0;
        if (miss) {
            ++misses;
            cold+=a.last<0;
            if (used==H) unlink(l[head].prev);
            else ++used;
        } else unlink(i);
        a.last=clock++;
        a.prev=head; a.next=l[head].next;
        l[a.next].prev=l[head].next=i;
        return miss;
    }
};

// Four-way LRU, one set per line index mod 1024. Disjoint, aligned arrays.
// The edge-only and mixed traces both charge each jump a dispatch edge.
struct FourWay {
    array<array<int,4>,1024> set{};
    int edge=0, word=0;
    bool miss(int line) {
        auto& ways=set[line%1024];
        int incoming=line+1; // zero is invalid
        for (auto& v : ways) {
            bool hit=v==line+1;
            std::swap(incoming,v);
            if (hit) return false;
        }
        return true;
    }
    void dictionary(const Dictionary& d, int x) {
        int h=d.code[x];
        auto& e=d.entries[h];
        word+=miss(65536+h/64);  // one-byte lens
        word+=miss(131072+h/4);  // inline slot, including LONG offsets
        if (e.off>=0)
            for (int p=e.off/64; p<=(e.off+int(e.bytes.size())-1)/64; ++p)
                word+=miss(196608+p);
    }
};

struct Hist {
    int near=0, mid=0, far=0, cold=0;
    void add(int age) {
        if (age<0) ++cold;
        else if (age<256) ++near;
        else if (age<H) ++mid;
        else ++far;
    }
    int total() const { return near+mid+far+cold; }
    void print() const { std::cout<<','<<near<<','<<mid<<','<<far<<','<<cold; }
};
struct Stats {
    int pub=0, late=0, probes=0, ready=0, age_reject=0;
    int jumps=0, gross=0, cross=0, bytes=0, later=0, ordinary=0;
    int removed_miss=0, gains=0, losses=0, seam=0, far_cross=0;
    Hist live, interior, baseline, paired;
};
struct Base {
    vector<int> age;
    vector<Byte> miss;
    int misses=0, cold=0, four=0, mixed=0, dict=0;
    explicit Base(int m) : age(m), miss(m) {}
};
struct Offer {
    int seg=-1, off=0, size=0, d=0, land=0, last=-1; int packed=0, padding=0;
};
static_assert(sizeof(Offer)==32);
struct Lane {
    int seg=-1, x=-1, slot=0;
    array<Offer,2> run;
};
struct Policy {
    const char* name;
    bool local=false, aged=false, both=false, spread=false;
};

#include "storage.hpp"
struct Replay {
    const Graph& g;
    Base& base;
    const Policy* policy; // null for ordinary baseline
    int directions;
    Model cache;
    FourWay four, mixed;
    array<int,K> words{};
    int nw=0;
    Memory mem;
    Storage store;
    array<int,K> wordsegs{};
    void emit() {
        for (int i=0; i<nw; ++i) {mixed.dictionary(g.dict,words[i]);mem.word(g.dict,words[i]);store.append(wordsegs[i],words[i],g);}
        nw=0;
    }
    Stats t;
    vector<int> read_at;
    array<vector<Offer>,2> table;

    array<int,A> end{};

    Replay(const Graph& graph, Base& b, const Policy* p)
        : g(graph), base(b), policy(p), directions(p && p->both ? 2:1),
          cache(g.m), store(mem,p!=nullptr), read_at(g.m,-1) {
        if (p) {
            for (int j=0; j<directions; ++j) table[j].resize(g.m);
            // Full per-rank Offer table, 32 bytes per direction/rank; zero-init paid.
            mem.touch(INIT,region(12),g.m*64);
            // Build packed cut/probe/anchor flags from packed edges. Code equality
            // is carried in the edge, so adjacent edge reads supply both tests.
            mem.touch(INIT,region(13),g.m);
            for(int j=0;j<2;++j) {
                int z=dir(j);
                for(int x=0;x<g.m;++x) {
                    mem.touch(INIT,region(0)+x*4,4);
                    if(x+z>=0&&x+z<g.m)mem.touch(INIT,region(0)+(x+z)*4,4);
                    mem.touch(INIT,region(13)+x,1);
                }
                for(int x=0;x<g.m;++x) {
                    int q=g.f[x];mem.touch(INIT,region(0)+x*4,4);
                    mem.touch(INIT,region(13)+x,1);mem.touch(INIT,region(13)+q,1);
                    if((g.cut[j][x]||g.bar[q]>=0)&&!g.cut[j][q]) {
                        mem.touch(INIT,region(0)+q*4,4);mem.touch(INIT,region(13)+g.f[q],1);
                        if(g.bar[g.f[q]]<0&&!g.cut[j][g.f[q]])mem.touch(INIT,region(13)+q+z,1);
                    }
                }
            }
        }
    }

    void demand(int x) {
        assert(read_at[x]==-1);
        read_at[x]=cache.clock;
        if (!policy) base.age[x]=cache.age(x);
        mem.touch(EDGE,region(0)+x*4,4);
        four.edge+=four.miss(x/R);
        mixed.edge+=mixed.miss(x/R);
        bool miss=cache.read(x);
        if (!policy) base.miss[x]=miss;
        else {
            t.gains+=base.miss[x] && !miss;
            t.losses+=!base.miss[x] && miss;
        }
    }

    // Publish a closed ordinary run before probing the same slot.
    void close(Lane& lane, int j) {
        auto& u=lane.run[j];
        if (!g.cut[j][lane.x]) return;
        if (u.d>=2) {
            int key=u.land+dir(j); // during observation land holds the starting rank
            assert(g.probe[j][key] && table[j][key].seg<0);
            u.land=lane.x+dir(j);
            table[j][key]=u;
            mem.touch(PUBLISH,region(12)+(j*g.m+key)*32,32);
            ++t.pub;
            t.late+=read_at[key]!=-1;
        }
        u=Offer{};
    }

    // The oracle follows both paths for audits and attribution only. It never
    // advances the live trace except for the single initial dispatch demand.
    void jump(Lane& lane, int j, Offer u) {
        int x=lane.x, z=dir(j), size=0;
        assert(u.packed+u.size<=int(store.packed[u.seg].size()));
        ++t.jumps; t.gross+=u.d; t.bytes+=u.size;
        t.cross+=(lane.seg!=u.seg)*u.d;
        t.later+=g.pos[x-z]>g.pos[x];
        for (int i=0; i<u.d; ++i) {
            assert(g.bar[x]<0 && read_at[x]==-1);
            int s=x-z;
            assert(!g.cut[j][s] && read_at[s]>=0 && read_at[s]<=u.last);
            int gap=cache.age(x);
            t.live.add(gap);
            t.paired.add(cache.clock-read_at[s]);
            t.seam+=x/R!=s/R;
            t.far_cross+=gap>=H && lane.seg!=u.seg;
            if (!i) demand(x);
            else {
                t.interior.add(gap);
                t.baseline.add(base.age[x]);
                t.removed_miss+=base.miss[x];
                read_at[x]=-2; // bypassed, never an ordinary source
            }
            size+=g.len[x];
            x=g.f[x];
        }
        assert(x==u.land && size==u.size);
        store.copy(lane.seg,u.seg,u.packed,u.size);
        lane.x=u.land;
        lane.run={}; // any jump cancels all open observations in this lane
    }

    void step(Lane& lane) {
        int x=lane.x, a=lane.seg;
        int out_size=store.logical[a];
        if (policy) {
            mem.touch(FLAGS,region(13)+x,1);
            mem.touch(FLAGS,region(14)+lane.slot*64,64);
            int pick=-1, best=0;
            bool ready=false;
            for (int j=0; j<directions; ++j) {
                close(lane,j);
                if (!g.probe[j][x]) continue;
                ++t.probes;
                mem.touch(PROBE,region(12)+(j*g.m+x)*32,32);
                const Offer& u=table[j][x];
                if (u.seg<0 || (policy->local && u.seg!=a)) continue;
                ready=true;
                if (policy->aged && cache.clock-u.last<H) continue;
                if (u.d>best) { best=u.d; pick=j; }
            }
            t.ready+=ready;
            if (pick>=0) return jump(lane,pick,table[pick][x]);
            t.age_reject+=ready;
        }
        ++t.ordinary;
        wordsegs[nw]=a;words[nw++]=x;
        demand(x);
        int y=g.f[x];
        out_size+=g.len[x];
        if (policy) for (int j=0; j<directions; ++j) {
            auto& u=lane.run[j];
            if (g.cut[j][x]) u={a,out_size,0,0,y,-1,int(store.packed[a].size())+g.len[x]};
            else if (u.seg>=0) {
                ++u.d;
                u.size+=g.len[x];
                u.last=cache.clock-1;
            }
        }
        lane.x=y;
    }

    void walk(bool spread,unsigned crc,std::ofstream& binary) {
        array<Lane,K> lanes;
        for(int i=0;i<K;++i)lanes[i].slot=i;
        int next=0;
        auto start=[&](Lane& l) {
            while (next<A) {
                int a=spread ? (next%K)*(A/K)+next/K : next;
                ++next;
                int slot=l.slot;l={a,g.anchor[a],slot,{}};store.slot[a]=slot;
                for (auto& u : l.run) u={a,0,0,0,l.x,-1};
                step(l); // startup consumes the anchor, even for singleton segments
                emit();
                if (g.bar[l.x]<0) return true;
                end[a]=g.bar[l.x];store.finish(a);
            }
            return false;
        };
        int k=0;
        while (k<K && start(lanes[k])) ++k;
        while (k) {
            // One decision per active lane per round. A higher slot sees all
            // lower-slot publications this round. Refill only after the round.
            for (int i=0; i<k; ++i) step(lanes[i]);
            emit(); // fetch the batch of edges before taking dictionary reads
            for (int i=0; i<k;) {
                auto& l=lanes[i];
                if (g.bar[l.x]>=0) {
                    end[l.seg]=g.bar[l.x];store.finish(l.seg);
                    if (!start(l)) { l=lanes[--k]; continue; }
                }
                ++i;
            }
        }
        assert(t.ordinary+t.gross==g.m && cache.clock==t.ordinary+t.jumps);
        assert(t.live.total()==t.gross && t.interior.total()==t.gross-t.jumps);
        assert(t.ready==t.jumps+t.age_reject);
        if (!policy) {
            base.misses=cache.misses; base.cold=cache.cold;
            base.four=four.edge; base.mixed=mixed.edge; base.dict=mixed.word;
        }
        assert(base.misses-cache.misses==t.removed_miss+t.gains-t.losses);
        vector<int> order; int a=0;
        for(int i=0;i<A;++i){assert(std::find(order.begin(),order.end(),a)==order.end());order.push_back(a);a=end[a];}
        assert(a==0);store.assemble(order,g,crc,binary);
    }

    void report(int block,const Column& c) const {
        std::cout<<block<<','<<c.crc<<','<<(policy?"folded_aged":"m2_baseline")<<','<<c.n<<','<<g.m
                 <<','<<t.pub<<','<<t.probes<<','<<t.jumps<<','<<t.bytes<<','<<t.later<<','<<store.cross_slab
                 <<','<<store.peak_bytes<<','<<mem.total();
        for(auto x:mem.fills)std::cout<<','<<x;
        for(auto x:mem.touches)std::cout<<','<<x;
        std::cout<<'\n';
    }

};

int main(int argc,char**argv) {
    if(argc<3)return 2;
    std::ofstream binary(argv[1],std::ios::binary);
    std::cout<<"block,crc,arm,n,m,pub,probes,jumps,bytes,later_jobs,source_slab_crossings,storage_bytes,total_fills";
    for(auto s:names)std::cout<<','<<s<<"_fills";
    for(auto s:names)std::cout<<','<<s<<"_touches";
    std::cout<<'\n';
    const Policy aged={"both_aged",false,true,true};int blocks=0;
    for(int i=2;i<argc;++i) {
        std::ifstream src(argv[i],std::ios::binary);if(!src)throw std::runtime_error(argv[i]);
        vector<Byte>data((std::istreambuf_iterator<char>(src)),{});Reader in{data,0};std::uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;if(win!=0x314159265359ULL)continue;
            Column c;try{c=unpack(in);}catch(Incomplete&){break;}win=0;if(c.n<65536)continue;
            checked_bytes(c);Graph g(c);++blocks;Base b(g.m);
            Replay plain(g,b,nullptr);plain.walk(false,c.crc,binary);plain.report(blocks,c);
            Replay folded(g,b,&aged);folded.walk(false,c.crc,binary);folded.report(blocks,c);
        }
    }
    return !blocks;
}
