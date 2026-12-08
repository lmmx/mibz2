#define SCALAR_NO_MAIN
#include "scalar.cpp"

struct ScalarGrammar {
    std::vector<ScalarWord> words;
    int root,anchor;
};

ScalarGrammar build(const Column& c,const BandWeights& labels) {
    const int r=c.runs.size();
    std::vector<int> top(r),bottom(r),names(r),width(r);
    std::iota(bottom.begin(),bottom.end(),0);
    std::array<int,257> frequencies{};
    for(const Run& a:c.runs)++frequencies[a.symbol+1];
    std::partial_sum(frequencies.begin(),frequencies.end(),frequencies.begin());
    int mark=-1,lane=-1,offset=0;
    ScalarGrammar g;
    // Three slots per original band is a capacity hint, never a size limit.
    g.words.reserve(3*r);
    for(int i=0;i<r;++i) {
        auto& a=c.runs[i];top[frequencies[a.symbol]++]=i;
        names[i]=i;width[i]=a.len;
        g.words.push_back({1,a.source-a.dest,labels.value[i],-1,-1});
        if(c.primary>=a.dest && c.primary<a.dest+a.len) {mark=i;lane=c.primary-a.dest;}
    }
    assert(mark>=0);
    BandList t(top),b(bottom);
    for(;;) {
        int a=t.last,z=b.last;
        if(a==z) {assert(width[a]==1 && t.prev[a]<0 && b.prev[z]<0);g.root=names[a];break;}
        const int left=names[z],right=names[a],rule=g.words.size();
        const auto& l=g.words[left];const auto& v=g.words[right];
        const int preceding=l.size;
        g.words.push_back({l.size+v.size,l.delta+v.delta,l.gain+v.gain,left,right});
        if(width[a]>width[z]) {
            width[a]-=width[z];names[z]=rule;
            if(mark==a && lane>=width[a]) {mark=z;lane-=width[a];offset+=preceding;}
            b.remove(z);b.insert_after(z,a);
        } else if(width[a]<width[z]) {
            width[z]-=width[a];names[a]=rule;
            if(mark==a)offset+=preceding;
            else if(mark==z && lane>=width[z]){mark=a;lane-=width[z];}
            t.remove(a);t.insert_after(a,z);
        } else {
            if(mark==a){mark=z;offset+=preceding;}
            t.remove(a);b.remove(z);b.replace(a,z);names[z]=rule;
        }
    }
    assert(g.words[g.root].size==c.n && g.words[g.root].delta==0 && lane==0);
    g.anchor=offset;
    return g;
}

void direct_step(Checkpoint& p,const std::vector<unsigned>& psi) {
    unsigned v=psi[p.row];int x=v&255;p.row=v>>8;++p.pos;
    int j=entry(p.state,x);p.off+=j==4 ? x : 1;
    p.state=j==4 ? 0 : 4*x+j+1;
}

Cuts direct(const Column& c) {
    std::vector<unsigned> psi(c.n);
    for(const Run& a:c.runs)for(int i=0;i<a.len;++i)
        psi[a.dest+i]=((a.source+i)<<8)|a.symbol;
    Checkpoint p{c.primary,0,0,0};
    std::vector<Checkpoint> sampled;sampled.reserve(c.n/1024+1);
    // D is unknown on entry. A single orbit traversal computes D and a sparse
    // restart table. Recover each cut with at most 1024 extra direct moves.
    for(int j=0;j<c.n;++j) {
        if(j%1024==0)sampled.push_back(p);
        direct_step(p,psi);
    }
    const int decoded=p.off;Cuts result;
    for(int k=1;k<10;++k) {
        int target=(std::int64_t(k)*decoded+9)/10;
        auto end=std::lower_bound(sampled.begin(),sampled.end(),target,
            [](const Checkpoint& q,int d){return q.off<d;});
        Checkpoint q=*std::prev(end);
        while(q.off<target)direct_step(q,psi);
        result.push_back(q);
    }
    return result;
}

void full_block(const Column& c,int serial,std::vector<Timing>& times,long long& num_rules) {
    // Independent truth is prepared and validated outside each timed model.
    auto truth_model=oracle_inputs(c);
    auto truth=walk_cuts(truth_model.psi,c.primary,truth_model.decoded);
    std::vector<unsigned>().swap(truth_model.psi);
    for(int k=0;k<int(times.size());++k) {
        auto use_grammar=[&]() {
            auto a=Clock::now();auto labels=band_weights(c);auto b=Clock::now();
            auto g=build(c,labels);auto d=Clock::now();
            int visits=0,rotation=0,lookups=0;
            auto result=query_scalar(g.words,g.root,g.anchor,c,labels,visits,rotation,lookups);
            auto e=Clock::now();
            assert(same(result,truth) && labels.value==truth_model.labels.value && labels.count==truth_model.labels.count);
            if(!k)num_rules+=g.words.size()-c.runs.size();
            auto clear_start=Clock::now();
            std::vector<ScalarWord>().swap(g.words);
            std::vector<int>().swap(labels.count);
            std::vector<int>().swap(labels.value);
            auto clear_end=Clock::now();
            times[k].acquire+=elapsed(a,b);times[k].annotate+=elapsed(b,d);
            times[k].query+=elapsed(d,e)+elapsed(clear_start,clear_end);
        };
        auto use_walk=[&]() {
            auto a=Clock::now();auto result=direct(c);auto b=Clock::now();
            times[k].walk+=elapsed(a,b);assert(same(result,truth));
        };
        if((k+serial)%2) {use_grammar();use_walk();} else {use_walk();use_grammar();}
    }
}

int main(int argc,char** argv) {
    if(argc<3)return 2;
    int repeat=std::stoi(argv[1]);if(repeat<1)return 2;
    std::vector<Timing> times(repeat);int blocks=0;long long n=0,r=0,rules=0;
    for(int f=2;f<argc;++f) {
        std::ifstream src(argv[f],std::ios::binary);if(!src)return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(src)),{});
        Reader reader{bytes,0};std::uint64_t window=0;
        try {while(reader.bit<bytes.size()*8) {
            window=((window<<1)|reader.read(1))&0xffffffffffffULL;
            if(window!=0x314159265359ULL)continue;
            auto c=unpack(reader);
            if(c.n>500000) {full_block(c,blocks,times,rules);++blocks;n+=c.n;r+=c.runs.size();}
            window=0;
        }}catch(Incomplete&){}
    }
    std::cout<<"repeat,blocks,rows,runs,rules,acquisition_ns,ordered_scalar_induction_ns,cut_query_ns,table_walk_cuts_ns\n";
    for(int k=0;k<repeat;++k)std::cout<<k+1<<','<<blocks<<','<<n<<','<<r<<','<<rules<<','
        <<times[k].acquire<<','<<times[k].annotate<<','<<times[k].query<<','<<times[k].walk<<'\n';
}
