#include "test.hpp"
using namespace diag;
int main(int argc,char** argv) {
    int total=0,full=0,ends=0,comp=0;
    auto check=[&](const Column& c) {
        auto plan=project(c,counts(c));
        Dense oracle(c);
        ++total;
        if (oracle.period!=c.n) return plan; // reference fallback
        ++full;
        vector<Patch> want;
        auto expected=oracle.scalar(c.primary,&want);
        std::sort(want.begin(),want.end(),[](auto a,auto b){return a.row<b.row;});
        assert(!expected==plan.unfinished && want.size()==plan.edits.size());
        comp+=plan.stats.competing>0;
        ends+=plan.unfinished;
        vector<std::pair<Byte,int>> label;
        for (auto a:oracle.f) label.emplace_back(a,1);
        for (size_t i=0;i<want.size();++i) {
            auto a=want[i],b=plan.edits[i];
            assert(a.row==b.row && a.value==b.value && a.copies==b.copies);
            label[b.row]={Byte(b.value),b.copies};
        }
        if (expected) {
            Bytes got;
            int x=c.primary;
            for (int i=0;i<c.n;++i) {
                auto [a,k]=label[x];
                got.insert(got.end(),k,a);
                x=oracle.psi[x];
            }
            assert(got==*expected && int(got.size())==plan.output);
        }
        return plan;
    };
    synthetic(check);
    std::cerr<<"cases "<<total<<" full "<<full<<" terminal "<<ends<<" with conflicts "<<comp<<"\n";
    if (argc<3) return 0;
    std::cout<<"block,large,n,r,primary,period,crc,decoded,diagRuns,diagRows,tripleRuns,fourRuns,fragments,hits,competing,discarded,edits,addedBreaks\n";
    int large=0;
    for (int i=0;i<431;++i) {
        auto base=stem(argv[1],i);
        Column c=read(base);
        auto plan=check(c);
        Dense ref(c);
        assert(ref.period==c.n && !plan.unfinished);
        auto z=*ref.scalar(c.primary), b=file(base+".block");
        assert(z.size()+4==b.size() && std::equal(z.begin(),z.end(),b.begin()+4) && crc(z)==c.crc);
        int id=-1;
        if (c.n>=65536) {
            id=large++;
            auto path=std::string(argv[2])+"/block-"+std::to_string(id)+".L";
            if (std::filesystem::exists(path)) {
                auto l=file(path);
                assert(int(l.size())==c.n);
                for (auto r:c.runs) for (int k=0;k<r.len;++k) assert(l[r.source+k]==r.symbol);
                std::cerr<<"matched "<<id<<" "<<c.primary<<" "<<std::hex<<c.crc<<std::dec<<"\n";
            }
        }
        vector<int> cuts(plan.cuts.begin(),plan.cuts.end());
        for (auto e:plan.edits) {cuts.push_back(e.row);cuts.push_back(e.row+1);}
        for (auto r:c.runs) cuts.push_back(r.source);
        std::sort(cuts.begin(),cuts.end());
        int extra=int(std::unique(cuts.begin(),cuts.end())-cuts.begin())-1-int(c.runs.size());
        auto s=plan.stats;
        std::cout<<i<<','<<id<<','<<c.n<<','<<c.runs.size()<<','<<c.primary<<','<<ref.period<<','<<c.crc<<','<<z.size()<<','<<s.arcs<<','<<s.pairs<<','<<s.triples<<','<<s.fourths<<','<<s.fragments<<','<<s.hits<<','<<s.competing<<','<<s.discarded<<','<<s.edits<<','<<extra<<'\n';
    }
    assert(large==233);
}
