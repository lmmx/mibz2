#include "test.hpp"

#include <cstdint>
#include <tuple>

using diag::Cuts;
using diag::Track;
using std::vector;
using Path = std::tuple<int, int, int>; // start, fourth row, count row
static_assert(sizeof(Run) == 16 && sizeof(int) == 4);

struct Counters {
    std::int64_t runs = 0;
    std::int64_t scalar_runs = 0;
    std::int64_t words = 0;
    std::int64_t queries = 0;
};

static vector<int> declared_alphabet(const diag::Bytes& coded) {
    Reader reader{coded, 80 + 32 + 1 + 24};
    const unsigned groups = reader.read(16);
    vector<int> result;
    for (int g = 0; g < 16; ++g) {
        if (!(groups & (1u << (15 - g)))) continue;
        const unsigned mask = reader.read(16);
        for (int k = 0; k < 16; ++k) {
            if (mask & (1u << (15 - k))) result.push_back(16 * g + k);
        }
    }
    return result;
}

class Directory {
    const vector<int>& alphabet;
    int spacing;
    int stride;
    vector<int> entries;

    int word(int group, int field, Counters& cost) const {
        if (group == 0) return 0;
        ++cost.words;
        return entries[(group - 1) * stride + field];
    }

    int predecessor(int field, int key, Counters& cost) const {
        int lo = 0;
        int hi = int(entries.size()) / stride + 1;
        while (lo + 1 < hi) {
            const int mid = lo + (hi - lo) / 2;
            if (word(mid, field, cost) <= key) lo = mid;
            else hi = mid;
        }
        return lo;
    }

public:
    Directory(int b, const vector<int>& used)
            : alphabet(used), spacing(b), stride(1 + int(used.size())) {}

    void birth(int ordinal, int row, const std::array<int, 256>& histogram) {
        if (!ordinal || ordinal % spacing != 0) return;
        // Block capacity is public before MTF. Lazily reserving it keeps all
        // checkpoint payload writes single-copy without pre-zeroing the slab.
        if (entries.empty()) entries.reserve((900000 / spacing) * stride);
        entries.push_back(row);
        for (int a : alphabet) entries.push_back(histogram[a]);
    }

    std::size_t reserved() const { return sizeof(int) * entries.capacity(); }
    std::size_t bytes() const { return sizeof(int) * entries.size(); }

    // A wave has sorted keys for one byte. Retain the last loaded record and
    // its occurrence count until the next query switches checkpoint groups.
    void wave(const Column& column, const Cuts& cuts, int field, bool select,
              vector<int>& keys, Counters& cost) const {
        int group = -1, pos = 0, before = 0;
        Run run{};
        const int a = alphabet[field - 1];
        assert(std::is_sorted(keys.begin(), keys.end()));
        for (int& key : keys) {
            ++cost.queries;
            if (!select && (key == 0 || key == column.n)) {
                key = key == 0 ? 0 : cuts[a + 1] - cuts[a];
                continue;
            }
            const int g = predecessor(select ? field : 0, key, cost);
            if (g != group) {
                group = g;
                pos = g * spacing;
                before = word(g, field, cost);
                run = column.runs[pos];
                ++cost.runs;
            }
            while (true) {
                const int end = before + (run.symbol == a ? run.len : 0);
                if (select && key < end) {
                    assert(run.symbol == a && before <= key);
                    key = run.source + key - before;
                    break;
                }
                if (!select && key <= run.source + run.len) {
                    assert(key >= run.source);
                    key = before + (run.symbol == a ? key - run.source : 0);
                    break;
                }
                before = end;
                ++pos;
                assert(pos < int(column.runs.size()) && pos / spacing == g);
                run = column.runs[pos];
                ++cost.runs;
            }
            cost.scalar_runs += pos - g * spacing + 1;
        }
    }
};

struct Measured {
    Counters fourth, count;
    vector<Path> paths;
};

static Measured extract(const Column& c, const Cuts& f, const vector<int>& alphabet,
                        const Directory& dir) {
    Measured result;
    if (c.n < 4) return result;
    for (int i = 0; i < int(alphabet.size()); ++i) {
        const int a = alphabet[i], field = i + 1;
        if (f[a + 1] - f[a] < 4) continue; // the pinned blocks each have one full orbit
        vector<int> interval{f[a], f[a + 1]};
        for (int depth = 0; depth < 3 && interval[0] < interval[1]; ++depth) {
            dir.wave(c, f, field, false, interval, result.fourth);
            for (int& p : interval) p += f[a];
        }
        const int start = interval[0], length = interval[1] - start;
        if (!length) continue;
        vector<int> rows(length);
        std::iota(rows.begin(), rows.end(), start);
        for (int step = 0; step < 3; ++step) {
            for (int& p : rows) p -= f[a];
            dir.wave(c, f, field, true, rows, result.fourth);
        }
        auto count_rows = rows;
        for (int& p : count_rows) p -= f[a];
        dir.wave(c, f, field, true, count_rows, result.count);
        for (int j = 0; j < length; ++j) result.paths.emplace_back(start + j, rows[j], count_rows[j]);
    }
    return result;
}

static vector<Path> expected(const Column& c, const Cuts& f, const diag::Dense& dense) {
    vector<Path> out;
    if (c.n < 4) return out;
    vector<Track> diagonal;
    for (auto r : c.runs) {
        const int lo = std::max(r.source, f[r.symbol]);
        const int hi = std::min(r.source + r.len, f[r.symbol + 1]);
        if (lo < hi) diagonal.push_back({{r.dest + lo - r.source, lo, 0, 0}, hi - lo});
    }
    const auto pairs = diag::extend(diagonal, diagonal, 1);
    for (const auto& tr : diag::extend(pairs, diagonal, 2)) {
        for (int z = 0; z < tr.w; ++z) {
            const int x = tr.r[0] + z, q = tr.r[3] + z;
            assert(dense.psi[dense.psi[dense.psi[x]]] == q);
            out.emplace_back(x, q, dense.psi[q]);
        }
    }
    return out;
}

static int early_join(const Column& c, const Cuts& f, const vector<Path>& ref,
                      const vector<int>& ref_counts) {
    int early_join_runs = 0;
    // Replay the existing physical-order join with a stop after all requested
    // fourth vertices have been translated. No directory or future row bound.
    vector<int> translated;
    std::array<vector<int>, 256> fourth_ordinals;
    for (const auto& path : ref) {
        const int q = std::get<1>(path);
        const int a = int(std::upper_bound(f.begin(), f.end(), q) - f.begin()) - 1;
        fourth_ordinals[a].push_back(q - f[a]);
    }
    std::array<std::size_t, 256> cursor{};
    for (const Run& run : c.runs) {
        if (translated.size() == ref.size()) break;
        ++early_join_runs;
        const int a = run.symbol, first = run.dest - f[a];
        auto& at = cursor[a];
        const auto& ordinals = fourth_ordinals[a];
        while (at < ordinals.size() && ordinals[at] < first + run.len) {
            assert(ordinals[at] >= first);
            translated.push_back(run.source + ordinals[at++] - first);
        }
    }
    assert(translated == ref_counts);
    return early_join_runs;
}

int main(int argc, char** argv) {
    if (argc != 2) return 2;
    {
        const auto c = diag::encode({1, 1, 1, 1, 255, 2, 3});
        const auto f = diag::counts(c);
        const diag::Dense dense(c);
        const auto ref = expected(c, f, dense);
        assert(dense.period == c.n && ref.size() == 1 && std::get<2>(ref[0]) == c.n - 1);
        assert(early_join(c, f, ref, {c.n - 1}) == int(c.runs.size()));
    }
    std::cout << "block,n,r,primary,crc,alphabet,B,k,early_join_runs,last_count_row,index_bytes,reserved_bytes,fourth_queries,fourth_runs,fourth_scalar,"
                 "fourth_dir_words,count_queries,count_runs,count_scalar,count_dir_words\n";
    for (int i = 0; i < 431; ++i) {
        const auto base = diag::stem(argv[1], i);
        const auto coded = diag::file(base + ".coded");
        const auto alphabet = declared_alphabet(coded);
        Reader reader{coded, 80};
        const std::array<int, 3> spacing{64, 256, 1024};
        std::array<Directory, 3> directories{Directory(64, alphabet), Directory(256, alphabet),
                                             Directory(1024, alphabet)};
        const Column c = unpack_observed(reader, [&](int ordinal, int row, const auto& counts) {
            if (ordinal % 64 == 0) {
                for (auto& dir : directories) dir.birth(ordinal, row, counts);
            }
        });
        const auto f = diag::counts(c);
        const diag::Dense dense(c);
        assert(dense.period == c.n);
        const auto ref = expected(c, f, dense);
        const auto plan = diag::project(c, f);
        assert(ref.size() == std::size_t(plan.stats.hits) && ref.size() == plan.edits.size());
        vector<int> ref_counts, projected_counts;
        for (const auto& path : ref) ref_counts.push_back(std::get<2>(path));
        for (const auto& edit : plan.edits) projected_counts.push_back(edit.row);
        std::sort(ref_counts.begin(), ref_counts.end());
        assert(ref_counts == projected_counts);
        const int early_join_runs = early_join(c, f, ref, ref_counts);
        const int last_count_row = ref_counts.empty() ? -1 : ref_counts.back();
        for (std::size_t trial = 0; trial < spacing.size(); ++trial) {
            const int b = spacing[trial];
            const auto& dir = directories[trial];
            assert(dir.bytes() == 4 * ((c.runs.size() - 1) / b) * (1 + alphabet.size()));
            const auto got = extract(c, f, alphabet, dir);
            assert(got.paths == ref);
            const auto& q = got.fourth;
            const auto& z = got.count;
            std::cout << i << ',' << c.n << ',' << c.runs.size() << ',' << c.primary << ',' << c.crc
                      << ',' << alphabet.size()
                      << ',' << b << ',' << ref.size() << ',' << early_join_runs << ',' << last_count_row
                      << ',' << dir.bytes() << ',' << dir.reserved() << ','
                      << q.queries << ',' << q.runs << ',' << q.scalar_runs << ',' << q.words
                      << ',' << z.queries << ',' << z.runs << ',' << z.scalar_runs << ',' << z.words << '\n';
        }
    }
}
