// Matched development-host test. Reuse the validated geometry and RLE semantics.
#define main census_program_main
#include "discover.cpp"
#undef main
#include <chrono>
using Clock=std::chrono::steady_clock;
long long ns(Clock::time_point a,Clock::time_point b) {
    return std::chrono::duration_cast<std::chrono::nanoseconds>(b-a).count();
}
struct Rule {int left,right;};
struct Timing {long long annotate=0, queries=0,walk=0;};

Grammar annotate(const Column& c,const std::vector<Rule>& rules,int root,int anchor) {
    Grammar g;
    g.nodes.reserve(c.runs.size()+rules.size());
    g.root=root;g.anchor=anchor;
    for(const Run& run:c.runs)g.nodes.push_back(leaf(run));
    for(Rule rule:rules)g.nodes.push_back(join(g.nodes,rule.left,rule.right));
    return g;
}

Results walk_query(const std::vector<unsigned>& psi,int primary,int decoded) {
    // Supply the final decoded length for free, so this baseline is one pass.
    int s=0,row=primary,off=0,k=1;
    Results res;
    for(int p=0;p<int(psi.size());++p) {
        unsigned packed=psi[row];int x=packed&255;row=packed>>8;
        int j=entry(s,x);
        int w=1;
        if(j==4) {w=x; s=0;}
        else s=4*x+j+1;
        off+=w;
        if(w!=1)res.exc.emplace(row,w);
        while(k<10 && std::int64_t(off)*10>=std::int64_t(k)*decoded) {
            res.cuts.push_back({row,s,p+1,off});++k;
        }
    }
    res.decoded=off;return res;
}

void equal(const Results& a,const Results& b) {
    assert(a.exc==b.exc && a.cuts.size()==9 && b.cuts.size()==9 && a.decoded==b.decoded);
    for(int k=0;k<9;++k) {
        const auto& x=a.cuts[k];const auto& y=b.cuts[k];
        assert(x.row==y.row && x.pos==y.pos && x.state==y.state && x.off==y.off);
    }
}

void price(const Column& c,int blockID,int repeat,std::vector<Timing>& sums) {
    // Prepare and verify both representations. Their construction is outside the matched trial.
    auto base=grammar(c);
    std::vector<Rule> rules;
    const int r=c.runs.size(),anchor=base.anchor,root=base.root;
    for(int i=r;i<int(base.nodes.size());++i) rules.push_back({base.nodes[i].left,base.nodes[i].right});
    Results truth=query(base,c);
    std::vector<Node>().swap(base.nodes);
    std::vector<unsigned> psi(c.n);
    for(const auto& run:c.runs) for(int j=0;j<run.len;++j)
        psi[run.dest+j]=((run.source+j)<<8)|run.symbol;
    equal(walk_query(psi,c.primary,truth.decoded),truth);
    for(int rep=0;rep<repeat;++rep) {
        auto annotated=[&]() {
            auto a=Clock::now();auto g=annotate(c,rules,root,anchor);auto b=Clock::now();
            auto result=query(g,c);auto d=Clock::now();
            sums[rep].annotate+=ns(a,b);sums[rep].queries+=ns(b,d);
            equal(result,truth);
        };
        auto walker=[&]() {
            auto a=Clock::now();auto result=walk_query(psi,c.primary,truth.decoded);auto b=Clock::now();
            sums[rep].walk+=ns(a,b);equal(result,truth);
        };
        if((rep+blockID)%2==0) {annotated();walker();}
        else {walker();annotated();}
    }
}
int main(int argc,char**argv) {
    if(argc<3)return 2;
    int repeats=std::stoi(argv[1]);if(repeats<1)return 2;
    std::vector<Timing>sums(repeats);int blocks=0;long long rows=0,runs=0;
    for(int f=2;f<argc;++f) {
        std::ifstream src(argv[f],std::ios::binary);if(!src)return 2;
        std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};std::uint64_t window=0;
        try {while(in.bit<data.size()*8) {
            window=((window<<1)|in.read(1))&0xffffffffffffULL;
            if(window!=0x314159265359ULL)continue;
            auto c=unpack(in);
            if(c.n>500000) {price(c,blocks,repeats,sums);++blocks;rows+=c.n;runs+=c.runs.size();}
            window=0;
        }} catch(Incomplete&) {}
    }
    std::cout<<"repeat,blocks,rows,runs,annotation_ns,two_queries_ns,walk_ns\n";
    for(int i=0;i<repeats;++i) std::cout<<i+1<<','<<blocks<<','<<rows<<','<<runs<<','
        <<sums[i].annotate<<','<<sums[i].queries<<','<<sums[i].walk<<'\n';
}
