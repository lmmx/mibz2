// Input spans are captured in the audited dictionary's original emission order.
// The matched kernels consume the same flat occurrence queue. Preparation and
// verification below are isolated from the instruction counts.
#define main lane_oracle_main
#include "lane_reuse.cpp"
#undef main

using U=std::uint32_t;
using W=std::uint64_t;
struct Span { U x, count, pack, len; }; // len=0 identifies a single deferred ruler
struct Mark { U x, len; };
extern "C" { W plain_ir=0, fused_ir=0; }

__attribute__((noinline)) void wire_plain(const Span* spans,int count,const U* __restrict__ queue,U* __restrict__ edges) {
    asm volatile("# count_plain_wire");
    for (int b=0;b<count;++b) {
        auto s=spans[b];
        U* dst=edges+s.x;
        for (size_t i=0;i<s.count;++i) dst[i]=s.pack|queue[i];
        queue+=s.count;
    }
}

static inline W fold_to_stop(U y,U size,const W* summaries) {
    W cursor=(W(size)<<32)+y;
    for (W step=summaries[y];step;step=summaries[U(cursor)]) cursor+=step;
    return cursor;
}

__attribute__((noinline)) void wire_fused(const Span* spans,int count,const U* __restrict__ queue,U* __restrict__ edges,
                                            W* __restrict__ summaries,const Mark* marks,U mask,W* result) {
    asm volatile("# count_fused_wire");
    for (int b=0;b<count;++b) {
        auto s=spans[b];
        if (!s.len) { // split at this ruler during preparation
            edges[s.x]=s.pack|*queue++;
            continue;
        }
        U* dst=edges+s.x;
        W* saved=summaries+s.x;
        for (size_t i=0;i<s.count;++i) {
            U y=queue[i];
            dst[i]=s.pack|y;
            W cursor=fold_to_stop(y,s.len,summaries);
            saved[i]=cursor-(size_t(s.x)+i);
        }
        queue+=s.count;
    }
    for (int i=0;i<64;++i) {
        U x=marks[i].x;
        result[i]=fold_to_stop(edges[x]&mask,marks[i].len,summaries);
    }
}

#include "scatter.hpp"
#include "traffic.hpp"

struct Totals { Traffic traffic; W blocks=0,m=0,bands=0,pieces=0,drops=0,wrong=0,blocked=0,plain=0,plain_split=0,fused=0,forward=0,reverse=0; };

#include <chrono>
// Matched control for the placement timing (Seat A): stock-order wiring, then ONE lane walking
// from the primary and writing each word sequentially (16-byte overcopy into a padded buffer).
// One lane is harsher on the control than Open's four lanes with a stitch.
__attribute__((noinline)) U walk_one(const U* edges,const Word* words,U bits,U mark,Byte* out) {
    U mask=(1U<<bits)-1, x=mark, pos=0;
    do {
        U e=edges[x];
        auto w=words[e>>bits];
        for (U j=0;j<w.size;j+=16) std::memcpy(out+pos+j,w.data+j,16);
        pos+=w.size;
        x=e&mask;
    } while (x!=mark);
    return pos;
}
// Four lanes from anchors mark + i*m/4 (rows), each walking to the next anchor into its own
// buffer, then a sequential stitch into the output: the shape of Open's walk and assembly.
__attribute__((noinline)) void walk_four(const U* edges,const Word* words,U bits,const U* anchor,
                                         const int8_t* which,Byte* const* lane,U* len,Byte* out) {
    U mask=(1U<<bits)-1, x[4], pos[4]={0,0,0,0}; int nxt[4]; bool live[4];
    for (int i=0;i<4;++i) { x[i]=anchor[i]; live[i]=true; }
    int active=4;
    while (active) {
        for (int i=0;i<4;++i) if (live[i]) {
            U e=edges[x[i]];
            auto w=words[e>>bits];
            for (U j=0;j<w.size;j+=16) std::memcpy(lane[i]+pos[i]+j,w.data+j,16);
            pos[i]+=w.size;
            x[i]=e&mask;
            if (which[x[i]]>=0) { nxt[i]=which[x[i]]; live[i]=false; --active; }
        }
    }
    U at=0; int i=0;                         // anchor 0 is the primary: stitch in cycle order
    for (int s=0;s<4;++s) { std::memcpy(out+at,lane[i],pos[i]); len[i]=pos[i]; at+=pos[i]; i=nxt[i]; }
}
static double T_walk4=0;
template<class F> static double best_ns(int reps,F f){double t=1e30;for(int r=0;r<reps;++r){auto a=std::chrono::steady_clock::now();f();auto z=std::chrono::steady_clock::now();t=std::min(t,std::chrono::duration<double,std::nano>(z-a).count());}return t;}
static double T_control=0,T_place=0,T_wire=0,T_walk=0,T_fwd=0,T_rev=0;
static void run(const Graph& g,Totals& t) {
    U bits=1;
    while ((1U<<bits)<U(g.m)) ++bits;
    U mask=(1U<<bits)-1;
    vector<Mark> marks;
    vector<int> rk(g.m,-1),when(g.m,-1);
    for (int i=0;i<64;++i) {
        int x=(g.mark+i*g.m/64)%g.m;
        rk[x]=i;
        marks.push_back({U(x),U(g.dict.entries[g.dict.code[x]].bytes.size())});
    }
    vector<Span> stock,split;
    vector<U> queue;
    int previous=-1;
    for (auto [start,width,h]:g.dict.spans) {
        U size=g.dict.entries[h].bytes.size(),pack=U(h)<<bits;
        assert((pack>>bits)==U(h));
        stock.push_back({U(start),U(width),pack,size});
        int first=start;
        for (int x=start;x<start+width;++x) {
            assert(g.dict.code[x]==h && when[x]<0);
            when[x]=queue.size();
            queue.push_back(g.f[x]);
            t.drops+=x<previous;
            previous=x;
            if (rk[x]<0) continue;
            if (first<x) split.push_back({U(first),U(x-first),pack,size});
            split.push_back({U(x),1,pack,0});
            first=x+1;
        }
        if (first<start+width) split.push_back({U(first),U(start+width-first),pack,size});
    }
    vector<int> natural(g.m);
    W wrong=0;
    for (int x=0;x<g.m;++x) if (rk[x]<0) {
        int y=g.f[x];
        while (rk[y]<0 && y<x) {
            wrong+=when[y]>when[x];
            y=natural[y];
        }
        natural[x]=y;
    }
    t.wrong+=wrong; t.blocked+=wrong!=0;
    vector<U> edges(g.m),base(g.m);
    plain_ir=0;
    wire_plain(stock.data(),stock.size(),queue.data(),base.data());
    t.plain+=plain_ir;
    plain_ir=0;
    wire_plain(split.data(),split.size(),queue.data(),edges.data());
    t.plain_split+=plain_ir;
    assert(edges==base);
    vector<W> H(g.m,0),result(64);
    fused_ir=0;
    wire_fused(split.data(),split.size(),queue.data(),edges.data(),H.data(),marks.data(),mask,result.data());
    t.fused+=fused_ir;
    assert(edges==base);
    for (int x=0;x<g.m;++x) assert(edges[x]==((U(g.dict.code[x])<<bits)|U(g.f[x])));
    int a=0,position=0;
    for (int i=0;i<64;++i) {
        assert(g.pos[marks[a].x]==position);
        W cursor=result[a];
        position+=int(cursor>>32);
        a=rk.at(U(cursor));
        assert(a>=0 && (a==0)==(i==63));
    }
    assert(position==int(g.text.size()));
    vector<Span> single;
    for (auto s:stock) {
        U q=g.mark,end=s.x+s.count;
        if (q<s.x || q>=end) single.push_back(s);
        else {
            if (q>s.x) single.push_back({s.x,q-s.x,s.pack,s.len});
            single.push_back({q,1,s.pack,0});
            if (q+1<end) single.push_back({q+1,end-q-1,s.pack,s.len});
        }
    }
    trace(g,single,queue,t.traffic);
    vector<Word> words;
    for (auto& e:g.dict.entries) words.push_back({e.bytes.data(),U(e.bytes.size())});
    // This table persists across all blocks. The vectors' new suffix is value-initialized.
    static vector<W> positions;
    if (positions.size()<size_t(g.m)) positions.resize(g.m);
    vector<Byte> output(g.text.size(),0xa5);
    forward_ir=reverse_ir=0;
    forward(single.data(),single.size(),queue.data(),positions.data());
    reverse_place(single.data(),single.size(),words.data(),bits,g.mark,g.text.size(),
                  positions.data(),output.data());
    t.forward+=forward_ir; t.reverse+=reverse_ir;
    assert(output==g.text);
    {
        vector<U> e2(g.m); vector<Byte> o2(g.text.size()+64);
        double tw=best_ns(5,[&]{wire_plain(stock.data(),stock.size(),queue.data(),e2.data());});
        U got=0; double tk=best_ns(5,[&]{got=walk_one(e2.data(),words.data(),bits,g.mark,o2.data());});
        assert(got==g.text.size() && std::equal(g.text.begin(),g.text.end(),o2.begin()));
        {
            U anc[4]; vector<int8_t> which(g.m,-1);
            for (int i=0;i<4;++i) { anc[i]=(g.mark+i*(long long)g.m/4)%g.m; which[anc[i]]=i; }
            vector<vector<Byte>> lb(4,vector<Byte>(g.text.size()+64)); Byte* lp[4]; for(int i=0;i<4;++i) lp[i]=lb[i].data();
            U ln[4]; vector<Byte> o4(g.text.size()+64);
            double t4=best_ns(5,[&]{walk_four(e2.data(),words.data(),bits,anc,which.data(),lp,ln,o4.data());});
            assert(std::equal(g.text.begin(),g.text.end(),o4.begin()));
            T_walk4+=t4;
        }
        double tf=best_ns(5,[&]{forward(single.data(),single.size(),queue.data(),positions.data());});
        double tr=best_ns(5,[&]{forward(single.data(),single.size(),queue.data(),positions.data());
                                reverse_place(single.data(),single.size(),words.data(),bits,g.mark,g.text.size(),positions.data(),output.data());});
        assert(output==g.text);
        T_wire+=tw; T_walk+=tk; T_fwd+=tf; T_rev+=tr-tf; T_control+=tw+tk; T_place+=tr;
    }
    for (int x=0;x<g.m;++x) assert(positions[x]==(x==g.mark ? g.text.size() : size_t(g.pos[x])));
    ++t.blocks; t.m+=g.m;t.bands+=stock.size();t.pieces+=split.size();
}

int main(int argc,char** argv) {
    Totals t;
    for (int f=1;f<argc;++f) {
        std::ifstream file(argv[f],std::ios::binary);
        if (!file) return 2;
        vector<Byte> bytes((std::istreambuf_iterator<char>(file)),{});
        Reader in{bytes,0}; W magic=0;
        while (in.bit+48<bytes.size()*8) {
            magic=((magic<<1)|in.read(1))&0xffffffffffffULL;
            if (magic!=0x314159265359ULL) continue;
            Column c;
            try {c=unpack(in);} catch(Incomplete&) {break;}
            magic=0;
            if (c.n>=65536) { checked_bytes(c); run(Graph(c),t); }
        }
    }
    std::cout<<"blocks,rows,bands,split_spans,backwards_starts,unready_dependencies,blocks_with_unready,plain_ir,plain_split_ir,fused_ir,place_forward_ir,place_reverse_ir,forward_h_fills,flat_queue_fills,reverse_h_fills,scatter_output_fills,output_only_fills,output_compulsory\n"
             <<t.blocks<<','<<t.m<<','<<t.bands<<','<<t.pieces<<','<<t.drops<<','<<t.wrong<<','
             <<t.blocked<<','<<t.plain<<','<<t.plain_split<<','<<t.fused<<','<<t.forward<<','<<t.reverse<<','
             <<t.traffic.forward_h<<','<<t.traffic.forward_q<<','<<t.traffic.reverse_h<<','
             <<t.traffic.reverse_out<<','<<t.traffic.out_alone<<','<<t.traffic.compulsory<<'\n';
    std::cerr<<"ms wire "<<T_wire/1e6<<" walk1 "<<T_walk/1e6<<" walk4+stitch "<<T_walk4/1e6<<" control1 "<<T_control/1e6<<" control4 "<<(T_wire+T_walk4)/1e6<<" | forward "<<T_fwd/1e6<<" reverse "<<T_rev/1e6<<" placement "<<T_place/1e6<<"\n";
    return t.blocks ? 0 : 1;
}
