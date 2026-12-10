// A second, weighted interval exchange on adjacent-rank gaps.
// Only the audit follows successors. Graph supplies the checked wiring output.
#define main lane_reuse_reference_main
#include "lane_reuse.cpp"
#undef main

#include "gap_contract.hpp"
extern "C" { unsigned long long ir_count=0; }
struct Answer { int land=0, steps=0, bytes=0; };
struct Catalogue {
    int arcs=0, strips=0, fragments=0, internal=0, joins=0, singles=0;
    int stores=0, batches=0, paths=0, mass=0, mass_bytes=0, maximum=0;
    int long8=0, mass8=0, long16=0, mass16=0, long64=0, mass64=0;
    array<int,4> cap{};
    vector<Answer> result; // direct-address audit sink, excluded from 'stores'

    explicit Catalogue(const Graph& g) : result(g.m) {
        int m=g.m;
        vector<Byte> good(m), inside(m);
        for (int x=0; x+1<m; ++x) {
            if (g.dict.code[x]!=g.dict.code[x+1] || g.f[x]+1!=g.f[x+1]) continue;
            good[x]=inside[g.f[x]]=1;
            ++arcs;
            strips+=!x || !good[x-1];
        }
        for (int x=0; x<m; ++x) {
            inside[x]=inside[x] && good[x] && g.bar[x]<0 && g.bar[x+1]<0;
            internal+=inside[x];
        }

        // Right endpoints x (source), y (target), inclusive. The same
        // fragment is visible at both ends if both are internal.
        vector<Port> out(m), in(m);
        auto put=[&](int x,int y,int w,int d,int n) {
            assert(x>=w-1 && y>=w-1 && w>0 && x!=y);
            if (inside[x]) { out[x]={y,w,d,n}; ++stores; }
            if (inside[y]) { in[y]={x,w,d,n}; ++stores; }
            if (inside[x] || inside[y]) return;
            if (d==1) { singles+=w; return; }
            ++batches;
            paths+=w; mass+=w*d; mass_bytes+=w*n;
            maximum=std::max(maximum,d);
            if (d>=8)  { long8+=w;  mass8+=w*d; }
            if (d>=16) { long16+=w; mass16+=w*d; }
            if (d>=64) { long64+=w; mass64+=w*d; }
            for (int i=0; i<w; ++i) {
                assert(!result[x-i].steps);
                result[x-i]={y-i,d,n};
            }
        };

        // Consecutive good gaps already have constant slope +1 and code.
        // Split only where membership changes on one of the two sides.
        for (int x=0; x<m; ) {
            if (!good[x]) { ++x; continue; }
            int y=g.f[x], w=1;
            while (x+w<m && good[x+w] && inside[x+w]==inside[x] &&
                   inside[y+w]==inside[y]) ++w;
            if (inside[x] || inside[y]) ++fragments;
            put(x+w-1,y+w-1,w,1,int(g.dict.entries[g.dict.code[x]].bytes.size()));
            x+=w;
        }
        // Re-check the independently compiled inner loop from the same
        // input. Its Ir excludes even the preparation of the elimination order.
        vector<int> order;
        for (int z=m-1; z>=0; --z) if (inside[z]) order.push_back(z);
        vector<Port> in2=in, out2=out;
        vector<Batch> sink(internal);
        ir_count=0;
        int completed=contract(inside.data(),order.data(),internal,in2.data(),out2.data(),sink.data());
        int removed=0;
        for (int z=m-1; z>=0; ) {
            if (!inside[z]) { --z; continue; }
            Port a=in[z], b=out[z];
            int w=std::min(a.width,b.width);
            assert(w>0 && w<=z+1 && inside[z-w+1]);
            assert((!inside[a.far] || a.far<=z-w) && (!inside[b.far] || b.far<=z-w));
            if (a.width>w) put(a.far-w,z-w,a.width-w,a.steps,a.bytes);
            if (b.width>w) put(z-w,b.far-w,b.width-w,b.steps,b.bytes);
            put(a.far,b.far,w,a.steps+b.steps,a.bytes+b.bytes);
            removed+=w;
            ++joins;
            z-=w;
        }
        assert(completed==batches);
        auto check=result;
        for (int j=0; j<completed; ++j) {
            auto b=sink[j];
            assert(b.width>0 && b.x>=b.width-1 && b.x<m && b.steps>1);
            for (int i=0; i<b.width; ++i) {
                auto& a=check[b.x-i];
                assert(a.land==b.y-i && a.steps==b.steps && a.bytes==b.bytes);
                a.steps=0;
            }
        }
        for (auto a:check) assert(!a.steps);
        assert(removed==internal && mass+singles==arcs && paths+singles==arcs-internal);
    }

    // Reference in the style of paired_jump.py, using wired code equality.
    // Check both lanes, the last word, both landings and each byte interval.
    void audit(const Graph& g) {
        int m=g.m;
        vector<int> prev(m,-1), depth(m);
        for (int i=0; i<m; ++i) prev[g.f[i]]=i;
        auto step=[&](int i) {
            return i+1<m && g.f[i+1]==g.f[i]+1 && g.dict.code[i+1]==g.dict.code[i];
        };
        auto stop=[&](int i) { return g.bar[i]>=0 || g.bar[i+1]>=0; };
        int checked=0, count=0;
        for (int i=0; i<m; ++i) {
            auto a=result[i];
            if (!step(i) || (!stop(i) && step(prev[i]))) { assert(!a.steps); continue; }
            int u=i,v=i+1,n=0,d=0;
            do {
                assert(v==u+1 && g.len[u]==g.len[v]);
                assert(g.pos[u]==g.pos[i]+n && g.pos[v]==g.pos[i+1]+n);
                if (d) { assert(!depth[u] && a.steps>1); depth[u]=a.steps; }
                n+=g.len[u];
                u=g.f[u]; v=g.f[v];
                ++d;
            } while (!stop(u) && step(u));
            assert(v==u+1 && g.pos[i]+n<=int(g.text.size()) && g.pos[i+1]+n<=int(g.text.size()));
            assert(!std::memcmp(g.text.data()+g.pos[i],g.text.data()+g.pos[i+1],n));
            checked+=d;
            if (d==1) { assert(!a.steps); continue; }
            ++count;
            assert(a.steps==d && a.land==u && a.bytes==n);
        }
        assert(checked==arcs && count==paths);
        // A paid dispatch cannot be saved. Within consecutive eligible gaps
        // an ordinary donor can support at most its two rank neighbours.
        int idx=0;
        for (int threshold : {2,8,16,64}) {
            int run=0;
            for (int d:depth) {
                if (d>=threshold) ++run;
                else { cap[idx]+=2*(run+1)/3; run=0; }
            }
            assert(!run);
            ++idx;
        }
    }

    void print(int block,const Column& c,const Graph& g) const {
        std::cout<<block<<','<<c.crc<<','<<c.n<<','<<g.m<<','<<g.dict.bands
                 <<','<<arcs<<','<<strips<<','<<internal<<','<<fragments<<','<<joins
                 <<','<<stores<<','<<singles<<','<<batches<<','<<paths<<','<<mass<<','<<mass_bytes
                 <<','<<long8<<','<<mass8<<','<<long16<<','<<mass16<<','<<long64<<','<<mass64
                 <<','<<maximum<<','<<cap[0]<<','<<cap[1]<<','<<cap[2]<<','<<cap[3]<<','<<ir_count<<'\n';
    }
};

int main(int argc,char** argv) {
    std::cout<<"block,crc,n,m,bands,arcs,strips,internal,fragments,joins,stores,singles,batches,"
               "paths,mass,mass_bytes,long8,mass8,long16,mass16,long64,mass64,maximum,cap2,cap8,cap16,cap64,join_ir\n";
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
            Catalogue t(g);
            t.audit(g);
            t.print(blocks,c,g);
        }
    }
    return !blocks;
}
