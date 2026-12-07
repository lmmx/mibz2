// Check the half-column suffix construction on the numbered .L/.primary
// dumps of assembly_open_census.cpp --dump-all. No decoder or timing claims.
// c++ -std=c++17 -O2 -Wall -Wextra -pedantic suffix_queue_census.cpp -o census
// ./census DUMP_DIR [NUMBER_OF_BLOCKS]    (default: 116)
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <numeric>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <vector>

using Count = std::int64_t;
using Column = std::vector<unsigned char>;

void check(bool ok, const char *why) {
    if (!ok) throw std::runtime_error(why);
}

struct Words {
    std::vector<std::string> spellings;
    std::unordered_map<std::string, int> ids;

    int intern(const std::string &s) {
        auto [it, added] = ids.emplace(s, int(spellings.size()));
        if (added) spellings.push_back(s);
        return it->second;
    }

    // Equal prefixes sort with the LONGER word first: a survivor row follows
    // every deleted row in rotation order. Compare arbitrary bytes unsigned.
    bool before(int a, int b) const {
        const auto &x = spellings[a], &y = spellings[b];
        int cmp = std::memcmp(x.data(), y.data(), std::min(x.size(), y.size()));
        return cmp ? cmp < 0 : x.size() > y.size();
    }
};

struct Ticket { int end, word, mark_offset; };

struct Counts {
    enum Field { n, prefix, suffix, input_runs, prefix_visited, crossings,
                 longest, nonliteral_types, dict_bytes, ticket_runs,
                 ticket_run_depth, all_queue_runs, suffix_runs, residual_runs, marked_inside,
                 open_rows, reduced_open_rows, active_tokens, single_marked_cycle, field_count };
    std::array<Count,field_count> value{};

    void add(const Counts &x) {
        for (int j=0; j<field_count; ++j)
            if (j == longest) value[j] = std::max(value[j], x.value[j]);
            else value[j] += x.value[j];
    }

    void print(const std::string &label) const {
        std::cout << label;
        for (Count v : value) std::cout << '\t' << v;
        std::cout << '\n';
    }
};

// src/open.rs::maximal and ::split: retain every row of a maximal run
// of width <= 16. In a wider run, retain only the marked row, if present.
template<class Symbols>
int retained_rows(const Symbols &column, int mark) {
    int rows = 0;
    int n = int(column.size());
    for (int i = 0; i < n;) {
        int end = i + 1;
        while (end < n && column[end] == column[i]) ++end;
        if (end - i <= 16) rows += end - i;
        else if (i <= mark && mark < end) ++rows;
        i = end;
    }
    return rows;
}

Counts run(const Column &L, int primary) {
    check(!L.empty() && L.size() <= 900000, "block size outside census");
    const int n=int(L.size()), t=n/2, k=n-t;
    check(primary>=0 && primary<n, "bad primary");

    std::array<int,256> counts{}, prefix{}, starts{};
    for (int i=0; i<n; ++i) {
        ++counts[L[i]];
        if (i<t) ++prefix[L[i]];
    }
    std::exclusive_scan(counts.begin(),counts.end(),starts.begin(),0);
    auto next=starts;
    std::vector<int> prefix_lf(t);
    for (int i=0;i<t;++i) prefix_lf[i]=next[L[i]]++;

    // Produce all non-singletons using the prefix and the 256 whole-block counts.
    // A later consumer obtains the S-row association by occurrence order in L[S].
    Counts r;
    auto &v=r.value;
    v[Counts::n]=n; v[Counts::prefix]=t; v[Counts::suffix]=k;
    Words words;
    for (int c=0;c<256;++c) words.intern(std::string(1, char(c)));
    std::array<std::vector<Ticket>,256> queues;
    std::vector<bool> seen(t);
    for (int c=0;c<256;++c) {
        int previous=-1;
        int first=starts[c]+prefix[c], stop=starts[c]+counts[c];
        for (int target=first;target<std::min(t,stop);++target) {
            int row=target, back_to_mark=-1;
            std::string word(1,char(c));
            while (row<t) {
                check(!seen[row], "prefix row visited twice");
                seen[row]=true;
                ++v[Counts::prefix_visited];
                if (row==primary) back_to_mark=int(word.size());
                word.push_back(char(L[row]));
                row=prefix_lf[row];
            }
            std::reverse(word.begin(),word.end());
            int id=words.intern(word);
            int offset=back_to_mark<0 ? -1 : int(word.size())-back_to_mark;
            queues[c].push_back({row,id,offset});
            ++v[Counts::crossings];
            v[Counts::longest]=std::max(v[Counts::longest],Count(word.size()));
            if (id!=previous) {
                ++v[Counts::ticket_runs];
                ++v[Counts::all_queue_runs];
                v[Counts::ticket_run_depth]+=word.size()-1;
            }
            previous=id;
        }
        if (stop>std::max(first,t)) {
            ++v[Counts::all_queue_runs]; // the implicit singleton tail for c
            v[Counts::longest]=std::max(v[Counts::longest],Count(1));
        }
    }
    v[Counts::nonliteral_types]=int(words.spellings.size())-256;
    for (size_t j=256;j<words.spellings.size();++j) v[Counts::dict_bytes]+=words.spellings[j].size();

    std::vector<int> last(k), endpoints(k);
    std::array<int,256> used{};
    int marked_source=primary>=t ? primary-t : -1, mark_offset=0;
    for (int i=t;i<n;++i) {
        int c=L[i], j=used[c]++;
        Ticket a{starts[c]+prefix[c]+j,c,-1};
        if (j<int(queues[c].size())) a=queues[c][j];
        check(a.end>=t && a.end<n, "bad endpoint");
        endpoints[i-t]=a.end-t;
        last[i-t]=a.word;
        if (a.mark_offset>=0) {
            check(marked_source==-1,"primary in two words");
            marked_source=a.end-t;
            mark_offset=a.mark_offset;
            ++v[Counts::marked_inside];
        }
    }
    for (int i=0;i<n;++i) v[Counts::input_runs]+=(i==0 || L[i]!=L[i-1]);
    for (int i=0;i<k;++i) {
        v[Counts::suffix_runs]+=(i==0 || L[i+t]!=L[i+t-1]);
        v[Counts::residual_runs]+=(i==0 || last[i]!=last[i-1]);
    }

    // Stable-rank the resulting token column with the end-high alphabet. Its
    // LF must equal the first return for EVERY survivor, including other cycles.
    std::vector<int> order(words.spellings.size()), freq(order.size()), base(order.size());
    std::iota(order.begin(),order.end(),0);
    std::sort(order.begin(),order.end(),[&](int a,int b){return words.before(a,b);});
    for (int w:last) ++freq[w];
    v[Counts::active_tokens] = std::count_if(freq.begin(), freq.end(),
                                             [](int f) { return f > 0; });
    int acc=0;
    for (int w:order) {base[w]=acc;acc+=freq[w];}
    std::vector<int> derived_fl(k);
    for (int i=0;i<k;++i) {
        int dest=base[last[i]]++;
        check(dest==endpoints[i],"canonical derived LF differs from ticket endpoint");
        derived_fl[dest]=i;
    }

    // Independent full-column oracle: stable-sort row indices by L to form FL,
    // invert it for LF, then audit every row and the orientation of every byte.
    std::vector<int> fl(n), lf(n);
    std::iota(fl.begin(),fl.end(),0);
    std::stable_sort(fl.begin(),fl.end(),[&](int a,int b){return L[a]<L[b];});
    for (int i=0;i<n;++i) lf[fl[i]]=i;
    for (int i=t;i<n;++i) {
        const auto &w=words.spellings[last[i-t]];
        int row=i, pos=int(w.size());
        do {
            check(pos>0 && (unsigned char)w[--pos]==L[row], "return spelling");
            row=lf[row];
        } while (row<t);
        check(pos==0 && endpoints[i-t]==row-t, "first return endpoint or length");
    }

    // If the marked orbit never meets the suffix, no survivor word carries it.
    // The published corpus covers each marked orbit. Reject other inputs that
    // lack this property rather than treating a different component as primary.
    check(marked_source>=0,"marked orbit wholly inside prefix; outside census");
    v[Counts::open_rows] = retained_rows(L, primary);
    v[Counts::reduced_open_rows] = retained_rows(last, marked_source);
    int original=primary, source=marked_source, offset=mark_offset;
    int marked_period=0;
    for (int emitted=0;emitted<n;) {
        int to=derived_fl[source];
        const auto &w=words.spellings[last[to]];
        check(offset>=0 && size_t(offset)<w.size(),"mark outside spelling");
        while (size_t(offset)<w.size() && emitted<n) {
            original=fl[original];
            check((unsigned char)w[offset++]==L[original],"marked output byte");
            ++emitted;
            if (original==primary && !marked_period) marked_period=emitted;
        }
        source=to;
        offset=0;
    }
    v[Counts::single_marked_cycle] = marked_period==n;
    return r;
}

int main(int argc,char **argv) try {
    if (argc<2 || argc>3) throw std::runtime_error("usage: census DUMP_DIR [NUMBER_OF_BLOCKS]");
    int blocks=argc==3 ? std::stoi(argv[2]) : 116;
    check(blocks>0,"no blocks");
    std::cout<<"block\tn\tprefix\tsuffix\tinput_runs\tprefix_visited\tcrossings\tlongest"
             <<"\tnonliteral_types\tdict_bytes\tticket_runs\tticket_run_depth\tall_queue_runs"
             <<"\tsuffix_runs\tresidual_runs\tmarked_inside\topen_rows\treduced_open_rows\tactive_tokens\tsingle_marked_cycle\n";
    Counts total;
    for (int i=0;i<blocks;++i) {
        auto prefix=std::filesystem::path(argv[1])/std::to_string(i);
        std::ifstream data(prefix.string()+".L",std::ios::binary), mark(prefix.string()+".primary");
        int primary;
        check(bool(data) && bool(mark>>primary),"missing column or primary");
        Column L((std::istreambuf_iterator<char>(data)),{});
        Counts r=run(L,primary);
        total.add(r); r.print(std::to_string(i));
    }
    total.print("total");
    return 0;
} catch (const std::exception &e) {
    std::cerr<<e.what()<<'\n';
    return 1;
}
