// Compile with the original_column and rle1 routines from assembly_open_census.cpp.
// Input: one .block/.coded pair per original bzip2 block, from assembly_open_prepare.py.
// Output: one TSV record per lane block in the frozen Wikidata census, without timing.
#include "open_word_routing.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <map>
#include <numeric>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Count = std::int64_t;
Bytes original_column(const std::filesystem::path &, int primary, int n);
Bytes rle1(const Bytes &);

void verify(bool ok, const char *message) {
    if (!ok) throw std::runtime_error(message);
}

struct Counts {
    Count blocks = 0, n = 0, m = 0, words = 0, word_bytes = 0, max_word = 0;
    Count ambiguous_words = 0, mask_bits = 0, mask_bytes = 0;
    Count column_bits = 0, column_bytes = 0;
    Count mixed_groups = 0, mixed_bits = 0, mixed_bytes = 0;
    Count mask_chunks_256 = 0, packed_rank_bytes = 0, packed_index_bytes = 0;
    open_word_routing::ProbeCounts probes{};
    long double log_choose = 0;

    void print(const std::string &label) const {
        std::cout << label << '\t' << blocks << '\t' << n << '\t' << m << '\t'
                  << words << '\t' << word_bytes << '\t' << max_word << '\t'
                  << ambiguous_words << '\t' << mask_bits << '\t' << mask_bytes
                  << '\t' << column_bits << '\t' << column_bytes << '\t'
                  << mixed_groups << '\t' << mixed_bits << '\t' << mixed_bytes << '\t'
                  << mask_chunks_256 << '\t' << packed_rank_bytes << '\t' << packed_index_bytes << '\t'
                  << probes.child_search_probes << '\t' << probes.rank_probes << '\t'
                  << probes.preceding_mask_bytes << '\t'
                  << std::fixed << std::setprecision(9) << log_choose << '\n';
    }
};

Counts count_block(const std::filesystem::path &file) {
    std::ifstream f(file, std::ios::binary);
    std::array<unsigned char, 4> head{};
    f.read(reinterpret_cast<char *>(head.data()), head.size());
    verify(bool(f), "missing block header");
    const int primary = head[0] + 256 * head[1] + 65536 * head[2]; // bzip2's 24-bit primary
    verify(head[3] == 0, "invalid primary");
    const Bytes decoded{std::istreambuf_iterator<char>(f), {}};
    const Bytes expected = rle1(decoded);
    auto coded = file;
    const Bytes last = original_column(coded.replace_extension(".coded"), primary, 900000);
    const int n = last.size();
    verify(n == int(expected.size()) && primary < n, "unexpected column size or primary");

    Bytes keep(n, 0);
    keep[primary] = 1;
    int records = 0, strips = 0;
    for (int a = 0; a < n;) {
        int b = a + 1;
        while (b < n && last[a] == last[b]) ++b;
        records += (b - a + 126) / 127;
        if (b - a <= 16) std::fill(keep.begin() + a, keep.begin() + b, 1);
        else if (a <= primary && primary < b) strips += (a < primary) + (primary+1 < b);
        else ++strips;
        a = b;
    }
    const int m = std::accumulate(keep.begin(), keep.end(), 0);
    if (records * 64 < n || records * 100 >= 21 * n ||
        (records * 10 >= n && (m > 256000 || m * 100 > 27 * n || strips > 16384))) return {};

    std::array<int, 256> count{}, cursor{};
    for (auto c : last) ++count[c];
    std::exclusive_scan(count.begin(), count.end(), cursor.begin(), 0);
    std::vector<int> next(n);
    for (int row = 0; row < n; ++row) next[cursor[last[row]]++] = row;

    // Exact primary lap and Open words. Count equal byte strings under one name.
    struct Word { Count occurrences = 0; int id = -1; };
    std::map<std::string, Word> frequency;
    std::vector<int> retained_rank(n, -1);
    int rank = 0;
    for (int i = 0; i < n; ++i) if (keep[i]) retained_rank[i] = rank++;
    std::vector<Word *> outgoing(m);
    std::vector<int> target(m);
    int start = primary;
    std::string word;
    int row = primary;
    for (int t = 0; t < n; ++t) {
        row = next[row];
        verify(last[row] == expected[t], "wrong byte on forward lap");
        word.push_back(static_cast<char>(last[row]));
        if (keep[row]) {
            auto &entry = frequency[word];
            ++entry.occurrences;
            outgoing[retained_rank[start]] = &entry;
            target[retained_rank[start]] = retained_rank[row];
            start = row;
            word.clear();
        }
        verify(row != primary || t + 1 == n, "nonprimitive admitted block");
    }
    verify(row == primary && word.empty(), "incomplete lap");
    Counts out;
    out.blocks = 1;
    out.n = n;
    out.m = m;
    out.words = frequency.size();
    int id = 0;
    std::vector<std::string> names;
    for (auto &[q, entry] : frequency) {
        entry.id = id++;
        names.push_back(q);
    }
    std::vector<int> incoming(m, -1), sorted_starts{0};
    for (int a = 0; a < m; ++a) incoming[target[a]] = outgoing[a]->id;
    std::vector<std::vector<int>> destinations(id);
    for (int b = 0; b < m; ++b) destinations.at(incoming[b]).push_back(b);

    // The next text byte after a completed word is the first byte at its destination.
    // Group terminals and continuations separately by this byte.
    std::vector<std::map<unsigned char, Count>> terminal(id), continuing(id);
    std::array<int, 256> first_counts{};
    for (const auto &[q, entry] : frequency) first_counts[static_cast<unsigned char>(q.front())] += entry.occurrences;
    Bytes first;
    for (int c = 0; c < 256; ++c) first.insert(first.end(), first_counts[c], c);
    for (int b = 0; b < m; ++b) {
        const unsigned char c = first[b];
        verify(c == static_cast<unsigned char>(names[outgoing[b]->id].front()), "retained first column");
        ++terminal[incoming[b]][c];
    }
    std::vector<std::vector<int>> ancestors(id);
    std::vector<int> extent(id);
    Count occurrences = 0;
    for (auto i = frequency.begin(); i != frequency.end(); ++i) {
        const auto &[q, entry] = *i;
        const Count h = entry.occurrences;
        const int qid = entry.id;
        sorted_starts.push_back(sorted_starts.back() + h);
        occurrences += h;
        out.word_bytes += q.size();
        out.max_word = std::max(out.max_word, static_cast<Count>(q.size()));
        // Every proper extension of q follows it in a single lexicographic interval.
        Count group = h;
        int end_id = qid + 1;
        for (auto j = std::next(i); j != frequency.end() && j->first.compare(0, q.size(), q) == 0; ++j) {
            group += j->second.occurrences;
            ancestors[j->second.id].push_back(qid);
            unsigned char c = j->first[q.size()];
            continuing[qid][c] += j->second.occurrences;
            ++end_id;
        }
        extent[qid] = end_id;
        if (group == h) continue;
        ancestors[qid].push_back(qid);
        ++out.ambiguous_words;
        out.mask_bits += group;
        out.mask_bytes += (group + 7) / 8;
        out.mask_chunks_256 += (group + 255) / 256;
        out.log_choose += (std::lgamma(group + 1.0L) - std::lgamma(h + 1.0L) -
                           std::lgamma(group - h + 1.0L)) / std::log(2.0L);
        for (const auto &[c, k] : continuing[qid]) {
            const Count t = terminal[qid][c];
            if (!t) continue;
            ++out.mixed_groups;
            out.mixed_bits += t + k;
            out.mixed_bytes += (t + k + 7) / 8;
        }
    }
    verify(occurrences == m, "retained row count");

    // Freeze the masks in native source order. Then reconstruct using only masks, names
    // and incoming-column counts. Descendants are resolved before their proper prefixes.
    std::vector<Bytes> masks(id);
    std::vector<std::map<unsigned char, Bytes>> grouped_masks(id);
    std::vector<int> last_group(id, -1);
    for (int a = 0; a < m; ++a) {
        const int label = outgoing[a]->id;
        for (int qid : ancestors[label]) {
            const bool stop = label == qid;
            masks[qid].push_back(stop);
            const unsigned char c = stop ? first[target[a]] :
                static_cast<unsigned char>(names[label][names[qid].size()]);
            verify(last_group[qid] <= c, "nonmonotone next byte at terminal prefix");
            last_group[qid] = c;
            if (terminal[qid].count(c) && continuing[qid].count(c) && terminal[qid].at(c))
                grouped_masks[qid][c].push_back(stop);
        }
    }
    for (int qid = 0; qid < id; ++qid) {
        if (masks[qid].empty()) continue;
        Bytes restored;
        for (int c = 0; c < 256; ++c) {
            const auto t = terminal[qid].find(c);
            const auto k = continuing[qid].find(c);
            const int stops = t == terminal[qid].end() ? 0 : t->second;
            const int rest = k == continuing[qid].end() ? 0 : k->second;
            if (stops && rest) {
                const auto &bits = grouped_masks[qid].at(c);
                verify(int(bits.size()) == stops + rest, "mixed mask extent");
                restored.insert(restored.end(), bits.begin(), bits.end());
            } else {
                restored.insert(restored.end(), stops + rest, stops != 0);
            }
        }
        verify(restored == masks[qid], "conditional masks differ");
    }
    std::vector<int> recovered;
    for (int qid = 0; qid < id; ++qid)
        recovered.insert(recovered.end(), destinations[qid].size(), qid);
    for (int qid = id - 1; qid >= 0; --qid) {
        if (masks[qid].empty()) continue;
        int from = sorted_starts[qid + 1];
        const int end = sorted_starts[extent[qid]];
        std::vector<int> merged;
        for (auto stop : masks[qid]) {
            if (!stop) verify(from < end, "continuation overflow");
            merged.push_back(stop ? qid : recovered[from++]);
        }
        verify(from == end && int(merged.size()) == end - sorted_starts[qid], "mask extent");
        std::copy(merged.begin(), merged.end(), recovered.begin() + sorted_starts[qid]);
    }
    std::vector<int> seen(id);
    for (int a = 0; a < m; ++a) {
        int qid = recovered[a];
        verify(qid == outgoing[a]->id, "source label differs");
        verify(destinations[qid][seen[qid]++] == target[a], "destination rank differs");
    }
    int rank_bits = 0;
    while ((Count(1) << rank_bits) < m) ++rank_bits;
    out.packed_rank_bytes = (Count(m) * rank_bits + 7) / 8;
    out.packed_index_bytes = check_packed_word_routing(names, recovered, target, retained_rank[primary], &out.probes);
    const Count expected_image = 24 + 28 * (out.words + 1) + out.mask_bytes + 4 * out.mask_chunks_256
                                + (Count(m) * (rank_bits + 1) + 7) / 8 + 3;
    verify(out.packed_index_bytes == expected_image, "packed image size differs from census");
    verify(Count(out.probes.rank_probes) == out.mask_bits, "every prefix mask position visited once");
    int width = 0;
    while ((Count(1) << width) < out.words) ++width;
    out.column_bits = Count(m) * width;
    out.column_bytes = (out.column_bits + 7) / 8;
    return out;
}

int main(int argc, char **argv) {
    if (argc < 2) throw std::runtime_error("usage: open_word_counts PATH/*.block");
    std::cout << "block\tadmitted\tn\tm\twords\tword_bytes\tmax_word\tambiguous_words"
                 "\tmask_bits\tmask_bytes\tcolumn_bits\tcolumn_bytes\tmixed_groups\tmixed_bits\tmixed_bytes\tmask_chunks_256\tpacked_rank_bytes\tpacked_index_bytes\tchild_search_probes\trank_probes\tpreceding_mask_bytes\tlog2_binom_sum\n";
    for (int i = 1; i < argc; ++i) {
        auto out = count_block(argv[i]);
        if (out.blocks) out.print(std::filesystem::path(argv[i]).stem().string());
    }
}
