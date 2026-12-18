// Journal swarm task T1 (docs/journal/2026-12-08-routing-and-spelling/README.md, 16:52Z):
// rounds of largest-first, letter-disjoint segment induction against the routing alphabet.
//
// The exchange of a BWT column: bands are the runs of L in top (row) order; band b occupies
// rows [t, t+w) and LF sends them onto [s, s+w).  Segments cut [0, m) at the coincidences
// T ∩ B of the top and bottom tilings (MONODROMY 1 §5.2).  A round (MONODROMY 1 §5.4) is an
// independent set of segments: no letter has its top in one chosen segment and its image in
// one chosen segment, the same or another; a segment that holds a letter's top and image is in
// no round.  Chosen segments are removed together and the first return to what is left is again
// an exchange, each cell a letter (no merging of equal translations).
//
// Variants:
//   plain   largest segments (rows) first, greedy under the conflict rule;
//   chainfree  before every plain round, a free pass removes the exact segments alone;
//   chains0 / chainsonly0  as chains in round 0 only (chainsonly0: round 0 takes the exact
//           segments alone), plain afterwards;
//   chains  every eligible exact segment (one top band onto one bottom band) is taken first,
//           whole, without conflict among them (a chain is collapsed by multi-step return), then
//           largest-first under the conflict rule against everything taken.  If the exact
//           segments are all the segments (the whole cycle), the last is kept back.
// If a round finds no eligible segment while m > 1, one right-end Rauzy step is taken
// (U = the last min(w_A, w_B) rows) and counted separately as a fallback step.
//
// Checks: tops and bottoms partition [0, m) after every removal; Kac (Σ w·h = n) after every
// removal; at the end m = 1, h = n and the band's word hash equals a direct LF walk's.
//
// Modes:
//   rounds windows OUT_BLOCKS OUT_TRACE w00.bin ...   every block of >= 65,536 rows
//   rounds column FILE [TRACE]                        a raw cyclic BWT column (bytes), one block
//   rounds text FILE SIZES PERMS SEED OUT             BWT of cyclic prefixes of a text, with
//                                                     PERMS random alphabet relabellings each
//   rounds decode OUT_PREFIX BLOCKLIST w00.bin ...    write chosen blocks' texts (inverse BWT)
//   rounds header                                     print the CSV header
#include "bzip2_unpack.hpp"

#include <cmath>
#include <cstdio>
#include <cstring>
#include <numeric>
#include <random>
#include <sstream>

using i64 = long long;
using u64 = std::uint64_t;
static const u64 BASE = 1000003ULL;

struct Band {
    int t, s, w;
    i64 h;
    u64 H, P;  // hash of the band's word and BASE^h, both mod 2^64
};

[[noreturn]] void fail(const std::string& msg) {
    std::cerr << "FAIL: " << msg << '\n';
    std::exit(3);
}

// ---------------------------------------------------------------- structure of the column
struct Profile { int q, kappa, kappa_plus, rho; };

// q, κ (endpoint cycles of τ, MONODROMY / 16:52Z stratum theorem), κ⁺ (cycles of positive
// order) and ρ = 1 + des(β) for runs given as symbols in top order.
Profile profile(const std::vector<int>& sym) {
    const int r = sym.size();
    std::vector<int> bottom(r + 2), sigma(r + 1);
    std::iota(bottom.begin(), bottom.end(), 0);
    std::stable_sort(bottom.begin() + 1, bottom.end() - 1,
                     [&](int a, int b) { return sym[a - 1] < sym[b - 1]; });
    for (int i = 0; i <= r; ++i) sigma[bottom[i]] = bottom[i + 1] - 1;
    Profile p{0, 0, 0, 1};
    std::array<bool, 256> seen{};
    for (int c : sym) if (!seen[c]) { seen[c] = true; ++p.q; }
    for (int i = 0; i <= r; ++i) if (sigma[i] >= 0) {
        int v = i, angle = 0;
        do { int w = sigma[v]; sigma[v] = -1; angle += (v > 0 && v < r); v = w; } while (v != i);
        ++p.kappa;
        if (angle - 1 > 0) ++p.kappa_plus;
    }
    // β: top indices (runs numbered 0..r-1 in L order) read in bottom order.
    for (int i = 1; i + 1 < r + 1; ++i) if (bottom[i] > bottom[i + 1]) ++p.rho;
    return p;
}

// ---------------------------------------------------------------- removal = first return
// Remove U (sorted disjoint row intervals) from the exchange; survivors' images inside U are
// carried through the removed pieces until they leave U (any number of steps; U must hold no
// whole cycle).  Returns the new bands in top order; m is updated.  orig maps current rows to
// original rows and is updated too.
std::vector<Band> remove_set(const std::vector<Band>& bands, int& m,
                             const std::vector<std::pair<int, int>>& U, std::vector<int>& orig) {
    std::vector<Band> rem, surv;
    rem.reserve(bands.size());
    surv.reserve(bands.size());
    size_t u = 0;
    for (const Band& b : bands) {
        int k = 0;
        while (k < b.w) {
            const int x = b.t + k;
            while (u < U.size() && U[u].second <= x) ++u;
            int len;
            bool inside;
            if (u < U.size() && U[u].first <= x) { inside = true; len = std::min(b.w - k, U[u].second - x); }
            else { inside = false; len = (u < U.size()) ? std::min(b.w - k, U[u].first - x) : b.w - k; }
            Band piece{x, b.s + k, len, b.h, b.H, b.P};
            (inside ? rem : surv).push_back(piece);
            k += len;
        }
    }
    std::vector<int> remT(rem.size());
    for (size_t i = 0; i < rem.size(); ++i) remT[i] = rem[i].t;
    std::vector<Band> out;
    out.reserve(surv.size() * 2);
    std::vector<Band> stack;
    size_t guard = 0;
    for (const Band& sv : surv) {
        stack.push_back(sv);
        while (!stack.empty()) {
            Band it = stack.back();
            stack.pop_back();
            if (++guard > 400000000ULL) fail("removal does not terminate (cycle inside U?)");
            const int x = it.s;
            auto ub = std::upper_bound(remT.begin(), remT.end(), x);
            const long k = long(ub - remT.begin()) - 1;
            if (k >= 0 && x < rem[k].t + rem[k].w) {
                const Band& a = rem[k];
                const int len = std::min(it.w, a.t + a.w - x);
                Band comp{it.t, a.s + (x - a.t), len, it.h + a.h, it.H * a.P + a.H, it.P * a.P};
                if (len < it.w) stack.push_back(Band{it.t + len, it.s + len, it.w - len, it.h, it.H, it.P});
                stack.push_back(comp);
            } else {
                const int lim = (ub == remT.end()) ? it.w : std::min(it.w, *ub - x);
                out.push_back(Band{it.t, it.s, lim, it.h, it.H, it.P});
                if (lim < it.w) stack.push_back(Band{it.t + lim, it.s + lim, it.w - lim, it.h, it.H, it.P});
            }
        }
    }
    // Renumber.
    std::vector<int> ustart(U.size()), before(U.size() + 1, 0);
    for (size_t i = 0; i < U.size(); ++i) {
        ustart[i] = U[i].first;
        before[i + 1] = before[i] + (U[i].second - U[i].first);
    }
    auto shift = [&](int x) {
        const long i = std::upper_bound(ustart.begin(), ustart.end(), x) - ustart.begin();
        return x - before[i];
    };
    for (Band& b : out) { b.t = shift(b.t); b.s = shift(b.s); }
    std::sort(out.begin(), out.end(), [](const Band& a, const Band& b) { return a.t < b.t; });
    m -= before[U.size()];
    {
        std::vector<int> no;
        no.reserve(m);
        size_t j = 0;
        for (int x = 0; x < int(orig.size()); ++x) {
            while (j < U.size() && U[j].second <= x) ++j;
            if (j < U.size() && U[j].first <= x) continue;
            no.push_back(orig[x]);
        }
        orig.swap(no);
    }
    return out;
}

void check_partition(const std::vector<Band>& bands, int m, i64 n) {
    int x = 0;
    i64 kac = 0;
    for (const Band& b : bands) {
        if (b.t != x || b.w <= 0) fail("tops do not partition");
        x += b.w;
        kac += i64(b.w) * b.h;
    }
    if (x != m) fail("tops do not cover");
    std::vector<int> ord(bands.size());
    std::iota(ord.begin(), ord.end(), 0);
    std::sort(ord.begin(), ord.end(), [&](int a, int b) { return bands[a].s < bands[b].s; });
    x = 0;
    for (int i : ord) { if (bands[i].s != x) fail("bottoms do not partition"); x += bands[i].w; }
    if (kac != n) fail("Kac sum " + std::to_string(kac) + " != n " + std::to_string(n));
}

int routing_alphabet(const std::vector<Band>& bands) {
    std::vector<int> ord(bands.size());
    std::iota(ord.begin(), ord.end(), 0);
    std::sort(ord.begin(), ord.end(), [&](int a, int b) { return bands[a].s < bands[b].s; });
    int rho = 1;
    for (size_t i = 0; i + 1 < ord.size(); ++i) if (ord[i] > ord[i + 1]) ++rho;
    return rho;
}

// ---------------------------------------------------------------- one round
struct RoundStat { int m, d, segments, eligible, taken, exact_taken, removed, rho, fallback; };  // fallback: 1 Rauzy step, 2 free chain pass

// Choose the round's segments; returns U (empty if none eligible).
std::vector<std::pair<int, int>> choose(const std::vector<Band>& bands, int m, bool chains,
                                        bool only_exact, RoundStat& st) {
    const int d = bands.size();
    std::vector<int> tops(d), bots(d), bord(d);
    std::iota(bord.begin(), bord.end(), 0);
    std::sort(bord.begin(), bord.end(), [&](int a, int b) { return bands[a].s < bands[b].s; });
    for (int i = 0; i < d; ++i) { tops[i] = bands[i].t; bots[i] = bands[bord[i]].s; }
    std::vector<int> cuts{0};
    {
        int i = 1, j = 1;
        while (i < d && j < d) {
            if (tops[i] == bots[j]) { cuts.push_back(tops[i]); ++i; ++j; }
            else if (tops[i] < bots[j]) ++i;
            else ++j;
        }
    }
    cuts.push_back(m);
    const int k = cuts.size() - 1;
    auto seg = [&](int x) { return int(std::upper_bound(cuts.begin(), cuts.end(), x) - cuts.begin()) - 1; };
    std::vector<int> segT(d), segB(d), ntop(k, 0), nbot(k, 0), topLo(k, -1), botLo(k, -1);
    std::vector<char> elig(k, 1);
    {
        int sg = 0;
        for (int i = 0; i < d; ++i) {
            while (cuts[sg + 1] <= bands[i].t) ++sg;
            segT[i] = sg;
            if (topLo[sg] < 0) topLo[sg] = i;
            ++ntop[sg];
        }
        sg = 0;
        for (int j = 0; j < d; ++j) {
            const int b = bord[j];
            while (cuts[sg + 1] <= bands[b].s) ++sg;
            segB[b] = sg;
            if (botLo[sg] < 0) botLo[sg] = j;
            ++nbot[sg];
        }
    }
    (void)seg;
    for (int i = 0; i < d; ++i) if (segT[i] == segB[i]) elig[segT[i]] = 0;
    std::vector<char> taken(k, 0), forb(k, 0);
    auto apply = [&](int g) {
        for (int i = topLo[g]; i < topLo[g] + ntop[g]; ++i) forb[segB[i]] = 1;
        for (int j = botLo[g]; j < botLo[g] + nbot[g]; ++j) forb[segT[bord[j]]] = 1;
    };
    st.segments = k;
    st.eligible = 0;
    st.exact_taken = 0;
    for (int g = 0; g < k; ++g) st.eligible += elig[g];
    if (chains) {
        for (int g = 0; g < k; ++g)
            if (elig[g] && ntop[g] == 1 && nbot[g] == 1) { taken[g] = 1; ++st.exact_taken; }
        // Exact segments covering everything form the whole cycle: keep the last one back.
        if (st.exact_taken == k) { taken[k - 1] = 0; --st.exact_taken; }
        for (int g = 0; g < k; ++g) if (taken[g]) apply(g);
    }
    std::vector<int> order;
    for (int g = 0; g < k; ++g) if (elig[g] && !taken[g]) order.push_back(g);
    std::stable_sort(order.begin(), order.end(), [&](int a, int b) {
        return cuts[a + 1] - cuts[a] > cuts[b + 1] - cuts[b];
    });
    for (int g : order) {
        if (only_exact) break;
        if (forb[g]) continue;
        taken[g] = 1;
        apply(g);
    }
    std::vector<std::pair<int, int>> U;
    st.taken = 0;
    for (int g = 0; g < k; ++g) if (taken[g]) {
        ++st.taken;
        if (!U.empty() && U.back().second == cuts[g]) U.back().second = cuts[g + 1];
        else U.push_back({cuts[g], cuts[g + 1]});
    }
    return U;
}

struct RunResult {
    int R = 0, F = 0, chain_passes = 0;
    i64 sum_d = 0;
    int max_d = 0, max_rho = 0;
    i64 steps_equiv = 0;
    std::vector<RoundStat> trace;
};

// variant 0 plain; 1 chains every round; 2 chains in round 0 only, then plain;
// 3 round 0 removes the exact chains alone, then plain; 4 before every plain round a free pass
// removes the exact segments alone (not counted in R; counted as chain passes).
RunResult induce(std::vector<Band> bands, i64 n, const std::vector<int>& Lsym,
                 const std::vector<int>& LF, int variant) {
    RunResult res;
    int m = n;
    std::vector<int> orig(n);
    std::iota(orig.begin(), orig.end(), 0);
    check_partition(bands, m, n);
    while (m > 1) {
        RoundStat st{};
        st.m = m;
        st.d = bands.size();
        st.rho = routing_alphabet(bands);
        res.sum_d += st.d;
        res.max_d = std::max(res.max_d, st.d);
        res.max_rho = std::max(res.max_rho, st.rho);
        const int round = res.trace.size();
        if (variant == 4) {
            // Free chain collapse before every round: the exact segments alone, not a round.
            RoundStat cs = st;
            auto C = choose(bands, m, true, true, cs);
            if (!C.empty()) {
                const int before = m;
                bands = remove_set(bands, m, C, orig);
                cs.removed = before - m;
                cs.fallback = 2;
                check_partition(bands, m, n);
                res.trace.push_back(cs);
                ++res.chain_passes;
                if (m == 1) break;
                st.m = m;
                st.d = bands.size();
                st.rho = routing_alphabet(bands);
                res.sum_d += st.d;
                res.max_d = std::max(res.max_d, st.d);
                res.max_rho = std::max(res.max_rho, st.rho);
            }
        }
        const bool chains = variant == 1 || ((variant == 2 || variant == 3) && round == 0);
        auto U = choose(bands, m, chains, variant == 3 && round == 0, st);
        st.fallback = U.empty();
        if (U.empty()) {
            const Band& A = bands.back();
            int bi = 0;
            for (int i = 0; i < int(bands.size()); ++i) if (bands[i].s + bands[i].w == m) bi = i;
            const Band& B = bands[bi];
            if (&A == &B) fail("right end is a fixed band: not a single cycle");
            const int cut = std::min(A.w, B.w);
            U.push_back({m - cut, m});
            ++res.F;
        } else {
            ++res.R;
        }
        const int before = m;
        bands = remove_set(bands, m, U, orig);
        st.removed = before - m;
        check_partition(bands, m, n);
        res.trace.push_back(st);
    }
    if (bands.size() != 1 || bands[0].h != n) fail("did not end in one row of height n");
    // Hash check against a direct walk from the surviving row.
    u64 H = 0;
    int x = orig[0];
    for (i64 i = 0; i < n; ++i) { H = H * BASE + u64(Lsym[x] + 1); x = LF[x]; }
    if (H != bands[0].H) fail("word hash differs from the direct walk");
    return res;
}

// ---------------------------------------------------------------- inputs
struct Block {
    std::vector<int> sym;    // run symbols in top order
    std::vector<Band> bands; // initial bands
    std::vector<int> L, LF;
    i64 n;
};

Block from_runs(const Column& col) {
    Block b;
    b.n = col.n;
    b.L.resize(col.n);
    b.LF.resize(col.n);
    for (const Run& r : col.runs) {
        b.sym.push_back(r.symbol);
        b.bands.push_back(Band{r.source, r.dest, r.len, 1, u64(r.symbol + 1), BASE});
        for (int i = 0; i < r.len; ++i) { b.L[r.source + i] = r.symbol; b.LF[r.source + i] = r.dest + i; }
    }
    return b;
}

Column column_from_L(const std::vector<unsigned char>& L) {
    Column col;
    std::array<int, 256> counts{};
    for (unsigned char c : L) {
        if (col.runs.empty() || col.runs.back().symbol != c) col.runs.push_back({col.n, 0, 0, c});
        col.runs.back().len++;
        counts[c]++;
        col.n++;
    }
    int sum = 0;
    for (int& c : counts) { int o = c; c = sum; sum += o; }
    for (auto& r : col.runs) { r.dest = counts[r.symbol]; counts[r.symbol] += r.len; }
    return col;
}

bool single_cycle(const std::vector<int>& LF) {
    int x = 0;
    size_t len = 0;
    do { x = LF[x]; ++len; } while (x != 0 && len <= LF.size());
    return len == LF.size();
}

// Sorted cyclic rotations by prefix doubling; returns L.
std::vector<unsigned char> cyclic_bwt(const std::vector<unsigned char>& T) {
    const int n = T.size();
    std::vector<int> sa(n), rk(n), tmp(n), cnt(std::max(256, n) + 1);
    for (int i = 0; i < n; ++i) { sa[i] = i; rk[i] = T[i]; }
    std::sort(sa.begin(), sa.end(), [&](int a, int b) { return rk[a] < rk[b]; });
    for (int k = 1;; k <<= 1) {
        // sort by (rk[i], rk[i+k]) with counting sort on the second key via shifted order
        std::vector<int> sa2(n);
        for (int i = 0; i < n; ++i) sa2[i] = (sa[i] - k % n + n) % n;
        const int classes = *std::max_element(rk.begin(), rk.end()) + 1;
        std::fill(cnt.begin(), cnt.begin() + classes + 1, 0);
        for (int i = 0; i < n; ++i) cnt[rk[i] + 1]++;
        for (int c = 0; c < classes; ++c) cnt[c + 1] += cnt[c];
        for (int i = 0; i < n; ++i) sa[cnt[rk[sa2[i]]]++] = sa2[i];
        tmp[sa[0]] = 0;
        for (int i = 1; i < n; ++i) {
            const int a = sa[i - 1], b = sa[i];
            tmp[b] = tmp[a] + (rk[a] != rk[b] || rk[(a + k) % n] != rk[(b + k) % n]);
        }
        rk.swap(tmp);
        if (rk[sa[n - 1]] == n - 1 || k >= n) break;
    }
    std::vector<unsigned char> L(n);
    for (int i = 0; i < n; ++i) L[i] = T[(sa[i] + n - 1) % n];
    return L;
}

// ---------------------------------------------------------------- output
const char* HEAD =
    "source,block,n,r,q,rho,kappa,kappa_plus,"
    "R_plain,F_plain,sumd_r_plain,maxd_r_plain,maxrho_plain,"
    "R_chains,F_chains,sumd_r_chains,maxd_r_chains,maxrho_chains,"
    "R_chains0,F_chains0,sumd_r_chains0,maxd_r_chains0,maxrho_chains0,"
    "R_chainsonly0,F_chainsonly0,sumd_r_chainsonly0,maxd_r_chainsonly0,maxrho_chainsonly0,"
    "R_chainfree,F_chainfree,sumd_r_chainfree,maxd_r_chainfree,maxrho_chainfree,chain_passes_chainfree,"
    "first_fallback_m_plain,first_fallback_m_chains,first_fallback_m_chains0,first_fallback_m_chainsonly0,first_fallback_m_chainfree";

void emit(std::ostream& out, std::ostream* trace, const std::string& source, int number, const Block& b) {
    const Profile p = profile(b.sym);
    const int r = b.sym.size();
    std::ostringstream row;
    row << source << ',' << number << ',' << b.n << ',' << r << ',' << p.q << ',' << p.rho << ','
        << p.kappa << ',' << p.kappa_plus;
    static const char* names[5] = {"plain", "chains", "chains0", "chainsonly0", "chainfree"};
    int first_fb[5] = {0, 0, 0, 0, 0};
    for (int v = 0; v < 5; ++v) {
        RunResult res = induce(b.bands, b.n, b.L, b.LF, v);
        row << ',' << res.R << ',' << res.F << ',' << double(res.sum_d) / r << ','
            << double(res.max_d) / r << ',' << res.max_rho;
        if (v == 4) row << ',' << res.chain_passes;
        for (const auto& st : res.trace) if (st.fallback == 1) { first_fb[v] = st.m; break; }
        if (trace) {
            int i = 0;
            for (const auto& st : res.trace)
                *trace << source << ',' << number << ',' << names[v] << ',' << i++ << ','
                       << st.m << ',' << st.d << ',' << st.segments << ',' << st.eligible << ','
                       << st.taken << ',' << st.exact_taken << ',' << st.removed << ',' << st.rho << ','
                       << int(st.fallback) << '\n';
        }
    }
    for (int v = 0; v < 5; ++v) row << ',' << first_fb[v];
    out << row.str() << '\n';
    out.flush();
}

const char* TRACE_HEAD = "source,block,variant,round,m,d,segments,eligible,taken,exact_taken,removed,rho,fallback";

std::vector<unsigned char> read_file(const char* path) {
    std::ifstream s(path, std::ios::binary);
    if (!s) fail(std::string("cannot read ") + path);
    return std::vector<unsigned char>((std::istreambuf_iterator<char>(s)), {});
}

template <class F> void for_blocks(int argc, char** argv, int first, F f) {
    constexpr std::uint64_t magic = 0x314159265359ULL, mask = (1ULL << 48) - 1;
    for (int file = first; file < argc; ++file) {
        std::vector<Byte> bytes = read_file(argv[file]);
        Reader in{bytes, 0};
        int nwhole = 0;
        std::uint64_t window = 0;
        try {
            while (in.bit < bytes.size() * 8) {
                window = ((window << 1) | in.read(1)) & mask;
                if (window == magic) {
                    auto col = unpack(in);
                    f(argv[file], nwhole++, col);
                    window = 0;
                }
            }
        } catch (Incomplete&) {}
    }
}

std::vector<unsigned char> inverse_bwt(const Column& col) {
    Block b = from_runs(col);
    std::vector<unsigned char> T(b.n);
    // bzip2: the original text's last byte is L[primary]; walk LF backwards.
    int x = col.primary;
    for (i64 i = b.n - 1; i >= 0; --i) { T[i] = b.L[x]; x = b.LF[x]; }
    return T;
}

int main(int argc, char** argv) {
    if (argc < 2) fail("usage: see the header comment");
    const std::string mode = argv[1];
    if (mode == "header") {
        std::cout << HEAD << '\n';
    } else if (mode == "windows") {
        std::ofstream out(argv[2]), trace(argv[3]);
        out << HEAD << '\n';
        trace << TRACE_HEAD << '\n';
        for_blocks(argc, argv, 4, [&](const char* name, int number, const Column& col) {
            if (col.n < 65536) return;
            std::string src = name;
            src = src.substr(src.find_last_of('/') + 1);
            Block b = from_runs(col);
            if (!single_cycle(b.LF)) { std::cerr << src << ' ' << number << ": not one cycle\n"; return; }
            emit(out, &trace, src, number, b);
            std::cerr << src << ' ' << number << " done\n";
        });
    } else if (mode == "column") {
        auto L = read_file(argv[2]);
        Block b = from_runs(column_from_L(L));
        if (!single_cycle(b.LF)) fail("not one cycle");
        std::ofstream tr;
        std::ostream* tp = nullptr;
        if (argc > 3) { tr.open(argv[3]); tr << TRACE_HEAD << '\n'; tp = &tr; }
        std::cout << HEAD << '\n';
        emit(std::cout, tp, argv[2], 0, b);
    } else if (mode == "decode") {
        // decode OUT_PREFIX "w00.bin:1,w03.bin:5" files...
        std::string want = std::string(",") + argv[3] + ",";
        for_blocks(argc, argv, 4, [&](const char* name, int number, const Column& col) {
            std::string src = name;
            src = src.substr(src.find_last_of('/') + 1);
            const std::string key = "," + src + ":" + std::to_string(number) + ",";
            if (want.find(key) == std::string::npos) return;
            auto T = inverse_bwt(col);
            // check: BWT of T must reproduce L (bzip2 sorts rotations of the block)
            auto L = cyclic_bwt(T);
            Block b = from_runs(col);
            for (i64 i = 0; i < b.n; ++i) if (L[i] != b.L[i]) fail("inverse BWT check failed " + key);
            std::ofstream o(std::string(argv[2]) + src + "-" + std::to_string(number) + ".txt", std::ios::binary);
            o.write(reinterpret_cast<const char*>(T.data()), T.size());
            std::cerr << key << " decoded and checked\n";
        });
    } else if (mode == "text") {
        // text FILE SIZES(comma) PERMS SEED OUT TRACE
        auto T = read_file(argv[2]);
        std::vector<int> sizes;
        {
            std::stringstream ss(argv[3]);
            std::string tok;
            while (std::getline(ss, tok, ',')) sizes.push_back(std::stoi(tok));
        }
        const int perms = std::stoi(argv[4]);
        std::mt19937_64 rng(std::stoull(argv[5]));
        std::ofstream out(argv[6], std::ios::app), trace(argv[7], std::ios::app);
        std::string base = argv[2];
        base = base.substr(base.find_last_of('/') + 1);
        for (int sz : sizes) {
            if (sz > int(T.size())) continue;
            for (int p = 0; p <= perms; ++p) {
                std::array<int, 256> rel;
                std::iota(rel.begin(), rel.end(), 0);
                if (p) std::shuffle(rel.begin(), rel.end(), rng);
                std::vector<unsigned char> pre(T.begin(), T.begin() + sz);
                for (auto& c : pre) c = rel[c];
                auto L = cyclic_bwt(pre);
                Block b = from_runs(column_from_L(L));
                if (!single_cycle(b.LF)) { std::cerr << "skip " << sz << " p" << p << ": not one cycle\n"; continue; }
                emit(out, &trace, base + "@" + std::to_string(sz) + "#p" + std::to_string(p), p, b);
            }
            std::cerr << base << " size " << sz << " done\n";
        }
    } else {
        fail("unknown mode");
    }
}
