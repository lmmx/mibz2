// Test scalar per-band payouts after their acquisition has been completed.
#define main discovery_program_main
#include "discover.cpp"
#undef main
#include <chrono>
#include "sparse_profile.hpp"
using Clock=std::chrono::steady_clock;
using Cuts=std::vector<Checkpoint>;
struct PlainRule {int left=-1,right=-1;};
struct ScalarWord {int size,delta,gain,left,right;};
struct BandWeights {std::vector<int> value, count;};
struct Timing {long long acquire=0,annotate=0,query=0,walk=0;};
long long elapsed(Clock::time_point a,Clock::time_point b) {
    return std::chrono::duration_cast<std::chrono::nanoseconds>(b-a).count();
}

// Current row is the row after encoded position p−1. Iterating LF supplies
// preceding letters and their actual count/literal classification.
int enter_at(const Column& c,const BandWeights& labels,int row,int p,int& lookups) {
    int last=-1,streak=0;
    for(int j=0;j<std::min(4,p);++j) {
        ++lookups;
        auto it=std::upper_bound(c.runs.begin(),c.runs.end(),row,[](int x,const Run& a){return x<a.source;});
        const int id=int(it-c.runs.begin())-1;
        const auto& a=c.runs[id];
        if(labels.count[id] || (streak && a.symbol!=last))break;
        last=a.symbol;++streak;row+=a.dest-a.source;
    }
    return streak ? 4*last+streak : 0;
}

std::vector<ScalarWord> annotate(const Column& c,const BandWeights& labels,const std::vector<PlainRule>& rules) {
    std::vector<ScalarWord> words;words.reserve(c.runs.size()+rules.size());
    for(int i=0;i<int(c.runs.size());++i) {
        const Run& r=c.runs[i];
        words.push_back({1,r.source-r.dest,labels.value[i],-1,-1});
    }
    for(auto [l,r]:rules) {
        auto& a=words[l];auto& b=words[r];
        words.push_back({a.size+b.size,a.delta+b.delta,a.gain+b.gain,l,r});
    }
    return words;
}

Cuts query_scalar(const std::vector<ScalarWord>& v,int root,int anchor,const Column& c,const BandWeights& labels,
                  int& visits,int& rotation_tests,int& lookups) {
    Cuts out;
    std::vector<int> nodes,stack;
    for(auto [a,b]: {std::pair<int,int>{anchor,c.n},{0,anchor}}) {
        std::vector<Range> slices{{root,0}};
        while(!slices.empty()) {
            auto [i,p]=slices.back();slices.pop_back();++rotation_tests;
            auto& x=v[i];
            if(p>=b || p+x.size<=a)continue;
            if(a<=p && p+x.size<=b)nodes.push_back(i);
            else {slices.push_back({x.right,p+v[x.left].size});slices.push_back({x.left,p});}
        }
    }
    stack.assign(nodes.rbegin(),nodes.rend());
    int k=1,off=0,pos=0,row=c.primary;
    const int decoded=v[root].gain;
    while(!stack.empty() && k<10) {
        int i=stack.back();stack.pop_back();++visits;
        const auto& x=v[i];
        bool hit=(std::int64_t(off+x.gain)*10>=std::int64_t(k)*decoded);
        if(hit && x.left>=0) {stack.push_back(x.right);stack.push_back(x.left);continue;}
        pos+=x.size;row+=x.delta;off+=x.gain;
        if(hit) {
            int s=enter_at(c,labels,row,pos,lookups);
            do {out.push_back({row,s,pos,off});++k;}
            while(k<10 && std::int64_t(off)*10>=std::int64_t(k)*decoded);
        }
    }
    assert(out.size()==9);
    return out;
}

Cuts walk_cuts(const std::vector<unsigned>& psi,int row,int decoded) {
    Cuts cuts;int k=1,off=0,last=-1,streak=0;
    for(int pos=0;pos<int(psi.size()) && k<10;++pos) {
        unsigned packed=psi[row];row=packed>>8;int x=packed&255;
        if(streak==4) {off+=x;last=-1;streak=0;}
        else {++off;streak=x==last ? streak+1 : 1;last=x;}
        while(k<10 && std::int64_t(off)*10>=std::int64_t(k)*decoded) {
            cuts.push_back({row,streak?4*last+streak:0,pos+1,off});++k;
        }
    }
    assert(cuts.size()==9);return cuts;
}

BandWeights band_weights(const Column& c) {
    sparse::MoveIndex index(c);
    const auto search=sparse::acquire(index);
    BandWeights out;
    out.value.reserve(c.runs.size()); out.count.reserve(c.runs.size());
    std::size_t next=0;
    for(const Run& r:c.runs) {
        std::size_t first=next;
        while(next<search.count_edges.size() && search.count_edges[next].first<r.source+r.len) {
            auto [row,byte]=search.count_edges[next++];
            assert(row>=r.source && byte==r.symbol);
        }
        std::size_t counts=next-first;
        if(counts && counts!=std::size_t(r.len)) throw std::logic_error("count bit varies inside original run");
        out.value.push_back(counts ? r.symbol : 1);
        out.count.push_back(counts!=0);
    }
    assert(next==search.count_edges.size());
    return out;
}

struct Inputs {BandWeights labels;std::vector<unsigned> psi;int decoded=0;};
Inputs oracle_inputs(const Column& c) {
    const int r=c.runs.size();
    Inputs v;v.labels.value.assign(r,-1);v.labels.count.assign(r,-1);v.psi.resize(c.n);
    std::vector<int> band(c.n);
    for(int i=0;i<r;++i) {
        auto& a=c.runs[i];
        for(int j=0;j<a.len;++j) {
            v.psi[a.dest+j]=((a.source+j)<<8)|a.symbol;band[a.source+j]=i;
        }
    }
    int row=c.primary,streak=0,last=-1;
    for(int j=0;j<c.n;++j) {
        unsigned packed=v.psi[row];row=packed>>8;int x=packed&255;
        bool count=streak==4;
        int weight=count ? x : 1;
        if(count) {streak=0;last=-1;}
        else {streak=x==last ? streak+1 : 1;last=x;}
        int i=band[row];
        assert(v.labels.value[i]==-1 || v.labels.value[i]==weight);
        assert(v.labels.count[i]==-1 || v.labels.count[i]==int(count));
        v.labels.value[i]=weight;v.labels.count[i]=count;
        v.decoded+=weight;
    }
    return v;
}

bool same(const Cuts& a,const Cuts& b) {
    if(a.size()!=b.size())return false;
    for(int i=0;i<int(a.size());++i) {
        auto p=a[i],q=b[i];
        if(p.row!=q.row || p.state!=q.state || p.pos!=q.pos || p.off!=q.off)return false;
    }
    return true;
}

void run_block(const Column& c,int serial,std::vector<Timing>& times,long long& total_visits,
               long long& total_rotation,long long& total_lookups) {
    auto base=grammar(c);
    auto model=oracle_inputs(c);
    const int r=c.runs.size(),root=base.root,anchor=base.anchor;
    std::vector<PlainRule> rules;rules.reserve(base.nodes.size()-r);
    for(int i=r;i<int(base.nodes.size());++i)rules.push_back({base.nodes[i].left,base.nodes[i].right});
    auto truth=query(base,c).cuts;
    std::vector<Node>().swap(base.nodes);
    assert(same(walk_cuts(model.psi,c.primary,model.decoded),truth));
    for(int k=0;k<int(times.size());++k) {
        auto eval=[&](){
            auto t=Clock::now();auto labels=band_weights(c);auto a=Clock::now();
            auto v=annotate(c,labels,rules);auto b=Clock::now();
            int visits=0,rotation=0,lookups=0;
            auto result=query_scalar(v,root,anchor,c,labels,visits,rotation,lookups);auto d=Clock::now();
            times[k].acquire+=elapsed(t,a);times[k].annotate+=elapsed(a,b);times[k].query+=elapsed(b,d);
            assert(same(result,truth) && labels.count==model.labels.count && labels.value==model.labels.value);
            if(!k){total_visits+=visits;total_rotation+=rotation;total_lookups+=lookups;}
        };
        auto walk=[&](){
            auto a=Clock::now();auto cuts=walk_cuts(model.psi,c.primary,model.decoded);auto b=Clock::now();
            times[k].walk+=elapsed(a,b);assert(same(cuts,truth));
        };
        if((k+serial)%2) {eval();walk();} else {walk();eval();}
    }
}

#ifndef SCALAR_NO_MAIN
int main(int argc,char** argv) {
    if(argc<3)return 2;
    int repeat=std::stoi(argv[1]);if(repeat<1)return 2;
    std::vector<Timing> times(repeat);
    int blocks=0;long long n=0,r=0,visits=0,rot=0,lookups=0;
    for(int f=2;f<argc;++f) {
        std::ifstream src(argv[f],std::ios::binary);if(!src)return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(src)),{});
        Reader reader{bytes,0};std::uint64_t window=0;
        try {while(reader.bit<bytes.size()*8) {
            window=((window<<1)|reader.read(1))&0xffffffffffffULL;
            if(window!=0x314159265359ULL)continue;
            auto c=unpack(reader);
            if(c.n>500000) {run_block(c,blocks,times,visits,rot,lookups);++blocks;n+=c.n;r+=c.runs.size();}
            window=0;
        }}catch(Incomplete&){}
    }
    std::cout<<"repeat,blocks,rows,runs,selection_tests,rotation_tests,lookback_searches,acquisition_ns,annotation_ns,query_ns,walk_ns\n";
    for(int k=0;k<repeat;++k)std::cout<<k+1<<','<<blocks<<','<<n<<','<<r<<','<<visits<<','<<rot<<','<<lookups<<','
        <<times[k].acquire<<','<<times[k].annotate<<','<<times[k].query<<','<<times[k].walk<<'\n';
    return 0;
}
#endif
