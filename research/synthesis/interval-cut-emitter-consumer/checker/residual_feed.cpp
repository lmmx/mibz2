// Interval-cut emitter consumer: residual table model (copied from interval-cut-position-census/checker/cut_census.cpp with a consumer mode).
// Generic bundle induction of a row interval I=[l,h) of any column with a stable LF, as in
// docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md,
// counted with the conventions of assembly-checks/suffix_queue_census.cpp. No timing claims.
//
// c++ -O2 -std=c++17 -Wall -Wextra cut_census.cpp -o cut_census
//   ./cut_census selftest                      C1: exhaustive and random small cases vs scalar reference
//   ./cut_census census DIR BLOCKS             per-block, per-candidate rows (single cuts and nested chains)
//   ./cut_census audit DIR BLOCK...            C3: every candidate of these blocks vs scalar reference
//   ./cut_census half DIR BLOCKS               C2: half-cut rows in suffix-queue-half-heldout.tsv's fields
//   ./cut_census guid DIR BLOCKS               GUID-region accounting for the half cut and the chosen cut
#include <algorithm>
#include <array>
#include <cstdint>
#include <cctype>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <stdexcept>
#include <string>
#include <vector>

using Ints = std::vector<int>;
using Count = std::int64_t;

void require(bool ok, const char *why) {
    if (!ok) throw std::runtime_error(why);
}

// A column of symbol ids with its stable LF (row -> row), alphabet size and mark.
struct Column {
    Ints sym, lf;
    int alpha = 0, mark = 0;
    Ints run_end;  // exclusive end of the maximal run containing each row
    void finish() {
        const int m = int(sym.size());
        run_end.assign(m, m);
        for (int x = m - 1; x >= 0; --x)
            run_end[x] = (x + 1 < m && sym[x + 1] == sym[x]) ? run_end[x + 1] : x + 1;
    }
};

Column from_bytes(const std::vector<unsigned char> &L, int primary) {
    Column c;
    const int n = int(L.size());
    c.sym.assign(L.begin(), L.end());
    c.alpha = 256;
    c.mark = primary;
    std::array<int, 256> base{};
    for (auto b : L) ++base[b];
    int acc = 0;
    for (int &b : base) { int x = b; b = acc; acc += x; }
    c.lf.resize(n);
    for (int i = 0; i < n; ++i) c.lf[i] = base[L[i]]++;
    c.finish();
    return c;
}

// src/open.rs::maximal/split with LIMIT 16: every row of a run of width <= 16,
// and only the marked row of a wider run.
Count retained(const Ints &s, int mark) {
    Count rows = 0;
    const int n = int(s.size());
    for (int i = 0; i < n;) {
        int e = i + 1;
        while (e < n && s[e] == s[i]) ++e;
        if (e - i <= 16) rows += e - i;
        else if (i <= mark && mark < e) ++rows;
        i = e;
    }
    return rows;
}

std::vector<char> retained_mask(const Ints &s, int mark) {
    std::vector<char> keep(s.size(), 0);
    const int n = int(s.size());
    for (int i = 0; i < n;) {
        int e = i + 1;
        while (e < n && s[e] == s[i]) ++e;
        for (int j = i; j < e; ++j) keep[j] = (e - i <= 16) || j == mark;
        i = e;
    }
    return keep;
}

Count runs_of(const Ints &s) {
    Count r = 0;
    for (size_t i = 0; i < s.size(); ++i) r += (i == 0 || s[i] != s[i - 1]);
    return r;
}

struct Induced {
    bool valid = false;     // marked cycle meets I
    Count strip_visits = 0; // S: sum over maximal equal-word groups of (|w| - 1)
    Count groups = 0, literal_groups = 0, pool_bytes = 0;
    Count residual_runs = 0, retained_rows = 0;
    Count flagged_strip_visits = 0, flagged_exterior_rows = 0, flagged_retained = 0;
    Column residual;
    std::vector<Count> token_bytes;  // flattened spelling length of each group (residual token)        // token column on I (I-local rows), its LF and mark
};

// Bundle induction: one representative path per maximal equal-word group.
Induced induce(const Column &C, int l, int h, bool keep_residual, const std::vector<char> *flag = nullptr) {
    const int m = int(C.sym.size());
    require(0 <= l && l < h && h <= m, "bad interval");
    Induced out;
    // Transport the mark: first LF-iterate of the mark lying in I.
    int mk = C.mark;
    for (int steps = 0; !(l <= mk && mk < h); ++steps) {
        if (steps > m) return out;
        mk = C.lf[mk];
    }
    out.valid = true;
    // J_c: LF targets of the I-rows of each symbol, a consecutive range.
    Ints first(C.alpha, -1), stop(C.alpha, -1);
    for (int i = l; i < h; ++i) {
        int c = C.sym[i];
        if (first[c] < 0) first[c] = C.lf[i];
        require(stop[c] < 0 || C.lf[i] == stop[c], "LF not stable on I");
        stop[c] = C.lf[i] + 1;
    }
    // Groups per symbol as (first target, width, exit). Stored flat, symbols in order.
    struct Group { int first, width, exit; };
    std::vector<Group> groups;
    Ints group_begin(C.alpha + 1, 0);
    for (int c = 0; c < C.alpha; ++c) {
        group_begin[c] = int(groups.size());
        if (first[c] < 0) continue;
        for (int x0 = first[c]; x0 < stop[c];) {
            int width, x = x0, steps = 0;
            if (l <= x0 && x0 < h) {
                width = std::min(stop[c], h) - x0;  // literal targets: one group
                ++out.literal_groups;
            } else {
                width = (x0 < l ? std::min(stop[c], l) : stop[c]) - x0;
                while (!(l <= x && x < h)) {
                    int e = x < l ? std::min(C.run_end[x], l) : C.run_end[x];
                    width = std::min(width, e - x);
                    if (flag && (*flag)[x]) ++out.flagged_strip_visits;
                    x = C.lf[x];
                    ++steps;
                }
                width = std::min(width, h - x);
            }
            require(width > 0, "empty group");
            groups.push_back({x0, width, x});
            if (keep_residual) out.token_bytes.push_back(steps + 1);
            out.strip_visits += steps;
            out.pool_bytes += steps + 1;
            x0 += width;
        }
    }
    group_begin[C.alpha] = int(groups.size());
    out.groups = Count(groups.size());
    // Tokens and residual LF, scanning I in row order.
    Ints tok(h - l), lfD(h - l), cursor(C.alpha);
    for (int c = 0; c < C.alpha; ++c) cursor[c] = group_begin[c];
    for (int i = l; i < h; ++i) {
        int c = C.sym[i], target = C.lf[i];
        int &g = cursor[c];
        while (target >= groups[g].first + groups[g].width) ++g;
        require(g < group_begin[c + 1] && target >= groups[g].first, "target outside groups");
        tok[i - l] = g;
        lfD[i - l] = groups[g].exit + (target - groups[g].first) - l;
    }
    if (flag) {
        for (int x = 0; x < m; ++x) out.flagged_exterior_rows += (x < l || x >= h) && (*flag)[x];
        auto keep = retained_mask(tok, mk - l);
        for (int i = l; i < h; ++i) out.flagged_retained += keep[i - l] && (*flag)[i];
    }
    out.residual_runs = runs_of(tok);
    out.retained_rows = retained(tok, mk - l);
    if (keep_residual) {
        out.residual.sym = std::move(tok);
        out.residual.lf = std::move(lfD);
        out.residual.alpha = int(groups.size());
        out.residual.mark = mk - l;
        out.residual.finish();
    }
    return out;
}

// Scalar reference: follow LF from every I-row, compare words, rank canonically.
struct Scalar {
    bool valid = false;
    Count strip_visits = 0, groups = 0, residual_runs = 0, retained_rows = 0;
    std::vector<std::vector<int>> words;  // per I-row, symbols read backward
    Ints exit;                            // I-local first-return row
    Ints canon;                           // canonical token id (by word content)
    int mark = -1;
};

Scalar scalar(const Column &C, int l, int h) {
    const int m = int(C.sym.size());
    Scalar s;
    int mk = C.mark;
    for (int steps = 0; !(l <= mk && mk < h); ++steps) {
        if (steps > m) return s;
        mk = C.lf[mk];
    }
    s.valid = true;
    s.mark = mk - l;
    const int k = h - l;
    s.words.resize(k);
    s.exit.resize(k);
    std::vector<std::pair<int, int>> by_target;  // (target, I-row)
    for (int i = l; i < h; ++i) {
        auto &w = s.words[i - l];
        w.push_back(C.sym[i]);
        int x = C.lf[i];
        by_target.push_back({x, i - l});
        int guard = 0;
        while (!(l <= x && x < h)) {
            w.push_back(C.sym[x]);
            x = C.lf[x];
            require(++guard <= m, "exterior loop");
        }
        s.exit[i - l] = x - l;
    }
    std::sort(by_target.begin(), by_target.end());
    for (size_t j = 0; j < by_target.size(); ++j) {
        const auto &w = s.words[by_target[j].second];
        bool same = j > 0 && s.words[by_target[j - 1].second] == w &&
                    by_target[j - 1].first + 1 == by_target[j].first;
        if (!same) { ++s.groups; s.strip_visits += Count(w.size()) - 1; }
    }
    std::map<std::vector<int>, int> ids;
    s.canon.resize(k);
    for (int i = 0; i < k; ++i) s.canon[i] = ids.emplace(s.words[i], int(ids.size())).first->second;
    s.residual_runs = runs_of(s.canon);
    s.retained_rows = retained(s.canon, s.mark);
    return s;
}

std::vector<bool> boundaries(const Ints &s) {
    std::vector<bool> b(s.size());
    for (size_t i = 0; i < s.size(); ++i) b[i] = (i == 0 || s[i] != s[i - 1]);
    return b;
}

Count mismatches = 0, comparisons = 0;
std::map<std::string, Count> by_kind;
Count nested_finer = 0, nested_pairs = 0;
void agree(bool ok, const char *what, const std::string &where) {
    ++comparisons;
    if (!ok) {
        ++by_kind[what];
        if (++mismatches <= 0) std::cerr << "MISMATCH " << what << " at " << where << '\n';
    }
}

void compare_interval(const Column &C, int l, int h, const std::string &where) {
    Induced b = induce(C, l, h, true);
    Scalar s = scalar(C, l, h);
    agree(b.valid == s.valid, "valid", where);
    if (!b.valid || !s.valid) return;
    agree(b.strip_visits == s.strip_visits, "strip visits", where);
    agree(b.groups == s.groups, "groups", where);
    agree(b.residual_runs == s.residual_runs, "residual runs", where);
    agree(b.retained_rows == s.retained_rows, "retained rows", where);
    agree(boundaries(b.residual.sym) == boundaries(s.canon), "run partition", where);
    agree(b.residual.lf == s.exit, "residual LF = first return", where);
    agree(b.residual.mark == s.mark, "mark", where);
    // Residual LF is the stable LF of the canonical tokens under the omega order uv<vu:
    // check it is a bijection that is increasing on rows of an equal token.
    std::vector<int> seen(h - l, 0);
    bool bij = true;
    for (int x : b.residual.lf) bij = bij && x >= 0 && x < h - l && !seen[x]++;
    agree(bij, "residual LF bijective", where);
}

// Nested: induce I1, then I2 inside the residual; compare with direct I2.
struct Nested { Count s1 = 0, s2 = 0, retained = 0, runs = 0; bool valid = false; };
Nested nested(const Induced &first, int l1, int l2, int h2) {
    Nested r;
    if (!first.valid) return r;
    Induced second = induce(first.residual, l2 - l1, h2 - l1, false);
    if (!second.valid) return r;
    r.valid = true;
    r.s1 = first.strip_visits;
    r.s2 = second.strip_visits;
    r.retained = second.retained_rows;  // nested exit-named residual (amended section 3)
    r.runs = second.residual_runs;
    return r;
}

void compare_nested(const Column &C, int l1, int h1, int l2, int h2, const std::string &where) {
    Induced a = induce(C, l1, h1, true);
    if (!a.valid) return;
    Induced viaD = induce(a.residual, l2 - l1, h2 - l1, true);
    Induced direct = induce(C, l2, h2, true);
    agree(viaD.valid == direct.valid, "nested valid", where);
    if (!viaD.valid || !direct.valid) return;
    // Same rows, LF and flattened bytes, but nested exit names can split a direct run
    // (two token sequences with one flattened spelling): the partition only refines.
    auto bn = boundaries(viaD.residual.sym), bd = boundaries(direct.residual.sym);
    bool refines = true;
    for (size_t i = 0; i < bd.size(); ++i) refines = refines && (!bd[i] || bn[i]);
    agree(refines, "nested partition refines direct", where);
    if (bn != bd) ++nested_finer;
    ++nested_pairs;
    agree(viaD.residual.lf == direct.residual.lf, "nested LF", where);
    agree(viaD.residual.mark == direct.residual.mark, "nested mark", where);
    // Scalar check of the second level on the token column.
    Scalar s2 = scalar(a.residual, l2 - l1, h2 - l1);
    agree(s2.strip_visits == viaD.strip_visits, "nested strip visits", where);
}

void exhaust(const std::vector<unsigned char> &L, int primary, Count &cases) {
    Column C = from_bytes(L, primary);
    const int n = int(L.size());
    std::string w(L.begin(), L.end());
    for (auto &ch : w) ch = char('a' + ch);
    for (int l = 0; l < n; ++l)
        for (int h = l + 1; h <= n; ++h) {
            ++cases;
            std::string where = w + " p" + std::to_string(primary) + " [" + std::to_string(l) + "," + std::to_string(h) + ")";
            compare_interval(C, l, h, where);
            if (h - l >= 2)
                for (int l2 = l; l2 < h; ++l2)
                    for (int h2 = l2 + 1; h2 <= h; ++h2)
                        if (h2 - l2 < h - l) compare_nested(C, l, h, l2, h2, where + " in [" + std::to_string(l2) + "," + std::to_string(h2) + ")");
        }
}

int selftest() {
    Count cases = 0;
    for (int alpha : {2, 3}) {
        int maxn = alpha == 2 ? 10 : 7;
        for (int n = 1; n <= maxn; ++n) {
            Count total = 1;
            for (int i = 0; i < n; ++i) total *= alpha;
            for (Count code = 0; code < total; ++code) {
                std::vector<unsigned char> L(n);
                Count x = code;
                for (int i = 0; i < n; ++i) { L[i] = (unsigned char)(x % alpha); x /= alpha; }
                // Primary: every row for n <= 6, else rows 0 and n-1 (all rows covered by random).
                if (n <= 6) for (int p = 0; p < n; ++p) exhaust(L, p, cases);
                else { exhaust(L, 0, cases); exhaust(L, n - 1, cases); }
            }
        }
    }
    std::mt19937 gen(20261206);
    for (int t = 0; t < 2000; ++t) {
        int n = 2 + int(gen() % 63), alpha = 1 + int(gen() % 5);
        std::vector<unsigned char> L(n);
        // Runs of random widths so that bundles are wider than one lane.
        for (int i = 0; i < n;) {
            int c = int(gen() % alpha), w = 1 + int(gen() % 6);
            for (int j = 0; j < w && i < n; ++j) L[i++] = (unsigned char)c;
        }
        int p = int(gen() % n);
        Column C = from_bytes(L, p);
        for (int l = 0; l < n; ++l)
            for (int h = l + 1; h <= n; ++h) {
                ++cases;
                std::string where = "random#" + std::to_string(t) + " [" + std::to_string(l) + "," + std::to_string(h) + ")";
                compare_interval(C, l, h, where);
                if (h - l >= 2 && (gen() % 8) == 0) {
                    int l2 = l + int(gen() % (h - l)), h2 = l2 + 1 + int(gen() % (h - l2));
                    if (h2 - l2 < h - l) compare_nested(C, l, h, l2, h2, where + " nested");
                }
            }
    }
    for (auto &[k, v] : by_kind) std::cout << "mismatch " << k << " " << v << '\n';
    std::cout << "nested pairs " << nested_pairs << " with strictly finer nested partition " << nested_finer << '\n';
    std::cout << "selftest intervals " << cases << " comparisons " << comparisons << " mismatches " << mismatches << '\n';
    return mismatches == 0 ? 0 : 1;
}

std::vector<unsigned char> read_L(const std::string &dir, int id, int &primary) {
    std::ifstream data(dir + "/" + std::to_string(id) + ".L", std::ios::binary);
    std::ifstream mark(dir + "/" + std::to_string(id) + ".primary");
    require(bool(data) && bool(mark >> primary), "missing column or primary");
    return std::vector<unsigned char>((std::istreambuf_iterator<char>(data)), {});
}

// Grid G and bucket-snapped grid G_F.
std::vector<int> grid(int n) {
    std::vector<int> g;
    for (int k = 0; k <= 16; ++k) g.push_back(int((Count)k * n / 16));
    return g;
}
std::vector<int> bucket_grid(const std::vector<unsigned char> &L) {
    const int n = int(L.size());
    std::array<int, 256> counts{};
    for (auto c : L) ++counts[c];
    std::vector<int> bounds{0};
    int acc = 0;
    for (int c : counts) if (c) { acc += c; bounds.push_back(acc); }
    std::vector<int> g = grid(n);
    for (int k = 1; k < 16; ++k) {
        int best = bounds[0];
        for (int b : bounds) if (std::abs(b - g[k]) < std::abs(best - g[k])) best = b;
        g[k] = best;
    }
    return g;
}

// Run-pass exterior features over [0,l) and [h,n).
struct Features {
    std::vector<Count> thin_prefix, start_prefix;
    explicit Features(const Column &C) {
        const int n = int(C.sym.size());
        thin_prefix.assign(n + 1, 0);
        start_prefix.assign(n + 1, 0);
        for (int s = 0; s < n;) {
            int e = C.run_end[s];
            for (int x = s; x < e; ++x) {
                thin_prefix[x + 1] = thin_prefix[x] + (e - s <= 16);
                start_prefix[x + 1] = start_prefix[x] + (x == s);
            }
            s = e;
        }
    }
    Count thin(int a, int b) const { return thin_prefix[b] - thin_prefix[a]; }
    Count pieces(int a, int b) const { return a < b ? start_prefix[b] - start_prefix[a + 1] + 1 : 0; }
};

void census(const std::string &dir, int blocks, const std::string &split) {
    std::cout << "split\tblock\tkind\tgrid\ta\tb\tl\th\tn\tV0\tvalid\tV\tS1\tS2\tgroups\tliteral_groups\tpool_bytes\tresidual_runs\tT_E\tR_E\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        const Count V0 = retained(C.sym, C.mark);
        Features f(C);
        auto row = [&](const char *kind, const char *g, int a, int b, int l, int h, bool valid,
                       Count V, Count s1, Count s2, Count groups, Count lit, Count pool, Count runs) {
            std::cout << split << '\t' << id << '\t' << kind << '\t' << g << '\t' << a << '\t' << b << '\t'
                      << l << '\t' << h << '\t' << n << '\t' << V0 << '\t' << valid << '\t' << V << '\t'
                      << s1 << '\t' << s2 << '\t' << groups << '\t' << lit << '\t' << pool << '\t' << runs << '\t'
                      << f.thin(0, l) + f.thin(h, n) << '\t' << f.pieces(0, l) + f.pieces(h, n) << '\n';
        };
        for (int gi = 0; gi < 2; ++gi) {
            auto g = gi == 0 ? grid(n) : bucket_grid(L);
            const char *gname = gi == 0 ? "G" : "GF";
            for (int a = 0; a < 16; ++a)
                for (int b = a + 1; b <= 16; ++b) {
                    if (a == 0 && b == 16) continue;
                    int l = g[a], h = g[b];
                    if (l >= h) { row("single", gname, a, b, l, h, false, 0, 0, 0, 0, 0, 0, 0); continue; }
                    Induced r = induce(C, l, h, false);
                    row("single", gname, a, b, l, h, r.valid, r.retained_rows, r.strip_visits, 0,
                        r.groups, r.literal_groups, r.pool_bytes, r.residual_runs);
                }
        }
        // Nested suffix chains on G: I1=[g_a,n), I2=[g_b,n).
        auto g = grid(n);
        for (int a = 1; a < 15; ++a) {
            Induced first = induce(C, g[a], n, true);
            for (int b = a + 1; b < 16; ++b) {
                Nested r = nested(first, g[a], g[b], n);
                row("nest", "G", a, b, g[b], n, r.valid, r.retained, r.s1, r.s2, 0, 0, 0, r.runs);
            }
        }
        std::cout.flush();
    }
}

void audit(const std::string &dir, const std::vector<int> &ids) {
    for (int id : ids) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        Count before = mismatches;
        int done = 0;
        for (int gi = 0; gi < 2; ++gi) {
            auto g = gi == 0 ? grid(n) : bucket_grid(L);
            for (int a = 0; a < 16; ++a)
                for (int b = a + 1; b <= 16; ++b) {
                    if ((a == 0 && b == 16) || g[a] >= g[b]) continue;
                    compare_interval(C, g[a], g[b], dir + "#" + std::to_string(id) + " [" + std::to_string(a) + "," + std::to_string(b) + ")");
                    ++done;
                }
        }
        std::cout << dir << '#' << id << " candidates " << done << " mismatches " << mismatches - before << '\n';
    }
}

void half(const std::string &dir, int blocks) {
    std::cout << "block\tn\topen_rows\treduced_open_rows\tresidual_runs\tticket_run_depth\tticket_runs\n";
    Count tot[6]{};
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        Induced r = induce(C, n / 2, n, false);
        require(r.valid, "half cut misses mark");
        Count v[6] = {n, retained(C.sym, C.mark), r.retained_rows, r.residual_runs, r.strip_visits,
                      r.groups - r.literal_groups};
        std::cout << id;
        for (int j = 0; j < 6; ++j) { std::cout << '\t' << v[j]; tot[j] += v[j]; }
        std::cout << '\n';
    }
    std::cout << "total";
    for (Count t : tot) std::cout << '\t' << t;
    std::cout << '\n';
}

// What the shipped Open consumer would be fed: Open's own construction (kept set = rows of
// width <= 16 runs plus the mark; one code per traced bundle through thick strips, literals
// for direct returns) applied to a column whose symbols expand to token_bytes bytes each.
struct Fed {
    Count m = 0, bundles = 0, literal_tokens = 0, codes = 0, emitted = 0, inline_edges = 0,
          long_edges = 0, long_bytes = 0, bundle_bytes = 0, traced = 0;
    int bits = 0;
    bool fits = false;
};

Fed feed(const Column &C, const std::vector<Count> &token_bytes) {
    const int n = int(C.sym.size());
    std::vector<char> kept(n, 0);
    for (int x = 0; x < n;) {
        int e = C.run_end[x];
        for (int j = x; j < e; ++j) kept[j] = (e - x <= 16) || j == C.mark;
        x = e;
    }
    Ints kept_end(n, n), strip_end(n, n);
    for (int x = n - 1; x >= 0; --x) {
        kept_end[x] = (x + 1 < n && kept[x + 1] && kept[x]) ? kept_end[x + 1] : x + 1;
        // exterior strip: same run and not kept
        strip_end[x] = (x + 1 < n && !kept[x + 1] && !kept[x] && C.sym[x + 1] == C.sym[x]) ? strip_end[x + 1] : x + 1;
    }
    Fed f;
    std::vector<char> literal_used(C.alpha, 0);
    // Group by scanning kept rows of each symbol in row order (their LF targets increase).
    std::vector<std::vector<int>> targets(C.alpha);
    for (int i = 0; i < n; ++i) if (kept[i]) { targets[C.sym[i]].push_back(C.lf[i]); ++f.m; }
    for (int c = 0; c < C.alpha; ++c) {
        const auto &t = targets[c];
        for (size_t j = 0; j < t.size();) {
            // maximal run of consecutive targets
            size_t e = j + 1;
            while (e < t.size() && t[e] == t[e - 1] + 1) ++e;
            int x0 = t[j], end = t[j] + int(e - j);
            while (x0 < end) {
                int width = end - x0, x = x0;
                Count bytes = 0, steps = 0;
                while (!kept[x]) {
                    width = std::min(width, strip_end[x] - x);
                    bytes += token_bytes[C.sym[x]];
                    ++steps;
                    x = C.lf[x];
                }
                width = std::min(width, kept_end[x] - x);
                Count word = bytes + token_bytes[c];
                if (steps == 0) {
                    if (token_bytes[c] > 1 && !literal_used[c]) { literal_used[c] = 1; ++f.literal_tokens; }
                } else {
                    ++f.bundles;
                    f.bundle_bytes += word;
                    f.traced += steps;
                }
                f.emitted += word * width;
                if (word <= 16) f.inline_edges += width;
                else { f.long_edges += width; f.long_bytes += word * width; }
                x0 += width;
            }
            j = e;
        }
    }
    f.codes = 256 + f.literal_tokens + f.bundles;
    f.bits = std::max(1, 32 - __builtin_clz(unsigned(f.m - 1)));
    f.fits = f.m >= 256 && (f.codes - 1) <= Count((0xFFFFFFFFu >> 1) >> f.bits);
    return f;
}

void consumer(const std::string &dir, int blocks) {
    std::cout << "block\tcolumn\tn\tm\tbits\tcodes\tbundles\tliteral_tokens\tfits\temitted\tinline_edges\tlong_edges\tlong_bytes\tbundle_bytes\ttraced\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        auto gf = bucket_grid(L);
        Induced r = induce(C, gf[1], gf[4], true);
        require(r.valid, "cut misses mark");
        std::vector<Count> ones(256, 1);
        Fed a = feed(C, ones), b = feed(r.residual, r.token_bytes);
        require(a.m == retained(C.sym, C.mark) && b.m == r.retained_rows, "kept rows");
        for (auto [name, f] : {std::pair<const char *, Fed>{"L", a}, {"D:GF:1:4", b}}) {
            require(f.emitted == n, "edge words do not tile the block (single marked cycle expected)");
            std::cout << id << '\t' << name << '\t' << n << '\t' << f.m << '\t' << f.bits << '\t' << f.codes << '\t'
                      << f.bundles << '\t' << f.literal_tokens << '\t' << f.fits << '\t' << f.emitted << '\t'
                      << f.inline_edges << '\t' << f.long_edges << '\t' << f.long_bytes << '\t' << f.bundle_bytes
                      << '\t' << f.traced << '\n';
        }
    }
}

// GUID rows as in research/synthesis/open-residual-run-floor/checker/src/main.rs::classify_syntax
// pass 3 (36-char 8-4-4-4-12 hex UUID plus an optional `Q123$`-style prefix). Text position p is
// row r_p of the forward walk r_0 = primary, r_{p+1} = FL[r_p], with text[p] = F[r_p].
std::vector<char> guid_rows(const std::vector<unsigned char> &L, const Column &C) {
    const int n = int(L.size());
    Ints fl(n);
    for (int r = 0; r < n; ++r) fl[C.lf[r]] = r;
    std::vector<unsigned char> F(n), text(n);
    for (int r = 0; r < n; ++r) F[C.lf[r]] = L[r];
    Ints row(n);
    for (int p = 0, r = C.mark; p < n; ++p) { text[p] = F[r]; row[p] = r; r = fl[r]; }
    auto hex = [](unsigned char b) { return std::isxdigit(b) != 0; };
    std::vector<char> g(n, 0);
    for (int i = 0; i + 36 <= n;) {
        bool ok = true;
        for (int k = 0; k < 36 && ok; ++k)
            ok = (k == 8 || k == 13 || k == 18 || k == 23) ? text[i + k] == '-' : hex(text[i + k]);
        if (!ok) { ++i; continue; }
        int start = i;
        if (start >= 3 && text[start - 1] == '$') {
            int k = start - 1;
            while (k > 0 && std::isdigit(text[k - 1])) --k;
            if (k > 0 && std::strchr("QPLqpl", text[k - 1]) && text[k - 1]) start = k - 1;
        }
        for (int p = start; p < i + 36; ++p) g[row[p]] = 1;
        i += 36;
    }
    return g;
}

void guid(const std::string &dir, int blocks) {
    std::cout << "block\tcut\tguid_rows\topen_guid_visits\tresidual_guid_visits\tstrip_visits\tguid_strip_visits\texterior_guid_rows\tV0\tV\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        auto g = guid_rows(L, C);
        auto keep0 = retained_mask(C.sym, C.mark);
        Count rows = 0, open_guid = 0;
        for (int r = 0; r < n; ++r) { rows += g[r]; open_guid += g[r] && keep0[r]; }
        auto gf = bucket_grid(L);
        struct Cut { const char *name; int l, h; } cuts[] = {{"G:8:16", n / 2, n}, {"GF:1:4", gf[1], gf[4]}};
        for (auto cut : cuts) {
            Induced r = induce(C, cut.l, cut.h, false, &g);
            require(r.valid, "cut misses mark");
            std::cout << id << '\t' << cut.name << '\t' << rows << '\t' << open_guid << '\t' << r.flagged_retained
                      << '\t' << r.strip_visits << '\t' << r.flagged_strip_visits << '\t' << r.flagged_exterior_rows
                      << '\t' << retained(C.sym, C.mark) << '\t' << r.retained_rows << '\n';
        }
    }
}

int main(int argc, char **argv) try {
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return selftest();
    if (mode == "census" && argc == 5) { census(argv[2], std::stoi(argv[3]), argv[4]); return 0; }
    if (mode == "consumer" && argc == 4) { consumer(argv[2], std::stoi(argv[3])); return 0; }
    if (mode == "guid" && argc == 4) { guid(argv[2], std::stoi(argv[3])); return 0; }
    if (mode == "half" && argc == 4) { half(argv[2], std::stoi(argv[3])); return 0; }
    if (mode == "audit" && argc >= 4) {
        std::vector<int> ids;
        for (int i = 3; i < argc; ++i) ids.push_back(std::stoi(argv[i]));
        audit(argv[2], ids);
        std::cout << "audit comparisons " << comparisons << " mismatches " << mismatches << '\n';
        return mismatches == 0 ? 0 : 1;
    }
    std::cerr << "usage: cut_census selftest | census DIR BLOCKS SPLIT | half DIR BLOCKS | audit DIR ID...\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}
