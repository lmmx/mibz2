// Exact two-byte Open macros from a stable bucket pass and interval intersections.
// c++ -std=c++17 -O3 run_pairs.cpp -o run_pairs
// run_pairs LAST_COLUMN PRIMARY ONE_USE_ROW_FLAGS [--retained-ranks]
#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>
#include <stdexcept>
#include <vector>

using Bytes = std::vector<unsigned char>;
struct Strip { int from, to, width, byte; bool keep_image; };
struct Pair { int from, to, width, first, second; };

Bytes load(const char* file) {
    std::ifstream input(file, std::ios::binary);
    if (!input) throw std::runtime_error("cannot open input");
    return Bytes(std::istreambuf_iterator<char>(input), {});
}

int main(int argc, char** argv) {
    bool retained_ranks = argc == 5 && std::string(argv[4]) == "--retained-ranks";
    if (argc != 4 && !retained_ranks) throw std::runtime_error("expected L PRIMARY ONE_USE_FLAGS [--retained-ranks]");
    const auto l = load(argv[1]), skip = load(argv[3]);
    const int n = l.size(), mark = std::stoi(argv[2]);
    if (n < 1 || skip.size() != l.size() || mark < 0 || mark >= n)
        throw std::runtime_error("invalid block");
    std::array<int,256> base{}, seen{};
    for (int ch : l) ++base[ch];
    int prefix = 0;
    for (int& count : base) {
        int width=count;
        count=prefix;
        prefix+=width;
    }
    std::vector<Strip> strips;  // In image order
    std::array<std::vector<int>,256> by_byte;
    auto append = [&](int lo, int hi, bool keep) {
        if (lo == hi) return;
        int ch=l[lo];
        by_byte[ch].push_back(strips.size());
        strips.push_back({base[ch]+seen[ch],lo,hi-lo,ch,keep});
        seen[ch]+=hi-lo;
    };
    int runs=0;
    for (int lo=0; lo<n;) {
        int hi=lo+1;
        while (hi<n && l[lo]==l[hi]) ++hi;
        ++runs;
        if (hi-lo>16 && lo<=mark && mark<hi) {
            append(lo,mark,false); append(mark,mark+1,true); append(mark+1,hi,false);
        } else append(lo,hi,hi-lo<=16);
        lo=hi;
    }
    std::vector<int> kept_before(strips.size());
    int kept_total = 0;
    for (size_t id=0; id<strips.size(); ++id) {
        kept_before[id]=kept_total;
        if (strips[id].keep_image) kept_total+=strips[id].width;
    }
    std::vector<Strip> legs;  // only retained-to-retained unit steps, in source order
    std::vector<std::vector<int>> in_strip(strips.size());
    int ci=0, split_fragments=0;
    for (auto& bucket : by_byte) for (int id : bucket) {
        const Strip& a=strips[id];
        for (int x=a.from; x<a.from+a.width;) {
            const Strip& source=strips[ci];
            int hi=std::min(a.from+a.width,source.to+source.width);
            if (a.keep_image && source.keep_image) {
                in_strip[id].push_back(legs.size());
                int start = retained_ranks ? kept_before[ci]+x-source.to : x;
                int image = (retained_ranks ? kept_before[id] : a.to) + (x-a.from);
                legs.push_back({start,image,hi-x,a.byte,true});
            }
            ++split_fragments;
            x=hi;
            if (x==source.to+source.width) ++ci;
        }
    }
    std::vector<std::vector<Pair>> subdivided(legs.size());
    size_t j=0;
    int comparisons=0;
    for (auto& group : in_strip) for (int id : group) {
        const Strip& a=legs[id];
        while (j<legs.size() && legs[j].from+legs[j].width<=a.to) ++j;
        for (size_t h=j; h<legs.size() && legs[h].from<a.to+a.width; ++h) {
            const Strip& b=legs[h];
            int lo=std::max(a.to,b.from), hi=std::min(a.to+a.width,b.from+b.width);
            if (hi<=lo) throw std::logic_error("disordered interval join");
            subdivided[id].push_back({a.from+(lo-a.to),b.to+(lo-b.from),hi-lo,a.byte,b.byte});
            ++comparisons;
        }
    }
    std::vector<Pair> macros;  // coalesce adjacent equal-payload translations
    for (auto& group : subdivided) for (auto p : group) {
        if (!macros.empty()) {
            auto& last=macros.back();
            if (last.from+last.width==p.from && last.to+last.width==p.to &&
                last.first==p.first && last.second==p.second) {
                last.width+=p.width;
                continue;
            }
        }
        macros.push_back(p);
    }

    // Independent audit only. Neither occurrence labels nor this dense psi enters the join.
    std::vector<int> psi(n);
    Bytes keep(n), f(n);
    auto cursor=base;
    for (int i=0; i<n; ++i) {
        int src=cursor[l[i]]++;
        psi[src]=i; f[src]=l[i];
    }
    for (auto& a:strips)
        std::fill(keep.begin()+a.to,keep.begin()+a.to+a.width,a.keep_image);
    std::vector<int> absolute;
    for (int i=0; i<n; ++i)
        if (!retained_ranks || keep[i]) absolute.push_back(i);
    int singles=0, starts=0, interior=0;
    std::vector<int> destination(n,-1), width(n);
    for (auto& p:macros) {
        singles+=p.width==1;
        for (int d=0; d<p.width; ++d) {
            int i=absolute[p.from+d], mid=psi[i], dest=psi[mid];
            if (absolute[p.to+d]!=dest || f[i]!=p.first || f[mid]!=p.second || destination[i]>=0)
                throw std::logic_error("rank or spelling mismatch");
            destination[i]=dest; width[i]=p.width; ++starts;
            interior+=skip[i] && skip[mid];
        }
    }
    for (int i=0; i<n; ++i)
        if ((destination[i]>=0) != bool(keep[i] && keep[psi[i]] && keep[psi[psi[i]]]))
            throw std::logic_error("incomplete or spurious macro");
    std::cout << "threshold rows runs split_fragments kept_legs join_pieces records singleton_records "
                 "eligible_starts eligible_both_skip paid_visits macro_hits hidden_skip wholly_skip_hits\n";
    for (int threshold : {1,2,4,8,16,32}) {
        int records=0, eligible=0, both_skip=0;
        for (const auto& p : macros) {
            if (p.width < threshold) continue;
            ++records;
            eligible+=p.width;
            for (int d=0; d<p.width; ++d) {
                int x=absolute[p.from+d];
                both_skip+=skip[x] && skip[psi[x]];
            }
        }
        int i=mark, visits=0, hits=0, hidden_skip=0, wholly_skip=0;
        for (int pos=0; pos<n;) {
            if (!keep[i]) throw std::logic_error("unexpected unretained start");
            ++visits;
            if (width[i]>=threshold && n-pos>=2) {
                ++hits;
                hidden_skip+=skip[psi[i]]!=0;
                wholly_skip+=skip[i] && skip[psi[i]];
                i=destination[i]; pos+=2;
            } else {
                do { i=psi[i]; ++pos; } while (pos<n && !keep[i]);
            }
        }
        if (i!=mark || visits+hits!=std::count(keep.begin(),keep.end(),1))
            throw std::logic_error("census expects one primitive marked cycle");
        if (threshold==1 && (starts!=eligible || interior!=both_skip))
            throw std::logic_error("coverage error");
        std::cout << threshold << ' ' << n << ' ' << runs << ' ' << split_fragments << ' '
                  << legs.size() << ' ' << comparisons << ' ' << records << ' '
                  << (threshold==1 ? singles : 0) << ' ' << eligible << ' ' << both_skip << ' '
                  << visits << ' ' << hits << ' ' << hidden_skip << ' ' << wholly_skip << '\n';
    }
}
