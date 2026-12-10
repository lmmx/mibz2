// M2-style redirection using completed-source decisions from lane_reuse.cpp.
// Trusted, primitive large blocks only. No Rust code or timing changes.
#define main lane_reuse_reference_main
#include "lane_reuse.cpp"
#undef main

// Optional sensitivity. Rotate metadata array bases in the set mapping.
#ifndef META_SHIFT
#define META_SHIFT 0
#endif
static_assert(META_SHIFT>=0 && META_SHIFT<1024);
constexpr int slab=4096;
enum Region { LENS=1, INLINE, LONGS, ACTIVE, FULL, TAIL, MAP, JOB, FLAGS, OFFERS };
struct Pointer { int boundary, source, length; };
static_assert(sizeof(Pointer)==12);

struct Tape {
    int logical=0, pending=0, tail=0;
    vector<Byte> data; // reference bytes; model maps full chunks to append order
    vector<int> chunks;
    vector<Pointer> jobs;
};
struct Seen { int s=-1, logical=0, physical=0, steps=0; };
struct Cursor {
    int a=-1, x=-1;
    array<Seen,2> open;
};
struct Stream {
    const Replay& r;
    const Graph& g;
    int dict_shift=0, storage_shift=0;
    int indexed; // 0 free, 1 full directory, 2 only the two cut bits per rank, 3 in-band with neighbour reads, 4 in-band with cut bits packed at wiring (Claude 13:11)
    array<vector<int>,2> pidx;
    array<int,K> slab_id{0,1,2,3};
    FourWay c;
    array<Tape,A> tape;
    array<Cursor,K> lanes;
    array<vector<int>,2> slot;
    array<vector<Seen>,2> ready;
    int qcount=0, tick=0, logical_steps=0, next=0, jobs=0, probes=0, pubs=0;
    int controls=0, wm=0, map_m=0, jm=0, md=0, descriptors=0, am=0;
    int chunks=0, tails=0, at=0, slices=0, short16=0, tiny=0, donors=0;
    int prev=-1, streak=0, decoded=0;
    std::uint32_t crc=~0U;
    array<std::uint32_t,256> lut{};
    Stream(const Replay& trace, int pay) : r(trace), g(r.g), indexed(pay) {
        for (unsigned i=0; i<256; ++i) {
            unsigned v=i<<24;
            for (int j=0; j<8; ++j) v=v>>31 ? (v<<1)^0x04c11db7U : v<<1;
            lut[i]=v;
        }
        if (r.policy) for (int j : {0,1}) {
            slot[j].assign(g.m,-1);
            ready[j].resize(g.m);
            for (int x=0; x<g.m; ++x) if (g.probe[j][x]) slot[j][x]=qcount++;
            pidx[j].assign(g.m,-1);
        }
    }
    int range(Region reg, int off, int len) {
        if (!len) return 0;
        assert(off>=0 && off+len<=65536*64);
        int m=0;
        for (int i=off/64; i<=(off+len-1)/64; ++i) {
            int shift=reg<=LONGS ? dict_shift : reg<=MAP ? storage_shift :
                      (reg==FLAGS || reg==OFFERS) ? META_SHIFT : 0;
            m+=c.miss(reg*65536+(i+shift)%65536);
        }
        return m;
    }
    void job_record(int a, int i) {
        // Each segment has its own log, independently aligned, spaced 128 KiB
        // apart for the set mapping. Only occupied entries are accessed.
        assert((i+1)*12<=131072);
        jm+=range(JOB,a*131072+i*12,12);
    }
    void edge(int x, bool control) {
        c.edge+=c.miss(x/16);
        controls+=control;
    }
    void flush(int i, bool tail) {
        int a=lanes[i].a;
        auto& t=tape[a];
        int n=t.pending;
        if (!n) return;
        assert(tail || n==slab);
        int base=tail ? tails : chunks*slab;
        for (int p=0; p<n; p+=64) {
            wm+=range(ACTIVE,slab_id[i]*slab+p,1);
            wm+=range(tail ? TAIL : FULL,base+p,std::min(n-p,64));
        }
        if (tail) {
            t.tail=base;
            tails+=n;
        } else {
            assert(t.chunks.size()<256);
            if (r.policy) map_m+=range(MAP,a*512+2*int(t.chunks.size()),2);
            else { // M2 appends a sentinel, then links the previous full chunk.
                map_m+=range(MAP,2*chunks,2);
                if (!t.chunks.empty()) map_m+=range(MAP,2*t.chunks.back(),2);
            }
            t.chunks.push_back(chunks++);
        }
        t.pending=0;
    }
    void write(int i, int x) {
        auto& t=tape[lanes[i].a];
        int h=g.dict.code[x];
        auto& entry=g.dict.entries[h];
        auto& w=entry.bytes;
        c.word+=range(LENS,h,1);
        c.word+=range(INLINE,16*h,16);
        if (entry.off>=0) c.word+=range(LONGS,entry.off,int(w.size()));
        int n=int(w.size());
        t.data.insert(t.data.end(),w.begin(),w.end());
        t.logical+=n;
        if (n<=16 && t.pending<=slab-16) {
            wm+=range(ACTIVE,slab_id[i]*slab+t.pending,16);
            t.pending+=n;
        } else if (n>16 && g.bar[x]<0 && n<=slab-t.pending) {
            wm+=range(ACTIVE,slab_id[i]*slab+t.pending,n);
            t.pending+=n;
        } else while (n) {
            int take=std::min(n,slab-t.pending);
            wm+=range(ACTIVE,slab_id[i]*slab+t.pending,take);
            n-=take;
            t.pending+=take;
            if (t.pending==slab) flush(i,false);
        }
    }
    void step(int i) {
        auto& lane=lanes[i];
        int a=lane.a,x=lane.x;
        auto& t=tape[a];
        assert(r.read_at[x]==tick);
        ++tick;
        const Job* job=jobs<int(r.jobs.size()) ? &r.jobs[jobs] : nullptr;
        bool jump=job && job->dst==a && job->off==t.logical;
        int compact=-1;
        if (r.policy) {
            // A 64-rank directory line holds four static masks, two ready
            // masks and two bases. Slot lookup is base + prefix popcount.
            if (indexed==1) md+=range(FLAGS,x,1);
            if (indexed==2) md+=range(FLAGS,x/4,1);
            // In-band: the good-step test reads the neighbours' packed edge entries (successor and code);
            // only a neighbour on another edge line costs a line touch. The probe is the tag bit of the
            // entry this dispatch already read, so it costs nothing.
            if (indexed==3) for (int d : {-1,1}) { int y=x+d; if (y>=0 && y<g.m && y/16!=x/16) md+=c.miss(y/16); }
            for (int j : {0,1}) {
                auto& u=lane.open[j];
                if (g.cut[j][x]) {
                    if (u.steps>=2) {
                        int key=u.s+dir(j), id=slot[j][key];
                        assert(id>=0 && ready[j][key].s<0);
                        if (indexed==1) {
                            md+=range(FLAGS,key,1);
                            descriptors+=range(OFFERS,16*id,16);
                        }
                        if (indexed==3 || indexed==4) { // tag store into the key's own edge entry, record appended to a log
                            md+=c.miss(key/16);
                            descriptors+=range(OFFERS,16*pubs,16);
                            pidx[j][key]=pubs;
                        }
                        ready[j][key]=u;
                        ++pubs;
                    }
                    u=Seen{};
                }
                if (slot[j][x]<0) continue;
                ++probes;
                const Seen& v=ready[j][x];
                if (v.s<0) continue;
                if (indexed==1) descriptors+=range(OFFERS,16*slot[j][x],16);
                if (indexed==3 || indexed==4) descriptors+=range(OFFERS,16*pidx[j][x],16);
                if (jump && job->source.seg==owner[v.s] && job->source.off==v.logical) {
                    assert(v.steps==job->source.d);
                    compact=v.physical;
                }
            }
        }
        if (jump) {
            auto u=job->source;
            assert(compact>=0 && compact+u.size<=int(tape[u.seg].data.size()));
            assert(compact<(1<<20));
            job_record(a,int(t.jobs.size()));
            t.jobs.push_back({int(t.data.size()),(u.seg<<20)|compact,u.size});
            t.logical+=u.size;
            ++jobs;
            logical_steps+=u.d;
            lane.x=u.land;
            lane.open={};
        } else {
            owner[x]=a; // observer only, for matching the issued tape
            write(i,x);
            ++logical_steps;
            lane.x=g.f[x];
            if (r.policy) for (int j : {0,1}) {
                auto& u=lane.open[j];
                if (g.cut[j][x]) u={lane.x,t.logical,int(t.data.size()),0};
                else if (u.s>=0) ++u.steps;
            }
        }
    }
    vector<int> owner=vector<int>(g.m,-1);
    bool hit(int i) {
        auto& l=lanes[i];
        edge(l.x,true);
        if (g.bar[l.x]<0) return false;
        flush(i,tape[l.a].pending!=slab);
        assert(r.end[l.a]==g.bar[l.x] && tape[l.a].logical==int(r.buf[l.a].size()));
        return true;
    }
    bool start(int i) {
        while (next<A) {
            int a=next++,x=g.anchor[a];
            lanes[i]={a,x,{}};
            for (auto& u : lanes[i].open) u.s=x;
            edge(x,false);
            step(i);
            if (!hit(i)) return true;
        }
        return false;
    }
    void walk() {
        for (int x : g.anchor) edge(x,false); // tag writes
        int k=0;
        while (k<K && start(k)) ++k;
        while (k) {
            bool short_batch=g.m-logical_steps<k;
            bool stop=false;
            for (int i=0; i<k; ++i) {
                int x=lanes[i].x;
                edge(x,false);
                stop|=g.bar[x]>=0;
                if (short_batch && stop) { controls+=i+1; break; }
            }
            assert(!short_batch || stop);
            if (!stop) {
                // All K edges already issued. Decisions may save only later
                // demands, even for an offer published earlier this batch.
                for (int i=0; i<k; ++i) step(i);
                continue;
            }
            if (!short_batch) controls+=k;
            for (int i=0; i<k;) {
                if (hit(i) && !start(i)) { lanes[i]=lanes[--k]; slab_id[i]=slab_id[k]; continue; }
                ++i;
            }
        }
        for (int x : g.anchor) edge(x,false);
        assert(controls<=144 && logical_steps==g.m && tick==r.cache.clock);
        assert(jobs==r.t.jumps && probes==r.t.probes && pubs==r.t.pub);
        assert(chunks*slab+tails+r.t.bytes==int(g.text.size()));
    }
    void consume(const Tape& t, int p, int n, bool donor) {
        assert(n>0 && p>=0 && p+n<=int(t.data.size()));
        ++slices;
        tiny+=n<=4;
        short16+=n<=16;
        donors+=donor;
        for (int i=p; i<p+n; ++i) {
            int ch=t.data[i], literal=ch, copies=1;
            assert(at<int(g.text.size()) && ch==g.text[at]);
            ++at;
            if (streak==4) {
                copies=ch;
                literal=prev;
                prev=-1;
                streak=0;
            } else {
                streak=prev==ch ? streak+1 : 1;
                prev=ch;
            }
            decoded+=copies;
            while (copies-->0) crc=(crc<<8)^lut[(crc>>24)^literal];
        }
    }
    void feed(int a, int p, int n, bool donor) {
        const Tape& t=tape[a];
        int end=p+n, full=int(t.chunks.size())*slab;
        assert(n>=0 && p>=0 && end<=int(t.data.size()));
        while (p<end && p<full) {
            int first=p, base=-1, prior=-2;
            do {
                int i=p/slab;
                int id=t.chunks[i];
                if (r.policy) map_m+=range(MAP,a*512+2*i,2);
                if (base<0) base=id*slab+p%slab;
                else if (id!=prior+1) break;
                if (!r.policy) map_m+=range(MAP,2*id,2);
                prior=id;
                p=std::min(end,(i+1)*slab);
            } while (p<end && p<full);
            am+=range(FULL,base,p-first);
            consume(t,first,p-first,donor);
        }
        if (p<end) {
            am+=range(TAIL,t.tail+p-full,end-p);
            consume(t,p,end-p,donor);
        }
    }
    void assemble(const Column& col, int expected) {
        int a=0;
        for (int z=0; z<A; ++z) {
            const Tape& t=tape[a];
            int q=0;
            for (int i=0; i<int(t.jobs.size()); ++i) {
                job_record(a,i);
                auto j=t.jobs[i];
                feed(a,q,j.boundary-q,false);
                feed(j.source>>20,j.source&((1<<20)-1),j.length,true);
                q=j.boundary;
            }
            feed(a,q,int(t.data.size())-q,false);
            a=r.end[a];
        }
        assert(a==0 && at==col.n && streak!=4 && ~crc==col.crc && decoded==expected);
    }
    void report(int b, const Column& col) const {
        std::cout<<b<<','<<col.crc<<','<<(r.policy?r.policy->name:"plain")
                 <<','<<indexed<<','<<col.n<<','<<g.m<<','<<decoded<<','<<tick<<','<<controls
                 <<','<<r.t.bytes<<','<<jobs<<','<<pubs<<','<<probes<<','<<qcount
                 <<','<<chunks<<','<<tails<<','<<slices<<','<<donors<<','<<tiny<<','<<short16
                 <<','<<c.edge<<','<<c.word<<','<<wm<<','<<am<<','<<map_m<<','<<jm
                 <<','<<md<<','<<descriptors
                 <<','<<c.edge+c.word+wm+am+map_m+jm+md+descriptors<<'\n';
    }
};

int main(int argc, char** argv) {
    if (argc<2) return 2;
    bool layout=std::strcmp(argv[1],"--layout")==0;
    if (layout) std::cout<<"block,crc,dict_shift,storage_shift,edge,dict,storage,total\n";
    else std::cout<<"block,crc,arm,indexed,n,m,decoded,dispatch,control,bytes,jobs,pub,probes,slots,"
               "chunks,tails,slices,donors,tiny,short16,edge,dict,write,assemble,map,log,flags,offers,total\n";
    int blocks=0;
    for (int i=1+layout; i<argc; ++i) {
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
            int expected=int(checked_bytes(c));
            Graph g(c);
            Base b(g.m);
            ++blocks;
            if (layout) {
                Replay r(g,b,nullptr);
                r.walk(false);
                for (int d : {0,341,683}) for (int s : {0,341,683}) {
                    Stream t(r,0);
                    t.dict_shift=d;
                    t.storage_shift=s;
                    t.walk();
                    t.assemble(c,expected);
                    int storage=t.wm+t.am+t.map_m;
                    std::cout<<blocks<<','<<c.crc<<','<<d<<','<<s<<','<<t.c.edge<<','
                             <<t.c.word<<','<<storage<<','<<t.c.edge+t.c.word+storage<<'\n';
                }
                continue;
            }
            auto run=[&](const Policy* p) {
                Replay r(g,b,p);
                r.walk(false);
                for (int pay : {0,1,2,3,4}) {
                    if (pay && !p) break;
                    Stream t(r,pay);
                    t.walk();
                    t.assemble(c,expected);
                    t.report(blocks,c);
                }
            };
            run(nullptr);
            for (Policy p : {Policy{"both_aged",false,true,true},Policy{"both",false,false,true}})
                run(&p);
        }
    }
    return !blocks;
}
