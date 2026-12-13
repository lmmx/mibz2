// Band-neutral recompression with observable-attached bands (journal 2026-12-08, T14 with the
// 18:12Z correction). A compiled port of the round loop of
// docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py (run(), policy c1)
// with one documented change: the bipartition is chosen by the method of conditional expectations
// (bands decided in index order, P on ties) instead of the best of 16 random draws.
//
// Bands: maximal intervals of live rows with consecutive images and equal observable.
//   itin   the word of original labels read along the return (two 61-bit polynomial hashes + length)
//   height the return time (= itinerary length)
// Block round (if any row's predecessor lies in its own band): remove those rows; one power
//   production per distinct (band of survivor, new length) among survivors that skipped rows.
// Pair round: atoms (A,B) = rows whose predecessor band is A and own band B (contiguous, asserted);
//   c = corners at the atom's two ends (corner = top cut and bottom cut at once, plus 0 and m).
//   Candidates: A in P, B in Q, c >= 1 (policy c1), or every atom (policy full). If the c1
//   selection removes nothing, fall back to full (counted). One production per removed atom.
//
// Input: either a BWT column (raw bytes, LF by stable counting) or "perm:" a file of
//   uint32 n, then n uint32 images, then n uint32 labels.
// Output: one JSON line per run.
//
// c++ -O2 -std=c++17 neutral.cpp -o neutral
// ./neutral MODE POLICY CAP FILE...     MODE in {itin,height}, POLICY in {c1,full}
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using u32 = uint32_t;
using u64 = uint64_t;
using i64 = int64_t;
static const u64 MOD = (1ULL << 61) - 1;
static const u64 B1 = 1000003ULL, B2 = 911382323ULL;

static inline u64 mulmod(u64 a, u64 b) {
    __uint128_t z = (__uint128_t)a * b;
    u64 lo = (u64)(z & MOD), hi = (u64)(z >> 61);
    u64 s = lo + hi;
    return s >= MOD ? s - MOD : s;
}
static inline u64 addmod(u64 a, u64 b) { u64 s = a + b; return s >= MOD ? s - MOD : s; }

struct Obs { u64 h1, h2, p1, p2; i64 len; };
static inline Obs cat(const Obs &a, const Obs &b) {
    return Obs{addmod(mulmod(a.h1, b.p1), b.h1), addmod(mulmod(a.h2, b.p2), b.h2),
               mulmod(a.p1, b.p1), mulmod(a.p2, b.p2), a.len + b.len};
}

static void require(bool v, const char *m) { if (!v) throw std::runtime_error(m); }

struct Result {
    long R = 0, blockR = 0, pairR = 0, fb = 0;
    long prods = 0, powerProds = 0, cellProds = 0;
    std::vector<long> D, M;           // bands and live rows at the start of each round
    std::vector<double> mu;           // corner-adjacent mass fraction, pair rounds
    std::vector<double> removedFrac;  // removed rows / live rows, every round
    bool capped = false;
};

static Result run(std::vector<u32> f, const std::vector<u32> &label, bool itin, bool c1, long cap) {
    size_t m = f.size();
    std::vector<Obs> obs(m);
    for (size_t i = 0; i < m; ++i) obs[i] = Obs{(u64)label[i] + 1, (u64)label[i] + 1, B1, B2, 1};
    Result res;
    std::vector<u32> lab, finv, pb, newpos;
    std::vector<char> rem;
    while (m > 1) {
        if (res.R >= cap) { res.capped = true; break; }
        lab.assign(m, 0);
        for (size_t i = 1; i < m; ++i) {
            bool same = f[i] == f[i - 1] + 1 && obs[i].len == obs[i - 1].len &&
                        (!itin || (obs[i].h1 == obs[i - 1].h1 && obs[i].h2 == obs[i - 1].h2));
            lab[i] = lab[i - 1] + (same ? 0 : 1);
        }
        long d = (long)lab[m - 1] + 1;
        res.D.push_back(d); res.M.push_back((long)m);
        finv.assign(m, 0);
        for (size_t i = 0; i < m; ++i) finv[f[i]] = (u32)i;
        pb.assign(m, 0);
        for (size_t i = 0; i < m; ++i) pb[i] = lab[finv[i]];
        rem.assign(m, 0);
        size_t nrem = 0;
        bool block = false;
        for (size_t i = 0; i < m; ++i) if (pb[i] == lab[i]) { rem[i] = 1; block = true; ++nrem; }
        long roundProds = 0;
        if (!block) {
            // atoms: maximal position intervals of constant (pb, lab)
            struct Atom { u32 A, B, lo, hi; int c; };
            std::vector<Atom> atoms;
            for (size_t i = 0; i < m; ++i) {
                if (i == 0 || pb[i] != pb[i - 1] || lab[i] != lab[i - 1])
                    atoms.push_back(Atom{pb[i], lab[i], (u32)i, (u32)i + 1, 0});
                else atoms.back().hi = (u32)i + 1;
            }
            {
                std::vector<u64> keys; keys.reserve(atoms.size());
                for (auto &a : atoms) keys.push_back(((u64)a.A << 32) | a.B);
                std::sort(keys.begin(), keys.end());
                require(std::adjacent_find(keys.begin(), keys.end()) == keys.end(), "atom not contiguous");
            }
            auto corner = [&](size_t i) -> bool {
                if (i == 0 || i == m) return true;
                return lab[i] != lab[i - 1] && pb[i] != pb[i - 1];
            };
            u64 cmass = 0;
            for (auto &a : atoms) { a.c = corner(a.lo) + corner(a.hi); if (a.c >= 1) cmass += a.hi - a.lo; }
            res.mu.push_back((double)cmass / (double)m);
            // conditional expectations over bands 0..d-1; side 0 undecided, 1 P, 2 Q
            auto choose = [&](bool restrict) {
                std::vector<std::vector<u32>> out(d), in(d);
                for (u32 k = 0; k < atoms.size(); ++k) {
                    const Atom &a = atoms[k];
                    if (restrict && a.c < 1) continue;
                    out[a.A].push_back(k); in[a.B].push_back(k);
                }
                std::vector<char> side(d, 0);
                for (long v = 0; v < d; ++v) {
                    u64 gP = 0, gQ = 0;  // doubled
                    for (u32 k : out[v]) { char s = side[atoms[k].B]; u64 w = atoms[k].hi - atoms[k].lo; gP += s == 2 ? 2 * w : s == 0 ? w : 0; }
                    for (u32 k : in[v]) { char s = side[atoms[k].A]; u64 w = atoms[k].hi - atoms[k].lo; gQ += s == 1 ? 2 * w : s == 0 ? w : 0; }
                    side[v] = gP >= gQ ? 1 : 2;
                }
                std::vector<u32> sel;
                for (u32 k = 0; k < atoms.size(); ++k) {
                    const Atom &a = atoms[k];
                    if (restrict && a.c < 1) continue;
                    if (side[a.A] == 1 && side[a.B] == 2) sel.push_back(k);
                }
                return sel;
            };
            std::vector<u32> sel = choose(c1);
            u64 mass = 0;
            for (u32 k : sel) mass += atoms[k].hi - atoms[k].lo;
            if (mass == 0) { res.fb++; sel = choose(false); }
            for (u32 k : sel) for (u32 i = atoms[k].lo; i < atoms[k].hi; ++i) { rem[i] = 1; ++nrem; }
            for (u32 i = 0; i < m; ++i) if (rem[i]) require(!rem[f[i]], "pair round chains");
            roundProds = (long)sel.size();
            res.pairR++; res.cellProds += roundProds;
        }
        require(nrem > 0, "round removes nothing");
        res.removedFrac.push_back((double)nrem / (double)m);
        // induce
        newpos.assign(m, UINT32_MAX);
        u32 k = 0;
        for (size_t i = 0; i < m; ++i) if (!rem[i]) newpos[i] = k++;
        std::vector<u32> f2(k);
        std::vector<Obs> o2(k);
        std::vector<u64> pkeys;
        for (size_t i = 0; i < m; ++i) if (!rem[i]) {
            u32 y = f[i];
            Obs acc = obs[i];
            bool skipped = false;
            while (rem[y]) { acc = cat(acc, obs[y]); y = f[y]; skipped = true; }
            f2[newpos[i]] = newpos[y];
            o2[newpos[i]] = acc;
            if (block && skipped) pkeys.push_back(((u64)lab[i] << 32) ^ (u64)acc.len);
        }
        if (block) {
            std::sort(pkeys.begin(), pkeys.end());
            roundProds = (long)(std::unique(pkeys.begin(), pkeys.end()) - pkeys.begin());
            res.blockR++; res.powerProds += roundProds;
        }
        res.prods += roundProds;
        f.swap(f2); obs.swap(o2); m = k; res.R++;
    }
    return res;
}

static void lf_of(const std::vector<unsigned char> &L, std::vector<u32> &lf, std::vector<u32> &label) {
    size_t n = L.size();
    std::vector<u64> C(257, 0);
    for (unsigned char c : L) C[c + 1]++;
    for (int i = 1; i <= 256; ++i) C[i] += C[i - 1];
    lf.resize(n); label.resize(n);
    u32 run = 0;
    for (size_t i = 0; i < n; ++i) {
        lf[i] = (u32)C[L[i]]++;
        if (i > 0 && L[i] != L[i - 1]) ++run;
        label[i] = run;
    }
}

static double median(std::vector<double> v) {
    if (v.empty()) return NAN;
    std::sort(v.begin(), v.end());
    size_t h = v.size() / 2;
    return v.size() % 2 ? v[h] : 0.5 * (v[h - 1] + v[h]);
}

int main(int argc, char **argv) {
    if (argc < 5) { std::fprintf(stderr, "usage: neutral MODE POLICY CAP FILE...\n"); return 2; }
    std::string mode = argv[1], policy = argv[2];
    long cap = std::stol(argv[3]);
    require(mode == "itin" || mode == "height", "mode");
    require(policy == "c1" || policy == "full", "policy");
    for (int a = 4; a < argc; ++a) {
        std::string path = argv[a];
        std::vector<u32> f, label;
        bool perm = path.rfind("perm:", 0) == 0;
        if (perm) {
            std::ifstream in(path.substr(5), std::ios::binary);
            u32 n = 0; in.read((char *)&n, 4);
            f.resize(n); label.resize(n);
            in.read((char *)f.data(), 4 * (size_t)n); in.read((char *)label.data(), 4 * (size_t)n);
            require((bool)in, "short perm file");
        } else {
            std::ifstream in(path, std::ios::binary);
            std::vector<unsigned char> L((std::istreambuf_iterator<char>(in)), {});
            lf_of(L, f, label);
        }
        size_t n = f.size();
        long r = (long)label[n - 1] + 1;
        {   // labels must be runs of the input: d0 = r under itin
            for (size_t i = 1; i < n; ++i) require(label[i] == label[i - 1] || label[i] == label[i - 1] + 1, "labels not runs");
        }
        // r2 - 1: distinct (label x, label f x) pairs minus one
        std::vector<u64> pairs(n);
        for (size_t i = 0; i < n; ++i) pairs[i] = ((u64)label[i] << 32) | label[f[i]];
        std::sort(pairs.begin(), pairs.end());
        long r2 = (long)(std::unique(pairs.begin(), pairs.end()) - pairs.begin());
        Result res = run(f, label, mode == "itin", policy == "c1", cap);
        long maxd = *std::max_element(res.D.begin(), res.D.end());
        double sumd = 0; for (long d : res.D) sumd += (double)d;
        long rounds_above_d0 = 0; for (long d : res.D) rounds_above_d0 += d > res.D[0];
        double minmu = res.mu.empty() ? NAN : *std::min_element(res.mu.begin(), res.mu.end());
        double minrf = *std::min_element(res.removedFrac.begin(), res.removedFrac.end());
        std::printf("{\"input\":\"%s\",\"mode\":\"%s\",\"policy\":\"%s\",\"n\":%zu,\"r\":%ld,\"d0\":%ld,\"r2m1\":%ld,"
                    "\"R\":%ld,\"block_rounds\":%ld,\"pair_rounds\":%ld,\"fallback\":%ld,\"capped\":%s,"
                    "\"max_d\":%ld,\"sum_d\":%.0f,\"rounds_above_d0\":%ld,\"prods\":%ld,\"power_prods\":%ld,\"cell_prods\":%ld,"
                    "\"min_mu\":%.6f,\"median_mu\":%.6f,\"min_removed_frac\":%.6f,\"D\":[",
                    path.c_str(), mode.c_str(), policy.c_str(), n, r, res.D[0], r2 - 1, res.R, res.blockR, res.pairR,
                    res.fb, res.capped ? "true" : "false", maxd, sumd, rounds_above_d0, res.prods, res.powerProds,
                    res.cellProds, minmu, median(res.mu), minrf);
        for (size_t i = 0; i < res.D.size(); ++i) std::printf("%s%ld", i ? "," : "", res.D[i]);
        std::printf("],\"M\":[");
        for (size_t i = 0; i < res.M.size(); ++i) std::printf("%s%ld", i ? "," : "", res.M[i]);
        std::printf("],\"mu\":[");
        for (size_t i = 0; i < res.mu.size(); ++i) std::printf("%s%.6f", i ? "," : "", res.mu[i]);
        std::printf("]}\n");
        std::fflush(stdout);
    }
    return 0;
}
