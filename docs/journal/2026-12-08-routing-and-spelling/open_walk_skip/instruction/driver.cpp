// No audit code is linked into the counted translation unit.
#define main offline_oracle_main
#include "../lane_reuse.cpp"
#undef main
#include "kernel.hpp"
#include <memory>
#include <string>

unsigned long long ir_count=0, ir_extra[14];
static_assert(sizeof(Entry)==16);
struct JobCheck {
    U dst, boundary, src, length, steps, land;
};
struct Input {
    const Graph& g;
    vector<U> original;
    vector<Entry> dict;
    vector<B> len, spelling;
    vector<JobCheck> jobs;
    vector<U> ranks;
    vector<B> decoded;
    U bits=1, pub=0;

    Input(const Graph& graph, const Column& col, size_t bytes) : g(graph),
        original(g.m), dict(g.dict.entries.size()), len(dict.size()) {
        while ((1<<bits)<g.m) ++bits;
        assert(bits<=18 && (dict.size()<<bits)<=escape && col.n<(1<<20));
        for (U i=0;i<len.size();++i) {
            auto& w=g.dict.entries[i].bytes;
            if (w.size()<=16) {
                len[i]=U(w.size());
                std::copy(w.begin(),w.end(),dict[i].v);
            } else {
                len[i]=255;
                int off=g.dict.entries[i].off;
                assert(off>=0 && size_t(off)>=spelling.size());
                spelling.resize(off);
                U v[]={U(off),U(w.size())};
                std::memcpy(dict[i].v,v,8);
                spelling.insert(spelling.end(),w.begin(),w.end());
            }
        }
        for (int i=0;i<g.m;++i) original[i]=(U(g.dict.code[i])<<bits)|g.f[i];
        int prev=-1, count=0;
        for (B ch:g.text) {
            if (count==4) {
                decoded.insert(decoded.end(),ch,B(prev));
                count=0; prev=-1;
            } else {
                decoded.push_back(ch);
                count=ch==prev ? count+1:1;
                prev=ch;
            }
        }
        assert(count!=4 && decoded.size()==bytes);
        Base b(g.m);
        Replay(g,b,nullptr).walk(false);
        Policy p{"both",false,false,true};
        Replay ref(g,b,&p);
        ref.walk(false);
        pub=ref.t.pub;
        // Translate each logical coordinate to the reference compact one.
        array<vector<U>,16> holes;
        for (int a=0;a<16;++a) holes[a].resize(ref.buf[a].size()+1);
        for (auto& j:ref.jobs) holes[j.dst][j.off+j.source.size]=j.source.size;
        for (auto& v:holes) std::partial_sum(v.begin(),v.end(),v.begin());
        array<int,16> x=g.anchor;
        array<int,16> pos{};
        for (auto j:ref.jobs) {
            int a=j.dst;
            while (pos[a]<j.off) { pos[a]+=g.len[x[a]]; x[a]=g.f[x[a]]; }
            assert(pos[a]==j.off);
            ranks.push_back(x[a]);
            auto u=j.source;
            jobs.push_back({U(a),U(j.off)-holes[a][j.off],
                (U(u.seg)<<20)|(U(u.off)-holes[u.seg][u.off]),U(u.size),U(u.d),U(u.land)});
            x[a]=u.land;
            pos[a]+=u.size;
        }
    }

    void run(std::string arm,int block,const Column& col) const {
        bool priced=arm=="book" || arm=="live";
        bool skipping=arm=="live" || arm=="tape";
        auto handle=std::make_unique<BlockIR>();
        auto& b=*handle;
        vector<U> edge=original;
        vector<Cert> log(2*g.m);
        vector<B> full(g.text.size()+S), output(decoded.size()+512);
        vector<JobIR> history(jobs.size()+16);
        array<U,16> capacity{};
        for (auto j:jobs) ++capacity[j.dst];
        U offset=0;
        for (int a=0;a<16;++a) {
            b.anchors[a]=g.anchor[a];
            b.seg[a].log=history.data()+offset;
            offset+=capacity[a]+1;
        }
        b.m=g.m; b.bits=bits; b.mask=(1u<<bits)-1;
        b.log=log.data(); b.take=skipping; b.e=edge.data(); b.len=len.data();
        b.dict=dict.data(); b.spelling=spelling.data(); b.full=full.data();
        b.decoded=output.data();
        if (arm=="tape") for (U i=0;i<jobs.size();++i) {
            auto j=jobs[i];
            log[i]={j.src,j.length|(j.steps<<20),j.land|((j.steps>>12)<<18),edge[ranks[i]]};
            edge[ranks[i]]=escape+i;
        }
        ir_count=0;
        std::fill_n(ir_extra,14,0);
        if (priced) prepare_ir(&b);
        auto setup=ir_count;
        if (priced) for (U i=0;i<b.m;++i)
            assert((edge[i]>>29)==U((!g.cut[0][i])+2*(!g.cut[1][i])));
        ir_count=0;
        if (priced) decisions_ir(&b);
        else if (arm=="plain") plain_ir(&b);
        else tape_ir(&b);
        auto walk=ir_count;
        ir_count=0;
        assemble_ir(&b);
        auto assembly=ir_count;
        ir_count=0;
        if (priced) restore_ir(&b);
        auto restore=ir_count;
        if (arm!="tape") assert(edge==original);

        // Independent exact descriptor, raw byte and scalar-decoder audits.
        assert(b.dispatch+b.jump_steps==b.m);
        if (arm=="live") assert(b.offers==pub);
        assert(b.pending!=4 && b.out==decoded.size());
        assert(!std::memcmp(output.data(),decoded.data(),b.out));
        U crc=~0u;
        for (U i=0;i<b.out;++i) {
            crc^=U(output[i])<<24;
            for (U k=0;k<8;++k) crc=(crc<<1)^(crc>>31 ? 0x04c11db7u:0u);
        }
        assert(~crc==col.crc);
        array<U,16> n{};
        U steps=0;
        if (skipping) for (auto j:jobs) {
            auto z=b.seg[j.dst].log[n[j.dst]++];
            assert(z.boundary==j.boundary && z.src==j.src && z.len==j.length);
            steps+=j.steps-1;
        }
        assert(b.jump_steps==steps);
        U at=0;
        auto check=[&](U a,U p,U end) {
            auto& s=b.seg[a];
            assert(p<=end && end<=s.length);
            for (;p<end;++p) {
                B c=p/S<s.length/S ? b.full[s.map[p/S]*S+p%S] : s.tail[p%S];
                assert(at<g.text.size() && g.text[at]==c);
                ++at;
            }
        };
        U a=0;
        for (int i=0;i<16;++i) {
            auto& s=b.seg[a];
            assert(n[a]==s.count);
            U q=0;
            for (U j=0;j<s.count;++j) {
                auto z=s.log[j];
                check(a,q,z.boundary);
                U from=z.src&0xfffff;
                check(z.src>>20,from,from+z.len);
                q=z.boundary;
            }
            check(a,q,s.length);
            a=g.bar[s.end];
            assert(a<16);
        }
        assert(!a && at==g.text.size());
        std::cout<<block<<','<<col.crc<<','<<arm<<','<<b.m<<','<<b.dispatch<<','<<b.offers
                 <<','<<(skipping?jobs.size():0)<<','<<setup<<','<<walk<<','<<assembly<<','<<restore;
        for (auto v:ir_extra) std::cout<<','<<v;
        std::cout<<'\n';
    }
};

int main(int argc, char** argv) {
    if (argc<2) return 2;
    std::cout<<"block,crc,arm,m,dispatch,pub,jobs,setup,walk,assembly,restore";
    for (auto name:{"change","publish","jump","flush","spill","feed","consume"})
        std::cout<<','<<name<<','<<name<<"_calls";
    std::cout<<'\n';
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
            Graph g(c);
            Input data(g,c,checked_bytes(c));
            ++blocks;
            for (auto arm:{"plain","book","live","tape"}) data.run(arm,blocks,c);
        }
    }
    return !blocks;
}
