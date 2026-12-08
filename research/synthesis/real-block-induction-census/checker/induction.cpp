// Real-block induction census (research/synthesis/real-block-induction-census/README.md).
//
// The reference is research/synthesis/clock-fibre-wavefront/checker/fibres.cpp, which includes
// research/synthesis/interval-cut-position-census/checker/cut_census.cpp; both are included by
// path, unmodified, inside namespace ref (their `main` functions become ref::main and
// ref::cut_census_main, ordinary functions).
//
// c++ -O2 -std=c++17 -Wall -Wextra induction.cpp -o induction
//   ./induction selftest                  C1: small-case identities (section 6)
//   ./induction census DIR BLOCKS SPLIT   C2 + census rows (sections 3 to 5)
#include <algorithm>
#include <array>
#include <cctype>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <set>
#include <stdexcept>
#include <string>
#include <unordered_set>
#include <vector>

namespace ref {
#include "../../clock-fibre-wavefront/checker/fibres.cpp"
}

using ref::Column;
using ref::Count;
using ref::Induced;
using ref::Ints;
using ref::require;

// ---- 61-bit polynomial hashes of byte words, composable through levels --------------------
using u64 = std::uint64_t;
const u64 MOD = (u64(1) << 61) - 1, BASE = 1000003;
u64 mulmod(u64 a, u64 b) {
    unsigned __int128 p = (unsigned __int128)a * b;
    u64 lo = u64(p & MOD), hi = u64(p >> 61);
    u64 r = lo + hi;
    return r >= MOD ? r - MOD : r;
}
struct Word { u64 h = 0, pw = 1; Count len = 0; };
Word concat(const Word &a, const Word &b) {
    Word r;
    r.h = mulmod(a.h, b.pw) + b.h;
    if (r.h >= MOD) r.h -= MOD;
    r.pw = mulmod(a.pw, b.pw);
    r.len = a.len + b.len;
    return r;
}
std::vector<Word> byte_words(int alpha) {
    std::vector<Word> w(alpha);
    for (int c = 0; c < alpha; ++c) w[c] = {u64(c + 1), BASE, 1};
    return w;
}

// ---- instrumented copy of fw::wavefront (checked against it on every call) -------------------
struct Tape {
    Count instr = 0, bytes = 0, wide_bytes = 0;            // wide: instruction width >= 8
    Count g_instr = 0, g_bytes = 0, g_wide_bytes = 0;      // instruction's first row is a GUID row
    void add(Count w, Count b, bool g) {
        ++instr; bytes += w * b; wide_bytes += w >= 8 ? w * b : 0;
        if (g) { ++g_instr; g_bytes += w * b; g_wide_bytes += w >= 8 ? w * b : 0; }
    }
};

struct Level {
    bool valid = false;
    Count base = 0, groups = 0, literal = 0, S = 0, V = 0, word_runs = 0, distinct = 0, distinct_tok = 0;
    Count route = 0, pieces = 0, rB = 0, sigmaB = 0;
    Count W = 0, subpieces = 0, rows = 0, passes = 0, jumps8 = 0, lines8 = 0;
    Tape tape;
    Count bad = 0;                     // identity failures (section 6)
    std::string why;
    Induced ind;                       // residual column (tokens) on B
    std::vector<Word> words;           // byte word of each residual token
};

void fail(Level &r, const char *m) { if (r.why.empty()) r.why = m; ++r.bad; }

// One level: induce B=[l,h) in column C whose tokens have byte words `tw`; `off` maps a C-row to
// original coordinates for the GUID test (nullptr guid: no GUID split).
Level level(const Column &C, const std::vector<Word> &tw, int l, int h, int off, const std::vector<char> *guid, Count n) {
    Level r;
    r.ind = induce(C, l, h, true);
    if (!r.ind.valid) return r;
    r.valid = true;
    const int k = h - l;
    r.base = k;
    r.groups = r.ind.groups;
    r.literal = r.ind.literal_groups;
    r.S = r.ind.strip_visits;
    r.V = r.ind.retained_rows;
    r.word_runs = r.ind.residual_runs;
    Ints run_of = ref::fw::run_index(C);
    auto isg = [&](int x) { return guid && (*guid)[off + x]; };

    // Reference wavefront (unmodified) and the instrumented copy below must agree.
    ref::fw::Result fr = ref::fw::wavefront(C, run_of, l, h);
    {
        std::string why;
        if (ref::fw::compare(C, l, h, fr, r.ind, &why)) fail(r, "fw::compare");
    }
    // Instrumented copy: same algorithm, with the tape accounting per sub-piece.
    {
        using ref::fw::Piece;
        Count W = 0, sub = 0, rows = 0, passes = 0;
        std::vector<int> gorigin;
        Ints first(C.alpha, -1), stop(C.alpha, -1);
        for (int i = l; i < h; ++i) {
            int c = C.sym[i];
            if (first[c] < 0) first[c] = C.lf[i];
            stop[c] = C.lf[i] + 1;
        }
        std::vector<Piece> floor, next;
        std::vector<std::vector<Piece>> out_c(C.alpha);
        Count ngroups = 0, S = 0;
        auto cut = [&](const Piece &p, int step, std::vector<Piece> &dst) {
            int x = p.x, w = p.w, o = p.origin;
            while (w > 0) {
                int bound = x < l ? l : (x < h ? h : x + w);
                int take = std::min(w, bound - x);
                if (l <= x && x < h) { ++ngroups; S += step; }
                else dst.push_back({x, take, o});
                x += take; o += take; w -= take;
            }
        };
        for (int c = 0; c < C.alpha; ++c)
            if (first[c] >= 0) cut({first[c], stop[c] - first[c], first[c]}, 0, floor);
        for (int step = 0; !floor.empty(); ++step) {
            passes = step + 1;
            for (const Piece &p : floor) {
                ++W;
                rows += p.w;
                int x = p.x, w = p.w, o = p.origin;
                while (w > 0) {
                    int take = std::min(w, C.run_end[x] - x);
                    out_c[C.sym[x]].push_back({C.lf[x], take, o});
                    ++sub;
                    r.tape.add(take, tw[C.sym[x]].len, isg(x));
                    x += take; o += take; w -= take;
                }
            }
            next.clear();
            for (int c = 0; c < C.alpha; ++c) {
                for (const Piece &p : out_c[c]) cut(p, step + 1, next);
                out_c[c].clear();
            }
            std::swap(floor, next);
        }
        if (W != fr.W || sub != fr.subpieces || rows != fr.rows || passes != fr.passes ||
            ngroups != Count(fr.groups.size()) || S != fr.S)
            fail(r, "instrumented wavefront differs from fw::wavefront");
        r.W = W; r.subpieces = sub; r.rows = rows; r.passes = passes;
        r.jumps8 = fr.l8.jumps; r.lines8 = fr.l8.lines;
    }
    // Step-0 instructions: the base's own symbols, one per run of C inside B.
    {
        std::vector<char> seen(C.alpha, 0);
        for (int i = l; i < h;) {
            int e = std::min(C.run_end[i], h);
            r.tape.add(e - i, tw[C.sym[i]].len, isg(i));
            ++r.rB;
            if (!seen[C.sym[i]]) { seen[C.sym[i]] = 1; ++r.sigmaB; }
            i = e;
        }
    }
    if (r.tape.bytes != n) fail(r, "tape bytes != covered bytes");

    // Byte words of the residual tokens: first symbol, then the exterior path from the origin.
    const Ints &tok = r.ind.residual.sym;
    Ints first_sym(r.groups, -1);
    for (int i = l; i < h; ++i) first_sym[tok[i - l]] = C.sym[i];
    r.words.assign(r.groups, Word{});
    std::set<std::pair<u64, Count>> dtok;   // distinct words in C's own alphabet
    for (Count g = 0; g < r.groups; ++g) {
        Word w = tw[first_sym[g]];
        Word t{u64(first_sym[g] + 1), BASE, 1};
        int x = fr.groups[g].origin;
        while (!(l <= x && x < h)) {
            w = concat(w, tw[C.sym[x]]);
            t = concat(t, Word{u64(C.sym[x] + 1), BASE, 1});
            x = C.lf[x];
        }
        r.words[g] = w;
        dtok.insert({t.h, t.len});
    }
    r.distinct_tok = Count(dtok.size());
    {
        Count total = 0;
        for (int i = 0; i < k; ++i) total += r.words[tok[i]].len;
        if (total != n) fail(r, "word byte lengths != covered bytes");
        std::set<std::pair<u64, Count>> d;
        for (const Word &w : r.words) d.insert({w.h, w.len});
        r.distinct = Count(d.size());
    }

    // Routing: P = residual LF (B-local). Q = P^-1; ascending runs of Q give the routing column A.
    const Ints &P = r.ind.residual.lf;
    Ints Q(k);
    for (int i = 0; i < k; ++i) Q[P[i]] = i;
    Ints runid(k);
    int des = 0;
    for (int t = 0; t < k; ++t) { if (t && Q[t] < Q[t - 1]) ++des; runid[t] = des; }
    r.route = des + 1;
    r.pieces = 1;
    for (int i = 0; i + 1 < k; ++i) r.pieces += P[i + 1] != P[i] + 1;
    {
        Ints A(k);
        for (int i = 0; i < k; ++i) A[i] = runid[P[i]];
        // stable standardisation of A equals P
        Ints cnt(r.route + 1, 0);
        for (int a : A) ++cnt[a + 1];
        for (int j = 0; j < r.route; ++j) cnt[j + 1] += cnt[j];
        bool ok = true;
        for (int i = 0; i < k; ++i) ok = ok && cnt[A[i]]++ == P[i];
        if (!ok) fail(r, "std(A) != P");
        if (ref::runs_of(A) != r.pieces) fail(r, "runs(A) != translation pieces");
    }
    if (r.route > r.groups) fail(r, "routing alphabet > G");
    if (r.pieces > r.rB + r.groups - r.sigmaB) fail(r, "pieces > r_B + G - sigma_B");
    if (r.word_runs - r.pieces > r.distinct_tok - 1) fail(r, "junction bound");
    if (r.word_runs < r.pieces) fail(r, "word runs < pieces");
    return r;
}

// induce() numbers residual tokens by group origin, but the wavefront's stable partition needs
// tokens numbered in the order of their LF images (each token's image is one contiguous block).
// Renumber tokens by image start: a renaming, so runs, LF, mark and words are unchanged.
void relabel_by_image(Level &r) {
    if (!r.valid) return;
    Column &R = r.ind.residual;
    const int k = int(R.sym.size()), a = R.alpha;
    Ints lo(a, k);
    for (int i = 0; i < k; ++i) lo[R.sym[i]] = std::min(lo[R.sym[i]], R.lf[i]);
    Ints order(a);
    for (int t = 0; t < a; ++t) order[t] = t;
    std::sort(order.begin(), order.end(), [&](int x, int y) { return lo[x] < lo[y]; });
    Ints rank(a);
    std::vector<Word> w(a);
    for (int j = 0; j < a; ++j) { rank[order[j]] = j; w[j] = r.words[order[j]]; }
    for (int &s : R.sym) s = rank[s];
    r.words = std::move(w);
    // The renamed column is a stable LF column: image blocks in token order, increasing inside.
    Ints cnt(a + 1, 0);
    for (int s : R.sym) ++cnt[s + 1];
    for (int j = 0; j < a; ++j) cnt[j + 1] += cnt[j];
    for (int i = 0; i < k; ++i) if (cnt[R.sym[i]]++ != R.lf[i]) { fail(r, "relabelled column is not stable LF"); break; }
}

// Nested against direct at the same base: residual LF and mark, distinct byte words.
void nested_vs_direct(Level &nest, const Level &direct) {
    if (nest.valid != direct.valid) { fail(nest, "nested valid"); return; }
    if (!nest.valid) return;
    if (nest.ind.residual.lf != direct.ind.residual.lf) fail(nest, "nested LF != direct");
    if (nest.ind.residual.mark != direct.ind.residual.mark) fail(nest, "nested mark != direct");
    if (nest.distinct != direct.distinct) fail(nest, "nested distinct words != direct");
    if (nest.route != direct.route || nest.pieces != direct.pieces) fail(nest, "nested routing != direct");
}

// Rows of C on LF cycles that meet [l, h): the bytes a base's words cover (n on a one-cycle block).
Count cover(const Column &C, int l, int h) {
    const int m = int(C.sym.size());
    std::vector<char> seen(m, 0);
    Count rows = 0;
    for (int i = l; i < h; ++i)
        for (int x = i; !seen[x]; x = C.lf[x]) { seen[x] = 1; ++rows; }
    return rows;
}

int selftest() {
    Count cases = 0, bad = 0, nests = 0, nbad = 0, columns = 0;
    std::string example;
    auto note = [&](const Level &r, const std::string &where) {
        if (r.bad && example.empty()) example = r.why + " at " + where;
    };
    auto enc = [](const Ints &s) { std::string t; for (int v : s) t += char('0' + v); return t; };
    auto one = [&](const Ints &s, int alpha, int l, int h) {
        Column C = ref::fw::column_of(s, alpha, l);
        Level r = level(C, byte_words(alpha), l, h, 0, nullptr, cover(C, l, h));
        require(r.valid, "selftest: invalid");
        note(r, enc(s) + " [" + std::to_string(l) + "," + std::to_string(h) + ")");
        bad += r.bad != 0;
        ++cases;
    };
    auto nest = [&](const Ints &s, int alpha, int l1, int h1, int l2, int h2) {
        Column C = ref::fw::column_of(s, alpha, l2);
        Level a = level(C, byte_words(alpha), l1, h1, 0, nullptr, cover(C, l1, h1));
        relabel_by_image(a);
        const Count n2 = cover(C, l2, h2);
        Level d = level(C, byte_words(alpha), l2, h2, 0, nullptr, n2);
        Level b = level(a.ind.residual, a.words, l2 - l1, h2 - l1, l1, nullptr, n2);
        nested_vs_direct(b, d);
        note(b, "nested " + enc(s));
        nbad += (a.bad || b.bad || d.bad);
        if (a.bad) note(a, "outer " + enc(s));
        ++nests;
    };
    for (int alpha : {2, 3}) {
        int top = alpha == 2 ? 9 : 6;
        for (int n = 1; n <= top; ++n) {
            Count total = 1;
            for (int k = 0; k < n; ++k) total *= alpha;
            for (Count code = 0; code < total; ++code) {
                Ints s(n);
                Count v = code;
                for (int k = 0; k < n; ++k) { s[k] = int(v % alpha); v /= alpha; }
                ++columns;
                for (int l = 0; l < n; ++l)
                    for (int h = l + 1; h <= n; ++h) one(s, alpha, l, h);
                if (alpha == 2 && n <= 7)
                    for (int l1 = 0; l1 < n; ++l1)
                        for (int h1 = l1 + 1; h1 <= n; ++h1)
                            for (int l2 = l1; l2 < h1; ++l2)
                                for (int h2 = l2 + 1; h2 <= h1; ++h2) nest(s, alpha, l1, h1, l2, h2);
            }
        }
    }
    std::mt19937 rng(20261208);
    Count random_cases = 0;
    for (int t = 0; t < 1000; ++t) {
        int alpha = 2 + int(rng() % 19), n = 2 + int(rng() % 3999);
        Ints s;
        while (int(s.size()) < n) {
            int c = int(rng() % alpha), len = 1 + int(rng() % (1 + int(rng() % 24)));
            for (int k = 0; k < len && int(s.size()) < n; ++k) s.push_back(c);
        }
        int a = int(rng() % n), b = int(rng() % n);
        if (a > b) std::swap(a, b);
        ++b;
        if (b - a > 600) b = a + 600;  // keep the nested reference walks small
        one(s, alpha, a, b);
        ++random_cases;
        int c = a + int(rng() % (b - a)), d = c + 1 + int(rng() % (b - c));
        nest(s, alpha, a, b, c, d);
    }
    std::cout << "C1 columns " << columns << " single cases " << cases << " (random " << random_cases
              << ") failing " << bad << "; nested comparisons " << nests << " failing " << nbad << '\n';
    if (!example.empty()) std::cout << "C1 first failure: " << example << '\n';
    return bad == 0 && nbad == 0 ? 0 : 1;
}

void row(const std::string &split, int id, const char *arm, int lev, int l, int h, Count n, Count V0, const Level &r) {
    const Tape &t = r.tape;
    std::cout << split << '\t' << id << '\t' << arm << '\t' << lev << '\t' << l << '\t' << h << '\t' << n << '\t'
              << V0 << '\t' << r.valid << '\t' << r.bad << '\t' << r.base << '\t' << r.groups << '\t' << r.literal
              << '\t' << r.S << '\t' << r.V << '\t' << r.word_runs << '\t' << r.distinct << '\t' << r.distinct_tok << '\t' << r.route << '\t'
              << r.pieces << '\t' << r.rB << '\t' << r.sigmaB << '\t' << r.W << '\t' << r.subpieces << '\t' << r.rows
              << '\t' << r.passes << '\t' << r.lines8 << '\t' << r.jumps8 << '\t' << t.instr << '\t' << t.bytes << '\t'
              << t.wide_bytes << '\t' << t.g_instr << '\t' << t.g_bytes << '\t' << t.g_wide_bytes << '\n';
    if (r.bad) std::cerr << split << '#' << id << ' ' << arm << lev << ": " << r.why << '\n';
}

void census(const std::string &dir, int blocks, const std::string &split) {
    std::cout << "split\tblock\tarm\tlevel\tl\th\tn\tV0\tvalid\tbad\tbase\tgroups\tliteral\tS\tV\tword_runs\tdistinct"
                 "\tdistinct_tok\troute\tpieces\trB\tsigmaB\tW\tsubpieces\trows\tpasses\tlines8\tjumps8\tinstr\tbytes\twide_bytes"
                 "\tg_instr\tg_bytes\tg_wide_bytes\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = ref::read_L(dir, id, primary);
        Column C = ref::from_bytes(L, primary);
        const int n = int(L.size());
        auto guid = ref::guid_rows(L, C);
        const Count V0 = ref::retained(C.sym, C.mark);
        // Bases (section 3).
        auto gf = ref::bucket_grid(L);
        std::array<int, 257> Cc{};
        for (auto c : L) ++Cc[c + 1];
        for (int c = 0; c < 256; ++c) Cc[c + 1] += Cc[c];
        const int l1 = gf[1], h1 = gf[4], l2 = Cc['"'], h2 = Cc['"' + 1];
        Ints psi(n);
        std::vector<unsigned char> F(n);
        for (int r = 0; r < n; ++r) { psi[C.lf[r]] = r; F[C.lf[r]] = L[r]; }
        std::array<int, 256> second{};
        for (int r = l2; r < h2; ++r) ++second[F[psi[r]]];
        int best = 0;
        for (int c = 1; c < 256; ++c) if (second[c] > second[best]) best = c;
        int l3 = l2;
        for (int c = 0; c < best; ++c) l3 += second[c];
        const int h3 = l3 + second[best];
        require(l1 <= l2 && h2 <= h1 && l2 <= l3 && h3 <= h2 && l3 < h3, "bases not nested");
        for (int r = l3; r < h3; ++r) require(F[r] == '"' && F[psi[r]] == best, "B3 rows");

        auto bw = byte_words(256);
        Level d1 = level(C, bw, l1, h1, 0, &guid, n);
        Level d2 = level(C, bw, l2, h2, 0, &guid, n);
        Level d3 = level(C, bw, l3, h3, 0, &guid, n);
        relabel_by_image(d1);
        Level n2 = level(d1.ind.residual, d1.words, l2 - l1, h2 - l1, l1, &guid, n);
        nested_vs_direct(n2, d2);
        relabel_by_image(n2);
        Level n3 = level(n2.ind.residual, n2.words, l3 - l2, h3 - l2, l2, &guid, n);
        nested_vs_direct(n3, d3);
        row(split, id, "direct", 1, l1, h1, n, V0, d1);
        row(split, id, "direct", 2, l2, h2, n, V0, d2);
        row(split, id, "direct", 3, l3, h3, n, V0, d3);
        row(split, id, "nested", 2, l2, h2, n, V0, n2);
        row(split, id, "nested", 3, l3, h3, n, V0, n3);
        std::cout.flush();
    }
}

int main(int argc, char **argv) try {
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return selftest();
    if (mode == "census" && argc == 5) { census(argv[2], std::stoi(argv[3]), argv[4]); return 0; }
    std::cerr << "usage: induction selftest | census DIR BLOCKS SPLIT\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}
