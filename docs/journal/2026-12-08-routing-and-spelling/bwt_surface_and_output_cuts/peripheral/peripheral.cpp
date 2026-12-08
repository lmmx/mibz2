#define SPARSE_COUNTS_REFERENCE_TEST
#include "sparse_counts.cpp"

struct BoundarySignature {
    int band_count = 0;
    int nonunit_rows = 0;
    long long weighted_sum = 0;
    std::vector<long long> orders, dw, dt;
};

BoundarySignature signature(const Column& col) {
    MoveIndex ix(col);
    const auto events = acquire(ix);
    verify(col, events);
    const int r=col.runs.size();
    std::vector<int> count_at_run(r), weight(r);
    for(auto [row, c]: events.count_edges) if(c!=1) {
        auto it=std::prev(std::upper_bound(col.runs.begin(),col.runs.end(),row,
            [](int x,const Run& run){return x<run.source;}));
        const int i=it-col.runs.begin();
        if(it->symbol!=c) throw std::runtime_error("symbol");
        ++count_at_run[i];
    }
    BoundarySignature out;
    for(int i=0;i<r;++i) if(count_at_run[i]) {
        if(count_at_run[i]!=col.runs[i].len) throw std::runtime_error("mixed run");
        weight[i]=col.runs[i].symbol-1;
        out.weighted_sum+=1LL*weight[i]*count_at_run[i];
        out.nonunit_rows+=count_at_run[i];
        ++out.band_count;
    }
    std::vector<int> bottom={0};
    for(auto i:ix.dest_ids)bottom.push_back(i+1);
    bottom.push_back(r+1);
    std::vector<int> tau(r+1), label(r+1,-1);
    for(int j=0;j<=r;++j)tau[bottom[j]]=bottom[j+1]-1;
    for(int j=0;j<=r;++j)if(label[j]<0) {
        const int id = out.orders.size();
        int v=j,ord=-1;
        do{
            label[v]=id;
            ord+=0<v && v<r;
            v=tau[v];
        }while(v!=j);
        out.orders.push_back(ord);
    }
    out.dw.resize(out.orders.size()); out.dt.resize(out.orders.size());
    for(int i=0;i<r;++i) {
        out.dw[label[i]]-=weight[i]; out.dw[label[i+1]]+=weight[i];
        --out.dt[label[i]]; ++out.dt[label[i+1]];
    }
    // Independent summation by endpoint jumps (exterior weights are zero).
    std::vector<long long> check(out.dw.size());
    for(int j=0;j<=r;++j)
        check[label[j]]+=(j==0?0:weight[j-1])-(j==r?0:weight[j]);
    if(check!=out.dw)throw std::runtime_error("boundary summation");
    for(unsigned j=0;j<out.dt.size();++j)
        if(out.dt[j] != (int(j)==label[r])-(int(j)==label[0]))
            throw std::runtime_error("time boundary");
    return out;
}

void vector_field(const std::vector<long long>& xs) {
    for(size_t i=0;i<xs.size();++i) {
        if(i)std::cout<<' ';
        std::cout<<xs[i];
    }
}

int main(int argc,char** argv) {
    constexpr std::uint64_t magic=0x314159265359ULL,mask=(1ULL<<48)-1;
    std::cout<<"window,block,n,r,kappa,exceptional_runs,nonunit_rows,w_sum,orders,dw,dt,dw_zero,dw_in_span_dt,mean_centered_dw_zero\n";
    for(int file=1;file<argc;++file) {
        std::ifstream stream(argv[file],std::ios::binary);
        if(!stream) return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(stream)),{});
        Reader in{bytes,0};
        int nwhole=0;std::uint64_t window=0;
        try{
            while(in.bit<bytes.size()*8) {
                window=((window<<1)|in.read(1))&mask;
                if(window!=magic)continue;
                auto col=unpack(in);
                if(col.n>500000) {
                    auto v=signature(col);
                    bool zero = true, proportional = true, centered = true;
                    long long c=0;
                    for(unsigned i=0;i<v.dw.size();++i) if(v.dt[i]!=0) {
                        c=v.dw[i]/v.dt[i];break;
                    }
                    for(unsigned i=0;i<v.dw.size();++i) {
                        zero &= v.dw[i]==0;
                        proportional &= v.dw[i]==c*v.dt[i];
                        centered &= col.n*v.dw[i]==v.weighted_sum*v.dt[i];
                    }
                    std::cout<<argv[file]<<','<<nwhole<<','<<col.n<<','<<col.runs.size()<<','<<v.orders.size()<<','<<v.band_count<<','<<v.nonunit_rows<<','<<v.weighted_sum<<',';
                    vector_field(v.orders); std::cout<<',';vector_field(v.dw);std::cout<<',';vector_field(v.dt);
                    std::cout<<','<<zero<<','<<proportional<<','<<centered<<'\n';
                }
                ++nwhole;window=0;
            }
        }catch(Incomplete&){}
    }
}
