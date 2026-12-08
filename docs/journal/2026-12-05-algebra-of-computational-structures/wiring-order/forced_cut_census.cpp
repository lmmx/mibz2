// Finite byte counts only. Link original_column() and rle1() from assembly_open_census.cpp.
// Usage: forced_cut_census open-word-counts.tsv BLOCKS_DIR > by-block.tsv
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <numeric>
#include <queue>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace fs = std::filesystem;
using Bytes = std::vector<unsigned char>;
using Ints = std::vector<int>;
Bytes original_column(const fs::path &, int primary, int limit);
Bytes rle1(const Bytes &);

void insist(bool condition, const char *message) {
    if (!condition) throw std::runtime_error(message);
}

void insist(bool condition, const std::string &message) {
    if (!condition) throw std::runtime_error(message);
}

// At each end, only the longest matching dictionary word can contribute new
// interior cuts. Its strict-interior interval contains those of all suffix matches.
class EndMatches {
    struct Node {
        std::array<int, 256> next{};
        int longest = 0;
        int fail = 0;
    };
    std::vector<Node> states{1};
    int longest_word = 0;

public:
    explicit EndMatches(const std::set<std::string> &words) {
        for (const auto &word : words) {
            insist(!word.empty(), "empty dictionary word");
            int s = 0;
            for (unsigned char c : word) {
                if (!states[s].next[c]) {
                    const int index = static_cast<int>(states.size());
                    states[s].next[c] = index;
                    states.emplace_back();
                }
                s = states[s].next[c];
            }
            states[s].longest = static_cast<int>(word.size());
            longest_word = std::max(longest_word, states[s].longest);
        }
        std::queue<int> pending;
        for (int s : states.front().next) if (s) pending.push(s);
        while (!pending.empty()) {
            const int s = pending.front();
            pending.pop();
            const int fail = states[s].fail;
            states[s].longest = std::max(states[s].longest, states[fail].longest);
            for (int c = 0; c < 256; ++c) {
                int &arc = states[s].next[c];
                if (arc) {
                    states[arc].fail = states[fail].next[c];
                    pending.push(arc);
                } else {
                    arc = states[fail].next[c];
                }
            }
        }
    }

    // Cut i follows byte i-1; n is the cut before byte zero. Warming with the
    // final L-1 bytes lets the first end match wraparound words of length <= L.
    Bytes uncovered(const Bytes &text) const {
        const int n = static_cast<int>(text.size());
        insist(longest_word >= 1 && longest_word <= n, "invalid cyclic dictionary");
        Ints diff(n + 2, 0);
        int s = 0;
        for (int i = n - longest_word + 1; i < n; ++i) s = states[s].next[text[i]];
        auto cover = [&](int first, int last) {
            if (first > last) return;
            ++diff[first];
            --diff[last + 1];
        };
        for (int end = 1; end <= n; ++end) {
            s = states[s].next[text[end - 1]];
            const int length = states[s].longest;
            if (length < 2) continue;
            const int first = end - length + 1;
            if (first <= 0) cover(first + n, n);
            cover(std::max(first, 1), end - 1);
        }
        Bytes forced(n + 1, 0);
        int coverage = 0;
        for (int cut = 1; cut <= n; ++cut) {
            coverage += diff[cut];
            forced[cut] = coverage == 0;
        }
        forced[0] = forced[n];
        return forced;
    }

};

class Decreasing {
    Ints tails;
public:
    int push(unsigned char key) {
        const int value = -int(key);
        auto it = std::lower_bound(tails.begin(), tails.end(), value);
        if (it == tails.end()) tails.push_back(value);
        else *it = value;
        return size();
    }
    int size() const { return static_cast<int>(tails.size()); }
    void clear() { tails.clear(); }
};

struct SegmentStats {
    int terminals = 0;
    Decreasing all, cut4, cut16;
    int witnesses4 = 0, witnesses16 = 0;
    void push(unsigned char key) {
        ++terminals;
        all.push(key);
        if (cut4.push(key) > 4) {
            ++witnesses4;
            cut4.clear();
        }
        if (cut16.push(key) > 16) {
            ++witnesses16;
            cut16.clear();
        }
    }
};

class Covers {
    std::array<unsigned, 256> mask{};
    unsigned want = 0;
    unsigned seen = 0;
    int alphabet_size = 0;
    int windows = 0;

public:
    explicit Covers(const std::string &alphabet) : alphabet_size(alphabet.size()) {
        insist(alphabet_size > 0 && alphabet_size < 32, "window mask width");
        for (int i = 0; i < alphabet_size; ++i) {
            const auto key = static_cast<unsigned char>(alphabet[i]);
            insist(mask[key] == 0, "repeated alphabet byte");
            mask[key] = 1U << i;
            want |= mask[key];
        }
    }

    void push(unsigned char key) {
        seen |= mask[key];
        if (seen == want) {
            ++windows;
            seen = 0;
        }
    }
    int count() const { return windows; }
    int groups() const { return windows / alphabet_size; }
};

struct CoverStats {
    int windows = 0, groups = 0, qualifying_segments = 0;
    void add(const Covers &s) {
        windows += s.count();
        groups += s.groups();
        qualifying_segments += s.groups() > 0;
    }
    void write() const { std::cout << '\t' << windows << '\t' << groups << '\t' << qualifying_segments; }
};

struct Stats {
    int terminals = 0, width_sum = 0, width_max = 0, segments_gt4 = 0, segments_gt16 = 0;
    int witnesses4 = 0, witnesses16 = 0;

    void add(const SegmentStats &s) {
        terminals += s.terminals;
        const int width = s.all.size();
        width_sum += width;
        width_max = std::max(width_max, width);
        segments_gt4 += width > 4;
        segments_gt16 += width > 16;
        witnesses4 += s.witnesses4;
        witnesses16 += s.witnesses16;
    }
    void write() const {
        std::cout << '\t' << terminals << '\t' << width_sum << '\t' << width_max
                  << '\t' << segments_gt4 << '\t' << segments_gt16
                  << '\t' << witnesses4 << '\t' << witnesses16;
    }
};

struct Prior { int n, m, words; };
using Ledger = std::map<std::string, Prior>;

Ledger load_prior(const fs::path &path) {
    std::ifstream in(path);
    std::string line;
    insist(bool(std::getline(in, line)) && line.find("block\tadmitted\tn\tm\twords\t") == 0,
           "wrong prior ledger");
    Ledger prior;
    while (std::getline(in, line)) {
        std::istringstream cells(line);
        Prior row{};
        int admitted;
        std::string id;
        insist(bool(cells >> id >> admitted >> row.n >> row.m >> row.words) && admitted == 1,
               "bad prior row");
        insist(prior.emplace(id, row).second, "duplicate prior id");
    }
    return prior;
}

void count_block(const fs::path &path, const Ledger &prior, std::set<std::string> &accepted) {
    const std::string id = path.stem().string();
    std::ifstream f(path, std::ios::binary);
    std::array<unsigned char, 4> header{};
    f.read(reinterpret_cast<char *>(header.data()), header.size());
    insist(f.good() && !header[3], "bad primary header");
    const int primary = header[0] | (int(header[1]) << 8) | (int(header[2]) << 16);
    Bytes decoded{std::istreambuf_iterator<char>(f), {}};
    const Bytes text = rle1(decoded);
    fs::path coded = path;
    const Bytes last = original_column(coded.replace_extension(".coded"), primary, 900000);
    const int n = static_cast<int>(last.size());
    insist(n == int(text.size()) && primary < n, "bad size or mark");
    Bytes keep(n, 0);
    keep[primary] = 1;
    int records = 0, strips = 0;
    for (int a = 0; a < n;) {
        int b = a + 1;
        while (b < n && last[b] == last[a]) ++b;
        records += (b - a + 126) / 127;
        if (b - a <= 16) std::fill(keep.begin() + a, keep.begin() + b, 1);
        else if (a <= primary && primary < b) strips += (a < primary) + (primary + 1 < b);
        else ++strips;
        a = b;
    }
    const int m = std::accumulate(keep.begin(), keep.end(), 0);
    const bool admitted = records * 64 >= n && records * 100 < 21 * n &&
        (records * 10 < n || (m <= 256000 && m * 100 <= 27 * n && strips <= 16384));
    const auto ref = prior.find(id);
    insist(admitted == (ref != prior.end()), "Open admission disagrees: " + id);
    if (!admitted) return;
    insist(m >= 16 && ref->second.n == n && ref->second.m == m, "prior n/m mismatch");
    insist(accepted.insert(id).second, "duplicate block id");
    std::array<int, 256> count{}, cursor{};
    for (auto c : last) ++count[c];
    std::exclusive_scan(count.begin(), count.end(), cursor.begin(), 0);
    Ints next(n);
    for (int i = 0; i < n; ++i) next[cursor[last[i]]++] = i;
    Ints retained_rank(n, -1);
    int rank = 0;
    for (int i = 0; i < n; ++i) if (keep[i]) retained_rank[i] = rank++;
    std::set<int> anchor_ranks;
    for (int k = 0; k < 16; ++k)
        anchor_ranks.insert((retained_rank[primary] + k * m / 16) % m);
    insist(anchor_ranks.size() == 16, "anchors repeat");
    std::set<std::string> words;
    Ints boundaries{0};
    Bytes native_ends(n + 1, 0);
    int row = primary, begin_word = 0;
    for (int end = 1; end <= n; ++end) {
        row = next[row];
        insist(last[row] == text[end - 1], "marked lap differs from independently decoded bytes");
        insist((row == primary) == (end == n), "admitted block lacks full marked lap");
        if (keep[row]) {
            words.emplace(text.begin() + begin_word, text.begin() + end);
            native_ends[end] = 1;
            begin_word = end;
            if (anchor_ranks.count(retained_rank[row])) boundaries.push_back(end);
        }
    }
    insist(boundaries.size() == 17 && boundaries.back() == n && begin_word == n,
           "marked lap missed anchor");
    insist(int(words.size()) == ref->second.words, "prior dictionary size mismatch");
    EndMatches match(words);
    const Bytes holes = match.uncovered(text);
    Stats native, forced;
    CoverStats a5, a17;
    for (int s = 0; s < 16; ++s) {
        const int begin = boundaries[s], end = boundaries[s + 1];
        Covers digit5("01234"), hex17("-0123456789abcdef");
        SegmentStats native_segment, forced_segment;
        for (int i = begin + 1; i <= end; ++i) {
            const auto key = text[i - 1];
            if (native_ends[i]) native_segment.push(key);
            if (holes[i]) {
                insist(native_ends[i], "forced cut absent in native parse");
                forced_segment.push(key);
                digit5.push(key);
                hex17.push(key);
            }
        }
        insist(forced_segment.all.size() <= native_segment.all.size(), "invalid forced width");
        a5.add(digit5);
        a17.add(hex17);
        native.add(native_segment);
        forced.add(forced_segment);
    }
    insist(native.terminals == m, "retained terminal count differs");
    std::cout << id << '\t' << n << '\t' << decoded.size() << '\t' << words.size() << "\t16";
    native.write();
    forced.write();
    a5.write();
    a17.write();
    std::cout << '\n';
}

void selfcheck() {
    // Compare circular AC against all words at every start. Include length-one
    // words, wrapping matches, proper suffixes and overlaps on repeated bytes.
    for (const Bytes &text : std::vector<Bytes>{{'a'},{'a','b'},{'a','b','a','b','c','a','b','a','a'}}) {
        std::set<std::string> words{"a","b"};
        for (const std::string w : {"aa","ab","aba","bc","caba","baaa"})
            if (w.size() <= text.size()) words.insert(w);
        Bytes brute(text.size() + 1, 1);
        for (unsigned i = 0; i < text.size(); ++i) {
            for (const auto &w : words) {
                bool matched = true;
                for (unsigned j = 0; j < w.size(); ++j)
                    matched &= static_cast<unsigned char>(w[j]) == text[(i + j) % text.size()];
                if (matched)
                    for (unsigned j = 1; j < w.size(); ++j) {
                        const unsigned cut = (i + j) % text.size();
                        brute[cut ? cut : text.size()] = 0;
                    }
            }
        }
        brute[0] = brute.back();
        insist(brute == EndMatches(words).uncovered(text), "cyclic interior-union selfcheck failed");
    }
    Covers triples("abc");
    for (unsigned char c : std::string("xccb-aab-xcbcaacb")) triples.push(c);
    insist(triples.count() == 4 && triples.groups() == 1, "cover selfcheck failed");
    const Bytes keys{4,4,1,2,3,0,2,1,1,0};
    Decreasing width;
    int literal = 0;
    for (unsigned mask = 0; mask < (1U << keys.size()); ++mask) {
        int last = 256, len = 0;
        bool descending = true;
        for (unsigned j = 0; j < keys.size(); ++j) if ((mask >> j) & 1U) {
            descending &= last > keys[j];
            last = keys[j];
            ++len;
        }
        if (descending) literal = std::max(literal, len);
    }
    for (auto b : keys) width.push(b);
    insist(width.size() == literal, "LDS selfcheck failed");
    SegmentStats blocks;
    for (int k = 0; k < 2; ++k)
        for (int b = 16; b >= 0; --b) blocks.push(static_cast<unsigned char>(b));
    insist(blocks.witnesses4 == 6 && blocks.witnesses16 == 2, "witness selfcheck failed");
}

int main(int argc, char **argv) {
    selfcheck();
    if (argc == 2 && std::string(argv[1]) == "--selfcheck") return 0;
    insist(argc == 3, "usage: forced_cut_census open-word-counts.tsv BLOCKS_DIR");
    const Ledger prior = load_prior(argv[1]);
    std::vector<fs::path> blocks;
    for (const auto &entry : fs::directory_iterator(argv[2]))
        if (entry.path().extension() == ".block") blocks.push_back(entry.path());
    std::sort(blocks.begin(), blocks.end());
    insist(blocks.size() == 431 && prior.size() == 233, "incomplete Wikidata inputs");
    std::cout << "block\tpre_rle1_bytes\tdecoded_bytes\twords\tsegments";
    for (const auto *name : {"native", "forced"})
        for (const auto *field : {"terminals","width_sum","width_max","segments_gt4",
                                   "segments_gt16","witnesses4","witnesses16"})
            std::cout << '\t' << name << '_' << field;
    for (const auto *alphabet : {"A5", "A17"})
        for (const auto *field : {"windows","witness_groups","segments_with_group"})
            std::cout << '\t' << alphabet << '_' << field;
    std::cout << '\n';
    std::set<std::string> accepted;
    for (const auto &block : blocks) count_block(block, prior, accepted);
    insist(accepted.size() == prior.size(), "prior id missing");
}
