#include "bzip_runs.hpp"
#include <chrono>
#include <numeric>
#include <tuple>
#include <utility>

using Clock = std::chrono::steady_clock;
using Positions = std::vector<int>;
struct Move { int row, symbol; };
struct MoveIndex {
    const Column& col;
    std::array<Positions,256> by_byte;
    std::array<int,257> first{};
    Positions dest_starts, dest_ids;

    explicit MoveIndex(const Column& input) : col(input) {
        for (int i=0;i<int(col.runs.size());++i) {
            auto run=col.runs[i];
            by_byte[run.symbol].push_back(i);
            first[run.symbol+1]+=run.len;
        }
        std::partial_sum(first.begin(),first.end(),first.begin());
        for (const auto& bucket: by_byte)
            for (int id:bucket) {
                dest_ids.push_back(id);
                dest_starts.push_back(col.runs[id].dest);
            }
    }
    int rank_end(int symbol,int row) const {
        const auto& bucket=by_byte[symbol];
        auto end=std::upper_bound(bucket.begin(),bucket.end(),row,
            [&](int x,int i){return x < col.runs[i].source;});
        if (end==bucket.begin()) return first[symbol];
        const auto& run=col.runs[*std::prev(end)];
        return run.dest+std::min(row-run.source,run.len);
    }
    Move psi(int row) const {
        const auto end=std::upper_bound(dest_starts.begin(),dest_starts.end(),row);
        const auto& run=col.runs[dest_ids[std::prev(end)-dest_starts.begin()]];
        return {run.source+(row-run.dest),run.symbol};
    }
};

struct Candidate { int row, after, symbol, next=-1, distance=0; bool incoming=false; };
struct Report {
    int cyclic=0, physical=0, links=0, chains=0, psi_steps=0, counts=0, exceptional=0, gaps=0;
    std::vector<std::pair<int,int>> count_edges;
};

Report acquire(const MoveIndex& ix) {
    const auto& col=ix.col;
    Report report;
    std::vector<Candidate> items;
    for (int c=0;c<256;++c) {
        int low=ix.first[c],high=ix.first[c+1];
        for (int power=2;power<=4 && low<high;++power) {
            low=ix.rank_end(c,low);
            high=ix.rank_end(c,high);
        }
        report.cyclic+=high-low;
        for (int x=low;x<high;++x) {
            int row=x;
            for (int step=0;step<4;++step) {
                auto move=ix.psi(row);
                ++report.psi_steps;
                if (move.symbol!=c) throw std::logic_error("quart interval");
                row=move.row;
                if (row==col.primary) break;
            }
            if (row==col.primary) continue;
            const auto next=ix.psi(row);
            ++report.psi_steps;
            items.push_back({row,next.row,next.symbol});
        }
    }
    report.physical=items.size();
    std::sort(items.begin(),items.end(),[](auto a,auto b){return a.row<b.row;});
    for (auto& item:items) {
        int row=item.after;
        for (int distance=1;distance<=4 && row!=col.primary;++distance) {
            auto it=std::lower_bound(items.begin(),items.end(),row,[](const auto& c,int x){return c.row<x;});
            if (it!=items.end() && it->row==row) {
                if (it->incoming) throw std::logic_error("two preceding candidates");
                it->incoming=true;
                item.next=it-items.begin();
                item.distance=distance;
                ++report.links;
                break;
            }
            if (distance<4) {row=ix.psi(row).row; ++report.psi_steps;}
        }
    }
    int processed=0;
    for (int start=0;start<int(items.size());++start) if (!items[start].incoming) {
        ++report.chains;
        int cooldown=0;
        for (int i=start;i>=0;i=items[i].next) {
            const auto& item=items[i];
            if (++processed>int(items.size())) throw std::logic_error("candidate cycle");
            if (cooldown==0) {
                ++report.counts;
                if (item.symbol!=1) ++report.exceptional;
                report.count_edges.push_back({item.after,item.symbol});
                cooldown=5;
            }
            cooldown=std::max(0,cooldown-item.distance);
        }
    }
    if (processed!=int(items.size())) throw std::logic_error("unprocessed candidate cycle");
    auto& count=report.count_edges;
    std::sort(count.begin(),count.end());
    for (unsigned i=0;i<count.size();++i) {
        auto [row,byte]=count[i];
        if (byte==1) continue;
        auto it=std::prev(std::upper_bound(col.runs.begin(),col.runs.end(),row,
            [](int x,const Run& run){return x<run.source;}));
        if (it->symbol!=byte) throw std::logic_error("destination label");
        if (row>it->source && (i==0 || count[i-1].first!=row-1)) ++report.gaps;
        if (row+1<it->source+it->len && (i+1==count.size() || count[i+1].first!=row+1)) ++report.gaps;
    }
    return report;
}

void verify(const Column& col,const Report& report) {
    std::vector<unsigned> inverse(col.n);
    for (const auto& run:col.runs)
        for (int j=0;j<run.len;++j)
            inverse[run.dest+j]=(unsigned(run.source+j)<<8)|unsigned(run.symbol);
    int row=col.primary,previous=-1,streak=0;
    std::vector<std::pair<int,int>> exact;
    for (int j=0;j<col.n;++j) {
        if (row==col.primary && j>0) throw std::runtime_error("requires one LF orbit");
        unsigned move=inverse[row];
        row=move>>8;
        int symbol=move&255;
        if (streak==4) {
            exact.push_back({row,symbol});
            previous=-1; streak=0;
        } else {
            streak=(symbol==previous)?streak+1:1;
            previous=symbol;
        }
    }
    std::sort(exact.begin(),exact.end());
    if (row!=col.primary || exact!=report.count_edges) throw std::logic_error("direct comparison");
}

#ifndef SPARSE_COUNTS_REFERENCE_TEST
int main(int argc,char** argv) {
    std::cout<<"window,block,n,r,cyclic_quarts,candidates,links,chains,psi_steps,counts,nonunit,extra_gaps,index_ns,search_ns\n";
    constexpr std::uint64_t magic=0x314159265359ULL, mask=(1ULL<<48)-1;
    for (int f=1;f<argc;++f) {
        std::ifstream input(argv[f],std::ios::binary);
        if (!input) throw std::runtime_error("input not readable");
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(input)),{});
        Reader reader{bytes,0};
        std::uint64_t window=0;
        int block=0;
        try {
            while (reader.bit<8*bytes.size()) {
                window=((window<<1)|reader.read(1))&mask;
                if (window!=magic) continue;
                auto col=unpack(reader);
                if (col.n>500000) {
                    auto before=Clock::now();
                    MoveIndex ix(col);
                    auto indexed=Clock::now();
                    auto report=acquire(ix);
                    auto searched=Clock::now();
                    verify(col,report);
                    using ns=std::chrono::nanoseconds;
                    std::cout<<argv[f]<<','<<block<<','<<col.n<<','<<col.runs.size()<<','<<report.cyclic<<','<<report.physical<<','<<report.links<<','<<report.chains<<','<<report.psi_steps<<','<<report.counts<<','<<report.exceptional<<','<<report.gaps<<','<<std::chrono::duration_cast<ns>(indexed-before).count()<<','<<std::chrono::duration_cast<ns>(searched-indexed).count()<<'\n';
                }
                ++block;window=0;
            }
        } catch (const Incomplete&) {}
    }
}
#endif
