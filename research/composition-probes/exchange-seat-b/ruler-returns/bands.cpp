// Scalar rank-fold with a shared computation for contiguous rows that have the
// same length and translated endpoints. Only assertions inspect text positions.
#define main lane_oracle_main
#include "lane_reuse.cpp"
#undef main

struct Span { int begin, end, next, size; };
struct Totals {
    long long blocks=0, rows=0, inputs=0, groups=0, records=0, reads=0, lane_reads=0;
    long long equivalent=0, binary_tests=0;
};

template<bool dense> static void check(const Graph& g,int k,Totals& t) {
    const int m=g.m;
    vector<char> ruler(m);
    vector<int> marks(k),stop(m);
    for (int a=0;a<k;++a) {
        marks[a]=(g.mark+a*m/k)%m;
        ruler[marks[a]]=1;
    }
    int boundary=m;
    for (int x=m-1;x>=0;--x) {
        stop[x]=ruler[x] ? x+1 : boundary;
        if (ruler[x]) boundary=x;
    }
    vector<Span> input;
    for (int x=0;x<m;++x) {
        int size=g.dict.entries[g.dict.code[x]].bytes.size();
        if (!input.empty() && input.back().next+x-input.back().begin==g.f[x]
                           && input.back().size==size) ++input.back().end;
        else input.push_back({x,x+1,g.f[x],size});
    }

    vector<Span> out;
    vector<std::uint64_t> table(dense ? m : 0);
    constexpr int mask=(1<<20)-1;
    assert(m<=mask && int(g.text.size())<=mask);
    auto fold=[&](int x,int& y,int& size,int& width,bool is_ruler) {
        for (;;) {
            width=std::min(width,stop[y]-y);
            if (ruler[y] || (!is_ruler && y>=x)) return;
            if constexpr (dense) {
                std::uint64_t z=table[y];
                int end=z&mask,delta=int((z>>20)&((1<<21)-1))-(1<<20);
                assert(end>y);
                width=std::min(width,end-y);
                size+=int(z>>41);
                y+=delta;
            } else {
                auto after=std::upper_bound(out.begin(),out.end(),y,[&](int key,const Span& s){
                    ++t.binary_tests; return key<s.begin;
                });
                assert(after!=out.begin());
                auto& z=*std::prev(after);
                assert(z.begin<=y && y<z.end);
                width=std::min(width,z.end-y);
                size+=z.size;
                y=z.next+y-z.begin;
            }
            ++t.reads;
            t.lane_reads+=is_ruler;
        }
    };

    for (auto& b:input) {
        for (int x=b.begin;x<b.end;) {
            if (ruler[x]) {++x; continue;}
            int width=std::min(b.end,stop[x])-x;
            int y=b.next+x-b.begin,size=b.size;
            long long before=t.reads;
            fold(x,y,size,width,false);
            assert(width>0);
            t.equivalent+=(t.reads-before)*width;
            ++t.groups;
            if constexpr (dense) {
                std::uint64_t z=std::uint64_t(x+width) | (std::uint64_t(y-x+(1<<20))<<20) |
                                  (std::uint64_t(size)<<41);
                std::fill_n(table.begin()+x,width,z);
                t.records+=width;
            } else {
                if (!out.empty() && out.back().end==x && out.back().size==size &&
                    out.back().next+x-out.back().begin==y) out.back().end+=width;
                else out.push_back({x,x+width,y,size});
            }
            x+=width;
        }
    }
    vector<int> next(marks.size()),sizes(marks.size());
    for (int a=0;a<k;++a) {
        int x=marks[a],y=g.f[x],size=g.dict.entries[g.dict.code[x]].bytes.size(),width=1;
        long long before=t.reads;
        fold(x,y,size,width,true);
        t.equivalent+=t.reads-before;
        auto it=std::find(marks.begin(),marks.end(),y);
        assert(width==1 && it!=marks.end());
        next[a]=int(it-marks.begin());
        sizes[a]=size;
    }
    int a=0,position=0;
    for (int i=0;i<k;++i) {
        assert(g.pos[marks[a]]==position);
        position+=sizes[a]; a=next[a];
        assert((i+1==k)==(a==0));
    }
    assert(position==int(g.text.size()));
    t.blocks++; t.rows+=m; t.inputs+=input.size(); t.records+=out.size();
}

int main(int argc,char** argv) {
    Totals totals[2];
    for (int file=1;file<argc;++file) {
        std::ifstream input(argv[file],std::ios::binary);
        if (!input) return 2;
        vector<Byte> data((std::istreambuf_iterator<char>(input)),{});
        Reader in{data,0}; std::uint64_t magic=0;
        while (in.bit+48<data.size()*8) {
            magic=((magic<<1)|in.read(1))&0xffffffffffffULL;
            if (magic!=0x314159265359ULL) continue;
            Column col;
            try {col=unpack(in);} catch(Incomplete&) {break;}
            magic=0;
            if (col.n<65536) continue;
            Graph graph(col);
            for (int i=0;i<2;++i) {
                auto& t=totals[i];
                auto before=t.equivalent;
                if (i) check<true>(graph,64,t); else check<false>(graph,64,t);
                assert(t.equivalent-before==graph.m-64);
            }
        }
    }
    std::cout<<"representation,k,blocks,rows,input_bands,groups,stored,interval_lookups,ruler_lookups,scalar_equivalent,binary_tests\n";
    for (int i=0;i<2;++i) {
        auto& t=totals[i];
        std::cout<<(i?"replicated":"coalesced")<<','<<64<<','<<t.blocks<<','<<t.rows<<','<<t.inputs<<','
                 <<t.groups<<','<<t.records<<','<<t.reads<<','<<t.lane_reads<<','<<t.equivalent<<','
                 <<t.binary_tests<<'\n';
    }
    return totals[0].blocks ? 0 : 1;
}
