// Build against the original circular matcher, strict LDS and column decoder.
#pragma once

// The historical checker ends main by implicit return. It is never called
// through its renamed entry point; only its checker and data types are used.
#if defined(__GNUC__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wreturn-type"
#endif
#define main original_census_main
#include "../wiring-order/forced_cut_census.cpp"
#undef main
#if defined(__GNUC__)
#pragma GCC diagnostic pop
#endif

using Dictionary = std::set<std::string>;
using Inventory = std::map<std::string, int>;

unsigned read_u32(std::istream &stream) {
    std::array<unsigned char, 4> bytes{};
    stream.read(reinterpret_cast<char *>(bytes.data()), 4);
    insist(bool(stream), "short u32");
    unsigned result = 0;
    for (int i = 0; i < 4; ++i) result |= unsigned(bytes[i]) << (8 * i);
    return result;
}

Inventory inventory(const fs::path &dir, const std::string &id, int n, bool rules) {
    std::ifstream in(dir / (id + (rules ? ".rules" : ".words")), std::ios::binary);
    std::ifstream counts;
    if (!rules) counts.open(dir / (id + ".counts"), std::ios::binary);
    insist(in.good() && (rules || counts.good()), "missing producer files for " + id);
    Inventory result;
    while (in.peek() != EOF) {
        const unsigned length = read_u32(in);
        insist(length > 0 && length <= unsigned(n), "word outside marked lap");
        std::string word(length, '\0');
        in.read(word.data(), length);
        insist(bool(in), "truncated spelling");
        const unsigned count = rules ? 1 : read_u32(counts);
        insist(count > 0 && count <= unsigned(n), "bad multiplicity");
        insist(result.emplace(word, int(count)).second, "duplicate inventory word");
    }
    insist(rules || counts.peek() == EOF, "trailing multiplicities");
    return result;
}

struct Lap {
    Bytes text;
    Ints cuts{0};
    Dictionary native, pairs, extended, rules;
    int returns;

    Dictionary all_words() const {
        auto result = native;
        for (const auto *additional : {&extended, &pairs, &rules})
            result.insert(additional->begin(), additional->end());
        return result;
    }
};

Lap recover(const fs::path &dir, const fs::path &producer, const std::string &id, Prior prior) {
    std::ifstream in(dir / (id + ".block"), std::ios::binary);
    const int mark = read_u32(in);
    Bytes decoded{std::istreambuf_iterator<char>(in), {}};
    Lap lap;
    lap.text = rle1(decoded);
    const Bytes last = original_column(dir / (id + ".coded"), mark, 900000);
    const int n = int(last.size());
    insist(n == prior.n && n == int(lap.text.size()) && 0 <= mark && mark < n, "invalid block");
    Ints rank(n, -1);
    int m = 0;
    for (int start = 0; start < n;) {
        int stop = start + 1;
        while (stop < n && last[stop] == last[start]) ++stop;
        for (int row = start; row < stop; ++row)
            if (stop - start <= 16 || row == mark) rank[row] = m++;
        start = stop;
    }
    insist(m == prior.m && m >= 16, "retained rank mismatch");
    lap.returns = m;
    std::set<int> anchor;
    for (int i = 0; i < 16; ++i) anchor.insert((rank[mark] + i * m / 16) % m);

    std::array<int, 256> count{}, cursor{};
    for (auto c : last) ++count[c];
    std::exclusive_scan(count.begin(), count.end(), cursor.begin(), 0);
    Ints fl(n);
    for (int row = 0; row < n; ++row) fl[cursor[last[row]]++] = row;

    // The producer's B2 alphabet in run order. The histogram is already
    // maintained in Runs. Intersect each L run with each occupied F bucket.
    int bucket = 0, bucket_end = count[0];
    for (int i = 0; i < n;) {
        int run_end = i + 1;
        while (run_end < n && last[run_end] == last[i]) ++run_end;
        do {
            while (bucket_end == i) bucket_end += count.at(++bucket);
            lap.pairs.insert({char(last[i]), char(bucket)});
            i = std::min(run_end, bucket_end);
        } while (i < run_end);
    }

    Inventory observed;
    Dictionary cyclic_pairs;
    int source = mark, start = 0, row = mark;
    for (int end = 1; end <= n; ++end) {
        row = fl[row];
        insist(last[row] == lap.text[end - 1] && (row == mark) == (end == n), "marked lap");
        cyclic_pairs.insert({char(lap.text[(n + end - 2) % n]), char(last[row])});
        if (rank[row] < 0) continue;
        const std::string q(lap.text.begin() + start, lap.text.begin() + end);
        lap.native.insert(q);
        ++observed[char(last[source]) + q];
        if (anchor.count(rank[row])) lap.cuts.push_back(end);
        source = row;
        start = end;
    }
    insist(lap.pairs == cyclic_pairs, "L/F sweep differs from cyclic byte pairs");
    insist(int(lap.native.size()) == prior.words && lap.cuts.size() == 17 &&
           lap.cuts.back() == n, "native control");
    const Inventory actual = inventory(producer, id, n, false);
    insist(actual == observed, "producer inventory differs from marked lap on " + id);
    for (const auto &entry : actual) lap.extended.insert(entry.first);
    for (const auto &entry : inventory(producer, id, n, true)) lap.rules.insert(entry.first);
    return lap;
}
