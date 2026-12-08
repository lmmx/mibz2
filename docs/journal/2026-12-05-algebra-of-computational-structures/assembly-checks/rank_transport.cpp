// Run-length interval refinement, two-step rank transfers and an independent orbit audit.
// Build: c++ -O3 -std=c++17 rank_transport.cpp -o rank_transport
// Run: rank_transport LAST_COLUMN PRIMARY ONE_USE_ROW_FLAGS MAX_ORDER
#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
struct Run { int ch, lo, hi; };
struct Node { int lo, hi, suffix, prefix, ch; };

Bytes read_file(const char* path) {
    std::ifstream in(path, std::ios::binary);
    if (!in) throw std::runtime_error("cannot read input");
    return Bytes(std::istreambuf_iterator<char>(in), {});
}

struct Column {
    std::vector<Run> runs;
    std::array<int,256> base{};
    int mark;
    explicit Column(const Bytes& l, int primary) : mark(primary) {
        for (int i = 0; i < int(l.size());) {
            int j = i + 1;
            while (j < int(l.size()) && l[i] == l[j]) ++j;
            runs.push_back({l[i], i, j});
            base[l[i]] += j-i;
            i = j;
        }
        int offset = 0;
        for (int& count : base) {
            int width = count;
            count = offset;
            offset += width;
        }
    }

    std::vector<Node> extend(const std::vector<Node>& level, long long& fragments) const {
        auto cursor = base;
        std::array<std::vector<Node>,256> bins;
        std::array<int,256> hits{};
        std::vector<int> seen;
        int ri = 0;
        for (int i = 0; i < int(level.size()); ++i) {
            for (int pos = level[i].lo; pos < level[i].hi;) {
                const auto& run = runs.at(ri);
                int end = std::min(run.hi, level[i].hi);
                if (hits[run.ch] == 0) seen.push_back(run.ch);
                hits[run.ch] += end-pos;
                ++fragments;
                pos = end;
                if (pos == run.hi) ++ri;
            }
            for (int ch : seen) {
                bins[ch].push_back({cursor[ch], cursor[ch]+hits[ch], i, -1, ch});
                cursor[ch] += hits[ch];
                hits[ch] = 0;
            }
            seen.clear();
        }
        int prefix = 0;
        std::vector<Node> result;
        for (auto& bin : bins)
            for (Node child : bin) {
                while (child.lo >= level.at(prefix).hi) ++prefix;
                if (child.hi > level[prefix].hi) throw std::logic_error("crossed prefix");
                child.prefix = prefix;
                result.push_back(child);
            }
        return result;
    }

    Bytes whole(const std::vector<Node>& nodes) const {
        Bytes kept(nodes.size(), 1);
        int ri = 0;
        for (int i = 0; i < int(nodes.size()); ++i) {
            for (int pos = nodes[i].lo; pos < nodes[i].hi;) {
                const auto& run = runs[ri];
                int end = std::min(nodes[i].hi, run.hi);
                if (run.hi-run.lo > 16 && !(end == pos+1 && pos == mark))
                    kept[i] = 0;
                pos = end;
                if (end == run.hi) ++ri;
            }
        }
        return kept;
    }
};

int main(int argc, char** argv) {
    if (argc != 5) {
        std::cerr << "expected LAST_COLUMN PRIMARY ONE_USE_ROW_FLAGS MAX_ORDER\n";
        return 2;
    }
    auto l = read_file(argv[1]), one = read_file(argv[3]);
    int n = l.size(), primary = std::stoi(argv[2]), max_k = std::stoi(argv[4]);
    if (one.size() != l.size() || primary < 0 || primary >= n || max_k < 1)
        throw std::runtime_error("bad block");
    Column column(l, primary);
    // These dense arrays are used only to audit macro outputs and count overlapping events.
    std::vector<int> psi(n);
    Bytes f(n);
    auto next = column.base;
    for (int j = 0; j < n; ++j) {
        int i = next[l[j]]++;
        psi[i] = j;
        f[i] = l[j];
    }
    long long fragments = 0;
    std::vector<Node> root{{0,n,0,0,-1}};
    auto level = column.extend(root, fragments);
    std::cout << "k contexts fragments_cumulative records starts one_use_starts interior_one_use_pairs disjoint_interior_one_use\n";
    for (int k=1; k<=max_k; ++k) {
        auto finer = column.extend(level, fragments);
        std::vector<int> succ(level.size(), -1), indeg(level.size()), outdeg(level.size());
        for (auto& edge : finer) {
            succ[edge.prefix] = edge.suffix;
            ++indeg[edge.suffix];
            ++outdeg[edge.prefix];
        }
        auto kept = column.whole(level);
        std::vector<int> transfer(level.size(), -1);
        for (int i = 0; i < int(level.size()); ++i)
            if (outdeg[i] == 1 && indeg[succ[i]] == 1 && kept[i]
                && kept[succ[i]]) transfer[i] = succ[i];
        int records = 0, starts = 0, one_starts = 0, interior = 0;
        Bytes eligible(n);
        for (int i = 0; i < int(level.size()); ++i) {
            int j = transfer[i];
            if (j < 0 || transfer[j] < 0) continue;
            auto& src = level[i];
            auto& mid = level[j];
            auto& dst = level[transfer[j]];
            ++records;
            for (int d = 0; d < src.hi-src.lo; ++d) {
                int row = src.lo+d;
                if (psi[row] != mid.lo+d || psi[psi[row]] != dst.lo+d ||
                    f[row] != src.ch || f[psi[row]] != mid.ch)
                    throw std::logic_error("rank or payload mismatch");
                ++starts;
                one_starts += bool(one[row]);
                if (one[row] && one[mid.lo+d]) {
                    ++interior;
                    eligible[row] = 1;
                }
            }
        }
        // Maximum matching of eligible edges on a cycle. Start at a missing edge, if any.
        int broken = std::find(eligible.begin(), eligible.end(), 0) - eligible.begin();
        int disjoint = 0;
        if (broken == n) disjoint = n/2;
        else {
            int row = psi[broken], consecutive = 0, scanned = 0;
            while (row != broken) {
                if (++scanned >= n) throw std::logic_error("invalid marked orbit");
                if (eligible[row]) {
                    ++consecutive;
                } else {
                    disjoint += (consecutive+1)/2;
                    consecutive = 0;
                }
                row = psi[row];
            }
            if (scanned != n-1) throw std::runtime_error("census expects a primitive block");
            disjoint += (consecutive+1)/2;
        }
        std::cout << k << ' ' << level.size() << ' ' << fragments << ' ' << records << ' '
                  << starts << ' ' << one_starts << ' ' << interior << ' ' << disjoint << '\n';
        level = std::move(finer);
    }
}
