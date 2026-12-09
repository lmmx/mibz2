#define SPARSE_COUNTS_REFERENCE_TEST
#include "sparse_counts.cpp"
#include <random>

Column cyclic_column(const Positions& text) {
    int n=text.size();
    Positions order(n);
    std::iota(order.begin(),order.end(),0);
    auto less=[&](int a,int b) {
        for (int i=0;i<n;++i) {
            int x=text[(a+i)%n],y=text[(b+i)%n];
            if (x!=y) return x<y;
        }
        return false;
    };
    std::sort(order.begin(),order.end(),less);
    Column col;
    for (int i=1;i<n;++i) if (!less(order[i-1],order[i])) return col;
    col.n=n;
    std::array<int,257> first{};
    for (int i=0;i<n;++i) {
        if (order[i]==0) col.primary=i;
        int c=text[(order[i]+n-1)%n];
        ++first[c+1];
        if (i==0 || col.runs.back().symbol!=c) col.runs.push_back({i,0,0,c});
        ++col.runs.back().len;
    }
    std::partial_sum(first.begin(),first.end(),first.begin());
    for (auto& run:col.runs) {run.dest=first[run.symbol];first[run.symbol]+=run.len;}
    return col;
}

struct Totals { int cases=0,with_links=0,with_seam=0,with_gaps=0; };

void test(const Positions& word,Totals& totals) {
    auto col=cyclic_column(word);
    if (!col.n) return;
    auto report=acquire(MoveIndex(col));
    verify(col,report);
    std::vector<int> weights(col.n,1);
    for (auto [row,c]:report.count_edges) weights[row]=c;
    int exact=0;
    for (const auto& run:col.runs)
        for (int j=run.source+1;j<run.source+run.len;++j)
            exact+=weights[j-1]!=weights[j];
    if (exact!=report.gaps) throw std::logic_error("gap count");
    ++totals.cases; totals.with_links+=report.links>0;
    totals.with_seam+=report.cyclic>report.physical; totals.with_gaps+=exact>0;
}

int main() {
    Totals totals;
    for (auto [alphabet,limit]:std::vector<std::pair<int,int>>{{2,13},{3,8}}) {
        int words=1;
        for (int n=1;n<=limit;++n) {
            words*=alphabet;
            for (int code=0;code<words;++code) {
                int v=code;
                Positions word;
                for (int i=0;i<n;++i) {word.push_back(v%alphabet);v/=alphabet;}
                test(word,totals);
            }
        }
    }
    std::mt19937 rng(74819);
    for (int trial=0;trial<1000;++trial) {
        Positions word;
        for (int j=0;j<7;++j) {
            int c=rng()%8;
            word.insert(word.end(),1+rng()%12,c);
        }
        word.push_back(231);
        std::rotate(word.begin(),word.begin()+rng()%word.size(),word.end());
        test(word,totals);
    }
    std::cout<<totals.cases<<" primitive texts; "<<totals.with_links<<" with candidate neighbours, "
             <<totals.with_seam<<" with a cyclic candidate lost at the physical seam, "
             <<totals.with_gaps<<" with extra weighted gaps. All direct comparisons passed.\n";
}
