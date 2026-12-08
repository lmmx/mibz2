// Reuse the pinned block reader, admission ledger and circular dictionary matcher.
#define main wiring_order_census_entry
#include "../wiring-order/forced_cut_census.cpp"
#undef main

namespace {
constexpr std::array<int, 4> fragments{1, 16, 64, 256};
constexpr std::array<int, 4> windows{0, 64, 256, 4096};
using Four = std::array<int, 4>;

struct Limits {
    Four pending{}, pieces{};
    int witness = -1;
    int low = 0;
    int covered = 0;
};

// Process only compulsory ends. At a bucket boundary, active sites are all
// the arrived ends. Maintain a histogram of their circular run lengths.
class Runs {
    Ints parent, length;
    std::map<int, int, std::greater<int>> histogram;

    int root(int i) {
        while (i != parent[i]) {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        return i;
    }
    void remove_size(int size) {
        auto it = histogram.find(size);
        insist(it != histogram.end(), "missing component");
        if (--it->second == 0) histogram.erase(it);
    }
    void join(int i, int j) {
        if (parent[j] < 0) return;
        i = root(i);
        j = root(j);
        if (i == j) return;
        if (length[i] < length[j]) std::swap(i, j);
        remove_size(length[i]);
        remove_size(length[j]);
        parent[j] = i;
        length[i] += length[j];
        ++histogram[length[i]];
    }
public:
    int low = 0;
    explicit Runs(int n) : parent(n, -1), length(n, 1) {}
    void arrive(int i) {
        int n = int(parent.size());
        parent[i] = i;
        ++histogram[1];
        ++low;
        join(i, i ? i - 1 : n - 1);
        join(i, i + 1 == n ? 0 : i + 1);
    }
    void accumulate(int key, Limits &out) const {
        int seen = 0, weight = 0;
        Four best{}, need{};
        for (auto [size, count] : histogram) {
            for (unsigned j = 0; j < fragments.size(); ++j) {
                best[j] += size * std::clamp(fragments[j] - seen, 0, count);
                const int deficit = std::max(0, low - windows[j] - weight);
                need[j] += std::min(count, (deficit + size - 1) / size);
            }
            seen += count;
            weight += size * count;
        }
        insist(weight == low, "missing active end");
        if (out.witness < 0 || low - best[1] > out.pending[1]) {
            out.witness = key;
            out.low = low;
            out.covered = best[1];
        }
        for (unsigned j = 0; j < fragments.size(); ++j) {
            out.pending[j] = std::max(out.pending[j], low - best[j]);
            out.pieces[j] = std::max(out.pieces[j], need[j]);
        }
    }
};

#ifdef VERIFY_SWEEP
#include "check_sweep.hpp"
using Sweep = DirectRuns;
#else
using Sweep = Runs;
#endif

void census(const fs::path &blocks, const std::string &id, const Prior &row,
            int expected_ends) {
    fs::path file = blocks / (id + ".block");
    std::ifstream input(file, std::ios::binary);
    std::array<unsigned char, 4> header{};
    input.read(reinterpret_cast<char *>(header.data()), header.size());
    int primary = header[0] | (int(header[1]) << 8) | (int(header[2]) << 16);
    insist(input.good() && header[3] == 0 && primary < row.n, "bad header");
    const Bytes decoded{std::istreambuf_iterator<char>(input), {}};
    const Bytes text = rle1(decoded);
    const Bytes last = original_column(file.replace_extension(".coded"), primary, 900000);
    const int n = int(last.size());
    insist(n == int(text.size()) && n == row.n, "wrong size");
    Bytes keep(n, 0);
    for (int i = 0, j; i < n; i = j) {
        for (j = i + 1; j < n && last[j] == last[i]; ++j) {}
        if (j - i <= 16) std::fill(keep.begin() + i, keep.begin() + j, 1);
    }
    keep[primary] = 1;
    insist(std::accumulate(keep.begin(), keep.end(), 0) == row.m, "wrong retained count");
    std::array<int, 256> counts{}, cursor{};
    for (auto c : last) ++counts[c];
    std::exclusive_scan(counts.begin(), counts.end(), cursor.begin(), 0);
    Ints next(n);
    for (int i = 0; i < n; ++i) next[cursor[last[i]]++] = i;
    std::set<std::string> dictionary;
    int at = primary, start = 0;
    for (int i = 0; i < n; ++i) {
        at = next[at];
        insist(last[at] == text[i] && (at == primary) == (i + 1 == n), "lap differs");
        if (keep[at]) {
            dictionary.emplace(text.begin() + start, text.begin() + i + 1);
            start = i + 1;
        }
    }
    insist(int(dictionary.size()) == row.words && start == n, "wrong vocabulary");
    const Bytes forced = EndMatches(dictionary).uncovered(text);
    std::array<Ints, 256> by_byte;
    int sites = 0;
    for (int i = 0; i < n; ++i) if (forced[i + 1]) by_byte[text[i]].push_back(sites++);
    insist(sites == expected_ends && sites > 0, "prior compulsory count disagrees");
    Sweep runs(sites);
    Limits result;
    for (int b = 0; b < 256; ++b) {
        for (int pos : by_byte[b]) runs.arrive(pos);
        runs.accumulate(b, result);
    }
    std::cout << id << '\t' << sites;
    for (int v : result.pending) std::cout << '\t' << v;
    for (int v : result.pieces) std::cout << '\t' << v;
    std::cout << '\t' << result.witness << '\t' << result.low << '\t' << result.covered << '\n';
}
}  // namespace

int main(int argc, char **argv) {
    insist(argc == 4, "usage: patch_census open-word-counts.tsv wiring-order/by-block.tsv BLOCKS_DIR");
    const auto prior = load_prior(argv[1]);
    std::ifstream ledger(argv[2]);
    std::string line;
    insist(bool(std::getline(ledger, line)), "missing prior census header");
    std::istringstream header(line);
    std::vector<std::string> fields{std::istream_iterator<std::string>(header), {}};
    const auto found = std::find(fields.begin(), fields.end(), "forced_terminals");
    insist(found != fields.end(), "missing forced_terminals column");
    const int column = int(found - fields.begin());
    std::set<std::string> checked;
    std::cout << "block\tforced";
    for (int f : fragments) std::cout << "\tpending_f" << f;
    for (int w : windows) std::cout << "\tpieces_w" << w;
    std::cout << "\tfirst_byte_f16\tarrived_at_witness\tcovered_by_16\n";
    while (std::getline(ledger, line)) {
        std::istringstream cells(line);
        std::string id;
        int value = -1;
        cells >> id;
        for (int i = 1; i <= column; ++i) insist(bool(cells >> value), "bad prior row");
        insist(checked.insert(id).second, "duplicate prior block");
        census(argv[3], id, prior.at(id), value);
    }
    insist(checked.size() == 233 && checked.size() == prior.size(), "incomplete census");
}
