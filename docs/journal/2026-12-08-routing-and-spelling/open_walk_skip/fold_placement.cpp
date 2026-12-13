// Reference for folding completed-donor copies into the backwards placement
// of src/open/lanes.rs. Use the frozen job generator, not its repaired output.
#define main lane_replay_main
#include "lane_reuse.cpp"
#undef main
#include <string>

constexpr int S=4096;
enum Mode { PLAIN, SEPARATE, SEGMENT, DIRECT };
const char* names[]={"plain","separate","segment","direct"};

struct Copy {
    int dst, src, len;  // upper bits of src give the segment
    int seg() const { return src>>20; }
    int pos() const { return src&((1<<20)-1); }
};
static_assert(sizeof(Copy)==12);

struct Layout {
    vector<Byte> text;
    array<int,A> order{}, size{}, packed{}, base{}, full{}, tail{}, job_line{};
    array<vector<Copy>,A> jobs;
    int packed_size=0, records=0, copied=0, before=0, src_split=0, dst_split=0;

    // Input cut is after full-chunk permutation. Cumulative full-chunk and
    // final bases are in text order, tails in a separate segment-index arena.
    void prepare(const vector<Job>& log) {
        int final=0, tails=0, lines=0;
        for (int s : order) {
            base[s]=final;
            packed[s]=packed_size;
            full[s]=size[s]/S*S;
            final+=size[s];
            packed_size+=full[s];
        }
        assert(final==int(text.size()));
        vector<Byte> hole(final);
        for (auto [a,q,u] : log) {
            assert(u.size>0 && u.off>=0 && u.off+u.size<=size[u.seg]);
            assert(q>=0 && q+u.size<=size[a]);
            assert(u.off<(1<<20));
            auto& v=jobs[a];
            assert(v.empty() || v.back().dst+v.back().len<=q);
            v.push_back({q,(u.seg<<20)|u.off,u.size});
            std::fill_n(hole.begin()+base[a]+q,u.size,1);
            ++records;
            copied+=u.size;
            before+=base[u.seg]+u.off<base[a]+q;
            src_split+=u.off<full[u.seg] && full[u.seg]<u.off+u.size;
            dst_split+=q<full[a] && full[a]<q+u.size;
        }
        for (int s=0; s<A; ++s) {
            tail[s]=tails;
            tails+=size[s]-full[s];
            job_line[s]=lines;
            lines+=(int(jobs[s].size())*12+63)/64;
            for (Copy job : jobs[s]) {
                int p=base[job.seg()]+job.pos();
                assert(!std::memchr(&hole[p],1,job.len));
                assert(!std::memcmp(&text[p],&text[base[s]+job.dst],job.len));
            }
        }
        assert(tails==final-packed_size);
    }
};

struct Settlement {
    const Layout& l;
    vector<Byte> out, tails;
    FourWay cache;
    int reads=0, alloc=0, meta=0, scan=0;
    int moves=0, moved=0, pieces=0, payload=0, skipped_identity=0;

    // Placement-only trace. Destinations and full bytes share an address
    // space. Tails and the 16 logs have disjoint cache-line addresses.
    Settlement(const Layout& layout, bool poison) : l(layout), out(l.text.size()),
        tails(l.text.size()-l.packed_size) {
        for (int s=0; s<A; ++s) {
            for (int x=0; x<l.size[s]; ++x) cell(s,x)=l.text[l.base[s]+x];
            if (poison) for (auto j : l.jobs[s])
                for (int x=0; x<j.len; ++x) cell(s,j.dst+x)^=255;
        }
        // out.resize(cycle_bytes, 0) on the already permuted buffer.
        for (int p=l.packed_size; p<int(out.size()); p+=64) alloc+=cache.miss(p/64);
    }
    Byte& cell(int s, int x) {
        return x<l.full[s] ? out[l.packed[s]+x] : tails[l.tail[s]+x-l.full[s]];
    }

    // Model a backwards move in destination-line pieces. Read all intersecting
    // source lines before the store. Perform the real move with overlap safety.
    void move(int dst, int src, int len, bool tail, bool repair) {
        if (!len) return;
        if (!tail && dst==src) {
            assert(!repair);
            skipped_identity+=len;
            return;
        }
        auto& from=tail ? tails : out;
        assert(src>=0 && dst>=0 && src+len<=int(from.size()) && dst+len<=int(out.size()));
        if (repair) {
            assert(tail || dst+len<=src || src+len<=dst);
            assert(!std::memcmp(&from[src],&l.text[dst],len));
            ++pieces;
            payload+=len;
        } else {
            assert(tail || dst>=src);
            ++moves;
            moved+=len;
        }
        for (int end=dst+len; end>dst;) {
            int lo=std::max(dst,(end-1)/64*64);
            for (int i=(src+lo-dst)/64; i<=(src+end-dst-1)/64; ++i)
                reads+=cache.miss((tail ? 65536 : 0)+i);
            alloc+=cache.miss((end-1)/64);
            end=lo;
        }
        std::memmove(&out[dst],&from[src],len);
    }

    // A not-yet-placed range can straddle its last full chunk and saved tail.
    // Always consume the tail part first when shifting a gap to the right.
    void raw(int s, int p, int len, int dst, bool repair) {
        int n=std::clamp(l.full[s]-p,0,len);
        if (len>n) move(dst+n,l.tail[s]+p+n-l.full[s],len-n,true,repair);
        if (n) move(dst,l.packed[s]+p,n,false,repair);
    }

    void place(int a, Mode mode) {
        int top=l.size[a];
        const auto& v=l.jobs[a];
        for (int i=int(v.size())-1; i>=0; --i) {
            for (int k=i*12/64; k<=(i*12+11)/64; ++k)
                meta+=cache.miss(131072+l.job_line[a]+k);
            auto j=v[i];
            int hi=j.dst+j.len, dst=l.base[a]+j.dst;
            assert(hi<=top);
            if (mode==DIRECT) raw(a,hi,top-hi,l.base[a]+hi,false);
            int b=j.seg(), p=j.pos(), src=l.base[b]+p;
            bool final=mode==SEPARATE || (mode==SEGMENT ? l.base[b]>=l.base[a] : src>dst);
            if (final) move(dst,src,j.len,false,true);
            else {
                assert(src+j.len<=dst);
                raw(b,p,j.len,dst,true);
            }
            top=j.dst;
        }
        if (mode==DIRECT) raw(a,0,top,l.base[a],false);
    }

    void run(Mode mode) {
        for (auto i=l.order.rbegin(); i!=l.order.rend(); ++i) {
            int a=*i;
            if (mode!=DIRECT) raw(a,0,l.size[a],l.base[a],false);
            if (mode==DIRECT || mode==SEGMENT) place(a,mode);
        }
        if (mode==SEPARATE)
            for (auto i=l.order.rbegin(); i!=l.order.rend(); ++i) place(*i,mode);
        assert(out==l.text);
        assert(payload==(mode==PLAIN ? 0 : l.copied));
        assert(moved+skipped_identity+(mode==DIRECT ? payload : 0)==int(out.size()));
        for (int p=0; p<int(out.size()); p+=64) scan+=cache.miss(p/64);
    }
};

void test() {
    // Kept prefix followed by a synthetic off-cycle donor. Retain *all*
    // segments until repair, before shortening and repeating the prefix.
    for (int shift : {0,1,S-1}) {
        Layout l;
        std::iota(l.order.begin(),l.order.end(),0);
        l.size[0]=S+shift;
        l.size[1]=S+13;
        l.size[2]=S;
        l.size[3]=3*S+9;
        l.size[4]=7;
        l.text.resize(std::accumulate(l.size.begin(),l.size.end(),0));
        for (int i=0; i<int(l.text.size()); ++i) l.text[i]=Byte((37*i+i/11)%251);
        vector<Job> log;
        auto copy=[&](int a,int q,int b,int p,int n) {
            int x=std::accumulate(l.size.begin(),l.size.begin()+a,q);
            int y=std::accumulate(l.size.begin(),l.size.begin()+b,p);
            std::memcpy(&l.text[x],&l.text[y],n);
            log.push_back({a,q,{b,p,n}});
        };
        copy(0,0,4,0,7);
        copy(1,4,1,1,2); // reading the stale pre-shift pointer would corrupt this
        copy(1,6,1,20,3);
        copy(1,S-3,3,3*S-4,8);
        copy(2,0,1,S-12,8);
        if (shift) copy(3,3*S-22,0,S-1,2);
        copy(3,3*S-20,1,S-7,4);
        copy(3,3*S-16,1,S-10,7);
        l.prepare(log);
        for (Mode mode : {PLAIN,SEPARATE,SEGMENT,DIRECT}) {
            Settlement model(l,mode!=PLAIN);
            model.run(mode);
        }
    }
}

int main(int argc,char** argv) {
    test();
    if (argc<2) return 2;
    std::cout<<"block,crc,arm,mode,n,jobs,hole_bytes,earlier,src_split,dst_split,"
               "moves,moved,pieces,repair_bytes,identity,reads,alloc,log,placement,scan,walk_credit\n";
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
            Base b(g.m);
            Replay(g,b,nullptr).walk(false);
            ++blocks;
            for (Policy p : {Policy{"both_aged",false,true,true},Policy{"both",false,false,true}}) {
                Replay r(g,b,&p);
                r.walk(false);
                Layout l;
                l.text=g.text;
                int a=0;
                for (int& s : l.order) {
                    s=a;
                    l.size[s]=int(r.buf[s].size());
                    a=r.end[s];
                }
                l.prepare(r.jobs);
                int credit=b.mixed+b.dict-r.mixed.edge-r.mixed.word;
                for (Mode mode : {PLAIN,SEPARATE,SEGMENT,DIRECT}) {
                    Settlement z(l,mode!=PLAIN);
                    z.run(mode);
                    std::cout<<blocks<<','<<c.crc<<','<<p.name<<','<<names[mode]<<','<<c.n
                        <<','<<l.records<<','<<l.copied<<','<<l.before<<','<<l.src_split<<','<<l.dst_split
                        <<','<<z.moves<<','<<z.moved<<','<<z.pieces<<','<<z.payload
                        <<','<<z.skipped_identity<<','<<z.reads<<','<<z.alloc<<','<<z.meta
                        <<','<<z.reads+z.alloc+z.meta<<','<<z.scan<<','<<credit<<'\n';
                }
            }
        }
    }
    return !blocks;
}
