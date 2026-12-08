// C2 and C3 of research/synthesis/placement-against-spelling/README.md (frozen protocol).
// c++ -O2 -std=c++17 fields.cpp -o fields
// ./fields COLS_DIR SPLIT COUNT [audit]   (COLS_DIR from interval-cut-position-census/checker/prep.cpp)
// Prints one TSV row per block, then totals and the depth histograms.
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Ints = std::vector<int>;
static void require(bool v, const char *m) { if (!v) throw std::runtime_error(m); }

static bool hexc(unsigned char c) {
    return (c >= '0' && c <= '9') || (c >= 'A' && c <= 'F') || (c >= 'a' && c <= 'f');
}
static const int CAP = 64;  // LCP cap; a depth above CAP is reported as CAP + 1

struct Totals {
    long long blocks = 0, n = 0, fields = 0, members = 0, vs = 0, cand = 0, intervals = 0;
    long long c2_bad = 0, c2_place_bad = 0, wit = 0, wit_bad = 0, nonfield_dollars = 0;
    long long route_a = 0, route_b = 0, route_bF = 0, trieF = 0, trieLF = 0, vprefix = 0;
    std::array<long long, CAP + 2> dm{}, dmF{}, dn{}, dnF{};
};

int main(int argc, char **argv) try {
    require(argc >= 4, "usage: fields COLS_DIR SPLIT COUNT [audit]");
    std::string dir = std::string(argv[1]) + "/" + argv[2] + "/";
    int count = std::stoi(argv[3]);
    bool audit = argc > 4;
    Totals T;
    std::printf("block\tn\tfields\tmembers\tV_S\tcandidates\tS_intervals\troute_a\troute_b\troute_bF\tc2_bad\twitness_bad\n");
    for (int b = 0; b < count; ++b) {
        std::ifstream f(dir + std::to_string(b) + ".L", std::ios::binary);
        Bytes L((std::istreambuf_iterator<char>(f)), {});
        int primary;
        std::ifstream(dir + std::to_string(b) + ".primary") >> primary;
        const int n = int(L.size());
        // C[c]: bucket starts (free from the histogram); psi: F-row -> L-row (forward link).
        std::array<int, 257> C{};
        for (auto c : L) ++C[c + 1];
        for (int c = 0; c < 256; ++c) C[c + 1] += C[c];
        Bytes F(n);
        for (int c = 0; c < 256; ++c) for (int r = C[c]; r < C[c + 1]; ++r) F[r] = (unsigned char)c;
        Ints psi(n), lf(n);
        {
            std::array<int, 256> at{};
            for (int c = 0; c < 256; ++c) at[c] = C[c];
            for (int r = 0; r < n; ++r) { psi[at[L[r]]] = r; lf[r] = at[L[r]]++; }
        }
        // Text and rows: walking psi from the primary spells w (as prep.cpp checks).
        // Row r_k reached after k + 1 steps has L = w[k], so it is the row of rotation k + 1.
        Bytes w(n);
        Ints rowOf(n), rotOf(n);
        for (int k = 0, r = primary; k < n; ++k) {
            r = psi[r];
            w[k] = L[r];
            rowOf[(k + 1) % n] = r;
        }
        for (int i = 0; i < n; ++i) rotOf[rowOf[i]] = i;
        for (int r = 0; r < n; ++r) require(F[r] == w[rotOf[r]], "F is not the rotation's first byte");
        for (int r = 0; r < n; ++r) require(lf[r] == rowOf[(rotOf[r] + n - 1) % n], "LF is not the rotation map");
        auto at = [&](long long i) { return w[(size_t)(((i % n) + n) % n)]; };
        // Fields and phases (truth, from w).
        Ints phase(n, -1);           // phase of each row, 1..36 for members, 0 for '$', 37 after
        Ints fieldStart;             // text position of each field's '$'
        for (int i = 0; i < n; ++i) {
            if (w[i] != '$') continue;
            bool ok = true;
            for (int j = 1; j <= 36 && ok; ++j) {
                unsigned char c = at(i + j);
                ok = (j == 9 || j == 14 || j == 19 || j == 24) ? c == '-' : hexc(c);
            }
            if (!ok) continue;
            fieldStart.push_back(i);
            for (int j = 0; j <= 37; ++j) {
                int r = rowOf[(i + j) % n];
                if (j >= 1 && j <= 36) { require(phase[r] == -1, "overlapping fields"); phase[r] = j; }
            }
        }
        const int nf = int(fieldStart.size());
        // Every '$' in the block is a field start (C2's placement by key relies on it).
        int dollars = C['$' + 1] - C['$'];
        // ---------------- C2: producer given membership and phase ----------------
        // Given only R_1..R_36 (sorted rows), L and the histogram. Field ids are ranks in R_36.
        long long c2_bad = 0, place_bad = 0, nonfieldDollars = 0;
        {
            std::vector<Ints> R(38);
            for (int r = 0; r < n; ++r) if (phase[r] >= 1 && phase[r] <= 36) R[phase[r]].push_back(r);
            for (int j = 1; j <= 36; ++j) require(int(R[j].size()) == nf, "phase size");
            std::vector<Bytes> spell(nf, Bytes(36));
            Ints id(nf), endRow(nf), dollarRow(nf), dollarRowOf(nf, -1), dollarRank(n, -1);
            for (int r = 0, q = 0; r < n; ++r) if (L[r] == '$') dollarRank[r] = q++;
            for (int k = 0; k < nf; ++k) id[k] = k;  // R_36 order
            // phase 37 rows: psi of R_36 rows (one select per field; reported, not a walk)
            for (int k = 0; k < nf; ++k) endRow[k] = psi[R[36][k]];
            for (int j = 36; j >= 1; --j) {
                for (int k = 0; k < nf; ++k) spell[id[k]][j - 1] = F[R[j][k]];
                // stable letter matching R_j (by L) -> R_{j-1} (by F); R_0 is the '$' bucket
                Ints next(nf);
                std::array<std::vector<int>, 256> byF;
                if (j > 1) {
                    for (int k = 0; k < nf; ++k) byF[F[R[j - 1][k]]].push_back(k);
                }
                if (j == 1) {
                    // R_1 -> '$' bucket: the q-th row of the whole column with L = '$' maps to
                    // C['$'] + q (a prefix count of '$' in L, one streaming pass). The '$' bucket
                    // can also hold '$' rows that are not fields (an RLE1 count byte inside the GUID).
                    for (int k = 0; k < nf; ++k) next[k] = -1;
                    Ints dollarAt(nf);
                    for (int k = 0; k < nf; ++k) dollarAt[k] = C['$'] + dollarRank[R[1][k]];
                    for (int k = 0; k < nf; ++k) dollarRowOf[id[k]] = dollarAt[k];
                    break;
                }
                std::array<int, 256> used{};
                for (int k = 0; k < nf; ++k) {
                    unsigned char c = L[R[j][k]];
                    require(used[c] < int(byF[c].size()), "matching ran out");
                    next[byF[c][used[c]++]] = id[k];
                }
                id = next;
            }
            for (int k = 0; k < nf; ++k) dollarRow[k] = dollarRowOf[k];
            // Truth: compare against w.
            for (int fi = 0; fi < nf; ++fi) {
                // which field is this? the one whose '$' row is dollarRow[fi]
                int i = rotOf[dollarRow[fi]];
                bool ok = w[i] == '$';
                for (int j = 1; j <= 36 && ok; ++j) ok = spell[fi][j - 1] == at(i + j);
                ok = ok && endRow[fi] == rowOf[(i + 37) % n];
                if (!ok) ++c2_bad;
                if (dollarRow[fi] - C['$'] < 0 || dollarRow[fi] >= C['$' + 1]) ++place_bad;
            }
            nonfieldDollars = dollars - nf;
        }
        // ---------------- C3: membership census ----------------
        // class: -1 non-member, 1..36 member phase. Candidates: F hex or '-'.
        Ints cls(n, -1);
        long long members = 0, vs = 0, cand = 0, intervals = 0;
        for (int r = 0; r < n; ++r) if (phase[r] >= 1 && phase[r] <= 36) { cls[r] = phase[r]; ++members; }
        // Open retained rows: L-runs of width <= 16
        for (int s = 0; s < n;) {
            int e = s + 1;
            while (e < n && L[e] == L[s]) ++e;
            if (e - s <= 16) for (int r = s; r < e; ++r) if (cls[r] > 0) ++vs;
            s = e;
        }
        // Reproduction guard: Open visits on the [QPL]\d+$ prefix that open-residual-run-floor's
        // guid_hex class also counts (rotations starting at the prefix's bytes, '$' included).
        long long vprefix = 0;
        {
            std::vector<char> thin(n, 0);
            for (int s = 0; s < n;) { int e = s + 1; while (e < n && L[e] == L[s]) ++e; if (e - s <= 16) for (int r = s; r < e; ++r) thin[r] = 1; s = e; }
            for (int i0 : fieldStart) {
                int k = 1;
                while (k < 16 && at(i0 - k) >= '0' && at(i0 - k) <= '9') ++k;
                unsigned char q = at(i0 - k);
                if (k > 1 && (q == 'Q' || q == 'P' || q == 'L')) {
                    for (int t = 0; t <= k; ++t) vprefix += thin[rowOf[((i0 - t) % n + n) % n]];
                }
            }
        }
        T.vprefix += vprefix;
        for (int r = 0; r < n; ++r) {
            if (hexc(F[r]) || F[r] == '-') ++cand;
            bool in = cls[r] > 0, prev = cls[(r + n - 1) % n] > 0;
            if (in && !prev) ++intervals;
        }
        if (members == n) intervals = 1;
        // adjacent capped LCP: lcp[r] = LCP(row r-1, row r)
        Ints lcp(n, 0);
        for (int r = 1; r < n; ++r) {
            int a = rotOf[r - 1], c = rotOf[r], k = 0;
            while (k < CAP && at(a + k) == at(c + k)) ++k;
            lcp[r] = k;
        }
        // sparse table for range-min over lcp
        int lg = 1;
        while ((1 << lg) <= n) ++lg;
        std::vector<Ints> sp(lg, Ints(n));
        sp[0] = lcp;
        for (int t = 1; t < lg; ++t)
            for (int r = 0; r + (1 << t) <= n; ++r) sp[t][r] = std::min(sp[t - 1][r], sp[t - 1][r + (1 << (t - 1))]);
        auto rmq = [&](int lo, int hi) {  // min lcp[lo..hi], lo <= hi
            int t = 31 - __builtin_clz(unsigned(hi - lo + 1));
            return std::min(sp[t][lo], sp[t][hi - (1 << t) + 1]);
        };
        auto lcpRows = [&](int x, int y) { if (x > y) std::swap(x, y); return x == y ? CAP : rmq(x + 1, y); };
        // For each candidate row, the max LCP with a row of different class, (a) same L, (b) any L.
        Ints hL(n, -1), hF(n, -1), witL(n, -1);
        for (int dirn = 0; dirn < 2; ++dirn) {
            // per letter: last row and its class, and last row whose class differs from that
            std::array<int, 257> last, lastCls, other;
            last.fill(-1); lastCls.fill(-2); other.fill(-1);
            for (int t = 0; t < n; ++t) {
                int r = dirn == 0 ? t : n - 1 - t;
                for (int pass = 0; pass < 2; ++pass) {
                    int key = pass == 0 ? L[r] : 256;
                    int y = cls[r];
                    int near = -1;
                    if (last[key] >= 0) near = (lastCls[key] != y) ? last[key] : other[key];
                    if (near >= 0 && (hexc(F[r]) || F[r] == '-')) {
                        int h = lcpRows(near, r);
                        if (pass == 0) { if (h > hL[r]) { hL[r] = h; witL[r] = near; } }
                        else hF[r] = std::max(hF[r], h);
                    }
                    if (last[key] >= 0 && lastCls[key] != y) other[key] = last[key];
                    last[key] = r; lastCls[key] = y;
                }
            }
        }
        long long route_b = 0, route_bF = 0, wit = 0, wit_bad = 0;
        auto rounds = [](int d) { int t = 0; while ((1 << t) < d) ++t; return t; };
        for (int r = 0; r < n; ++r) {
            if (!(hexc(F[r]) || F[r] == '-')) continue;
            int d = std::min(hL[r] + 1, CAP + 1), dF = std::min(hF[r] + 1, CAP + 1);
            if (d < 1) d = 1;
            if (dF < 1) dF = 1;
            route_b += rounds(d);
            route_bF += rounds(dF);
            if (cls[r] > 0) { ++T.dm[d]; ++T.dmF[dF]; } else { ++T.dn[d]; ++T.dnF[dF]; }
            if (cls[r] > 0 && d > 1 && d <= CAP) {
                // witness: same L, different class, sharing F_{d-1}
                ++wit;
                int x = witL[r];
                bool ok = x >= 0 && L[x] == L[r] && cls[x] != cls[r];
                for (int k = 0; k < d - 1 && ok; ++k) ok = at(rotOf[x] + k) == at(rotOf[r] + k);
                ok = ok && at(rotOf[x] + d - 1) != at(rotOf[r] + d - 1);
                if (!ok) ++wit_bad;
            }
        }
        if (audit) {
            // brute-force D(r) on a sample of member rows against every row
            for (int r = 0; r < n; r += 997) {
                if (!(hexc(F[r]) || F[r] == '-')) continue;
                int best = 0;
                for (int x = 0; x < n; ++x) {
                    if (cls[x] == cls[r] || L[x] != L[r]) continue;
                    int k = 0;
                    while (k < CAP && at(rotOf[x] + k) == at(rotOf[r] + k)) ++k;
                    best = std::max(best, k);
                }
                int d = std::max(1, std::min(best + 1, CAP + 1));
                int dd = std::max(1, std::min(hL[r] + 1, CAP + 1));
                if (d != dd) { std::fprintf(stderr, "audit mismatch block %d row %d: %d vs %d\n", b, r, d, dd); ++wit_bad; }
            }
        }
        // ---- Exploratory (post-verdict, outside the frozen rule): certification trie nodes ----
        // A depth-k context is a maximal row range with lcp >= k. Count the depth-k contexts that
        // hold a candidate row and whose depth-(k-1) parent is mixed (rows of more than one
        // class): the ranges any context-refinement producer of membership must materialise.
        // F-only trie: classes over F_k. (L,F) trie: the same over pairs (L[r], context).
        long long trieF = 0, trieLF = 0;
        {
            Ints ctxStart(n);  // start row of each row's current context
            std::vector<char> parentMixedF(n, 1);  // per row: was its parent context mixed (F-only)
            std::vector<char> parentMixedLF(n, 1);
            for (int k = 1; k <= CAP; ++k) {
                bool any = false;
                for (int s = 0; s < n;) {
                    int e = s + 1;
                    while (e < n && lcp[e] >= k) ++e;
                    // context [s, e) at depth k
                    bool hasCand = false;
                    int c0 = cls[s];
                    bool mixed = false;
                    for (int r = s; r < e; ++r) { if (hexc(F[r]) || F[r] == '-') hasCand = true; if (cls[r] != c0) mixed = true; }
                    if (hasCand && parentMixedF[s]) { ++trieF; any = true; }
                    // (L,F): sub-contexts by L letter
                    std::array<int, 256> firstCls; firstCls.fill(-3);
                    std::array<char, 256> mixL{}, candL{}, seenL{};
                    for (int r = s; r < e; ++r) {
                        int a = L[r];
                        if (!seenL[a]) { seenL[a] = 1; firstCls[a] = cls[r]; }
                        else if (cls[r] != firstCls[a]) mixL[a] = 1;
                        if (hexc(F[r]) || F[r] == '-') candL[a] = 1;
                    }
                    for (int r = s; r < e; ++r) {
                        int a = L[r];
                        if (seenL[a] == 1) {
                            seenL[a] = 2;
                            if (candL[a] && parentMixedLF[r]) ++trieLF;
                        }
                    }
                    for (int r = s; r < e; ++r) { parentMixedF[r] = parentMixedF[r] && mixed; parentMixedLF[r] = parentMixedLF[r] && mixL[L[r]]; }
                    s = e;
                }
                if (!any && k > 1) {
                    bool rest = false;
                    for (int r = 0; r < n && !rest; ++r) rest = parentMixedLF[r] && (hexc(F[r]) || F[r] == '-');
                    if (!rest) break;
                }
            }
        }
        long long route_a = members;
        std::printf("%d\t%d\t%d\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld\n", b, n, nf, members, vs, cand,
                    intervals, route_a, route_b, route_bF, c2_bad + place_bad, wit_bad);
        T.blocks++; T.n += n; T.fields += nf; T.members += members; T.vs += vs; T.cand += cand;
        T.intervals += intervals; T.c2_bad += c2_bad; T.c2_place_bad += place_bad; T.nonfield_dollars += nonfieldDollars; T.wit += wit; T.wit_bad += wit_bad;
        T.trieF += trieF; T.trieLF += trieLF;
        T.route_a += route_a; T.route_b += route_b; T.route_bF += route_bF;
    }
    std::printf("#total\tblocks=%lld\tn=%lld\tfields=%lld\tmembers=%lld\tV_S=%lld\tcandidates=%lld\tS_intervals=%lld\n",
                T.blocks, T.n, T.fields, T.members, T.vs, T.cand, T.intervals);
    std::printf("#total\tC2_spelling_mismatch=%lld\tC2_placement_mismatch=%lld\tnonfield_dollar_rows=%lld\twitnesses=%lld\twitness_or_audit_bad=%lld\n",
                T.c2_bad, T.c2_place_bad, T.nonfield_dollars, T.wit, T.wit_bad);
    std::printf("#total\troute_a=%lld\troute_b=%lld\troute_b_F_only=%lld\n", T.route_a, T.route_b, T.route_bF);
    std::printf("#total\tV_prefix=%lld\tV_S_plus_prefix=%lld\n", T.vprefix, T.vs + T.vprefix);
    std::printf("#explore\ttrie_nodes_F_only=%lld\ttrie_nodes_L_F=%lld\n", T.trieF, T.trieLF);
    std::printf("#depth\tD\tmembers(L,F)\tmembers(F)\tnonmember_cand(L,F)\tnonmember_cand(F)\n");
    for (int d = 1; d <= CAP + 1; ++d)
        if (T.dm[d] || T.dmF[d] || T.dn[d] || T.dnF[d])
            std::printf("#depth\t%d%s\t%lld\t%lld\t%lld\t%lld\n", d, d == CAP + 1 ? "+" : "", T.dm[d], T.dmF[d], T.dn[d], T.dnF[d]);
    return 0;
} catch (const std::exception &e) {
    std::cerr << "error: " << e.what() << '\n';
    return 1;
}
