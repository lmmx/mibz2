// Plain M2 at variable issue width. Keep the storage and CRC model of
// fold_stream.cpp. Each block also has a separate edge-only shadow cache.
#define main lane_reuse_reference_main
#include "lane_reuse.cpp"
#undef main

constexpr int slab=4096;
enum Region { LENS=1, INLINE, LONGS, ACTIVE, FULL, TAIL, MAP };
struct Tape {
    int logical=0, pending=0, tail=0;
    vector<Byte> data;
    vector<int> chunks;
};
struct HistLane {
    int segments=0, visits=0, misses=0, streak=0;
    vector<int> bins{0}; // positive miss runs, terminated at hits and boundaries
    void finish() {
        if (streak) {
            if (int(bins.size())<=streak) bins.resize(streak+1);
            ++bins[streak];
            streak=0;
        }
    }
    void add(bool miss) {
        ++visits;
        misses+=miss;
        if (miss) ++streak;
        else finish();
    }
};
using Bank=array<HistLane,A>;
struct Scale {
    const Graph& g;
    int width;
    Bank& hist;
    Bank& shadow;
    struct Cursor { int a, x; };
    array<Cursor,A> lanes;
    array<int,A> slab_id;
    vector<int> anchor, bar, end;
    vector<Tape> tape;
    FourWay c, edges;
    vector<Byte> seen=vector<Byte>(8*65536);
    int cold=0, next=0, steps=0, controls=0, wm=0, map_m=0, am=0;
    int visit_misses=0, solo_misses=0, longest=0, busy=0;
    array<int,A+1> waves{};
    int chunks=0, tails=0, at=0, slices=0, short16=0, tiny=0;
    int prev=-1, streak=0, decoded=0;
    std::uint32_t crc=~0U;
    array<std::uint32_t,256> lut{};
    Scale(const Graph& graph,int k,Bank& all,Bank& solo,int segments=A)
        : g(graph),width(k),hist(all),shadow(solo),anchor(segments),bar(g.m,-1),
          end(segments,-1),tape(segments) {
        assert(k<=A && k<=segments && segments<=g.m);
        for (int a=0; a<segments; ++a) {
            anchor[a]=(g.mark+a*g.m/segments)%g.m;
            bar[anchor[a]]=a;
            if (segments==A) assert(anchor[a]==g.anchor[a]);
        }
        std::iota(slab_id.begin(),slab_id.end(),0);
        for (unsigned i=0; i<256; ++i) {
            unsigned v=i<<24;
            for (int j=0; j<8; ++j) v=v>>31 ? (v<<1)^0x04c11db7U : v<<1;
            lut[i]=v;
        }
    }
    bool miss(int line) {
        if (!seen[line]) { seen[line]=1; ++cold; }
        return c.miss(line);
    }
    int range(Region reg, int off, int len) {
        if (!len) return 0;
        assert(off>=0 && off+len<=65536*64);
        int m=0;
        for (int i=off/64; i<=(off+len-1)/64; ++i) m+=miss(reg*65536+i);
        return m;
    }
    struct Charge { bool mixed, solo; };
    // Diagnostic only. Observe after issue and before any lane is advanced.
    // A start is a singleton. A first main batch follows a start or stop.
    virtual void observe(int, const Charge*, bool, bool, int) {}
    Charge edge(int x) {
        Charge h{miss(x/16),edges.miss(x/16)};
        c.edge+=h.mixed;
        edges.edge+=h.solo;
        return h;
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
            map_m+=range(MAP,2*chunks,2);
            if (!t.chunks.empty()) map_m+=range(MAP,2*t.chunks.back(),2);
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
        } else if (n>16 && bar[x]<0 && n<=slab-t.pending) {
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
    void step(int i,Charge h) {
        int id=slab_id[i], x=lanes[i].x;
        hist[id].add(h.mixed);
        shadow[id].add(h.solo);
        longest=std::max(longest,hist[id].streak);
        visit_misses+=h.mixed;
        solo_misses+=h.solo;
        write(i,x);
        ++steps;
        lanes[i].x=g.f[x];
    }
    bool hit(int i) {
        auto l=lanes[i];
        edge(l.x);
        ++controls;
        if (bar[l.x]<0) return false;
        hist[slab_id[i]].finish();
        shadow[slab_id[i]].finish();
        flush(i,tape[l.a].pending!=slab);
        end[l.a]=bar[l.x];
        return true;
    }
    bool start(int i) {
        while (next<int(anchor.size())) {
            int a=next++, x=anchor[a];
            lanes[i]={a,x};
            ++hist[slab_id[i]].segments;
            ++shadow[slab_id[i]].segments;
            Charge h=edge(x);
            ++waves[h.mixed];
            observe(1,&h,true,true,i);
            step(i,h);
            if (!hit(i)) return true;
        }
        return false;
    }
    void walk() {
        for (int x : anchor) edge(x);
        int k=0;
        while (k<width && start(k)) ++k;
        bool first=true;
        while (k) {
            bool short_batch=g.m-steps<k, stop=false;
            array<Charge,A> h;
            int issued=0, misses=0;
            for (int i=0; i<k; ++i) {
                int x=lanes[i].x;
                h[i]=edge(x);
                misses+=h[i].mixed;
                ++issued;
                stop|=bar[x]>=0;
                if (short_batch && stop) break;
            }
            assert(!short_batch || stop);
            if (!stop) {
                ++waves[misses];
                observe(k,h.data(),false,first,0);
                first=false;
                if (k==width) busy+=k;
                for (int i=0; i<k; ++i) step(i,h[i]);
                continue;
            }
            first=true;
            controls+=issued; // still charged to both caches
            for (int i=0; i<k;) {
                if (hit(i) && !start(i)) { lanes[i]=lanes[--k]; slab_id[i]=slab_id[k]; continue; }
                ++i;
            }
        }
        for (int x : anchor) edge(x);
        assert(steps==g.m && chunks*slab+tails==int(g.text.size()));
    }
    void consume(const Tape& t, int p, int n) {
        assert(n>0 && p>=0 && p+n<=int(t.data.size()));
        ++slices;
        tiny+=n<=4;
        short16+=n<=16;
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
    void feed(int a, int p, int n) {
        const Tape& t=tape[a];
        int end=p+n, full=int(t.chunks.size())*slab;
        assert(n>=0 && p>=0 && end<=int(t.data.size()));
        while (p<end && p<full) {
            int first=p, base=-1, prior=-2;
            do {
                int i=p/slab;
                int id=t.chunks[i];
                if (base<0) base=id*slab+p%slab;
                else if (id!=prior+1) break;
                map_m+=range(MAP,2*id,2);
                prior=id;
                p=std::min(end,(i+1)*slab);
            } while (p<end && p<full);
            am+=range(FULL,base,p-first);
            consume(t,first,p-first);
        }
        if (p<end) {
            am+=range(TAIL,t.tail+p-full,end-p);
            consume(t,p,end-p);
        }
    }
    void assemble(const Column& col, int expected) {
        int a=0;
        for (int z=0; z<int(anchor.size()); ++z) {
            feed(a,0,int(tape[a].data.size()));
            a=end[a];
        }
        assert(a==0 && at==col.n && streak!=4 && ~crc==col.crc && decoded==expected);
    }
    void report(int b,const Column& col) const {
        std::cout<<b<<','<<col.crc<<','<<width<<','<<col.n<<','<<g.m<<','<<decoded
                 <<','<<controls<<','<<chunks<<','<<tails<<','<<slices<<','<<tiny<<','<<short16
                 <<','<<(g.m+15)/16<<','<<edges.edge<<','<<solo_misses
                 <<','<<c.edge<<','<<visit_misses<<','<<c.word<<','<<wm<<','<<am<<','<<map_m
                 <<','<<cold<<','<<c.edge+c.word+wm+am+map_m<<','<<longest<<','<<busy;
        for (int h : waves) std::cout<<','<<h;
        std::cout<<'\n';
    }
};

#ifndef SCALE_LIBRARY
int main(int argc,char** argv) {
    if (argc<3) return 2;
    std::ofstream out(argv[1]);
    out<<"k,lane,cache,segments,visits,misses,runs_by_length_from_one\n";
    std::cout<<"block,crc,k,n,m,decoded,control,chunks,tails,slices,tiny,short16,cold,solo,solo_visit,"
               "edge,visit,dict,write,assemble,map,all_cold,total,longest,busy";
    for (int i=0; i<=A; ++i) std::cout<<",h"<<i;
    std::cout<<'\n';
    array<Bank,A+1> hist, shadow;
    int blocks=0;
    for (int i=2; i<argc; ++i) {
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
            ++blocks;
            for (int k=1; k<=A; k*=2) {
                Scale t(g,k,hist[k],shadow[k]);
                t.walk();
                t.assemble(c,expected);
                t.report(blocks,c);
            }
        }
    }
    for (int k=1; k<=A; k*=2) for (int id=0; id<k; ++id)
        for (auto p : {&hist[k][id],&shadow[k][id]}) {
            assert(!p->streak);
            out<<k<<','<<id<<','<<(p==&hist[k][id]?"mixed":"solo")<<','<<p->segments
               <<','<<p->visits<<','<<p->misses<<',';
            for (int j=1; j<int(p->bins.size()); ++j) out<<(j>1?" ":"")<<p->bins[j];
            out<<'\n';
        }
    return !blocks || !out;
}
#endif
