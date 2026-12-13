// T20: exceptional windows of neutral (c >= 1) itinerary recompression, and the switching rule.
// Definitions: docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py at 04e37daf33
// (README §3). Bipartitions are a deterministic hash shared with checker/reference.py.
//
//   windows --columns FILE            corpus columns (name \t symbols), validation output (reference format)
//   windows --wikidata w00.bin ...    every whole block with n >= 65536: summary rows and per-round traces
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <iterator>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

using u64 = std::uint64_t;
using Byte = unsigned char;

// ---------------------------------------------------------------- bzip2 block -> BWT column (as in strata/wikidata_strata.cpp)
struct Incomplete {};
struct Reader {
    const std::vector<Byte>& data; std::size_t bit;
    unsigned read(int k) {
        if (bit + k > 8 * data.size()) throw Incomplete{};
        unsigned result = 0;
        while (k) {
            const int avail = 8 - int(bit % 8), take = std::min(k, avail);
            result = (result << take) | ((data[bit / 8] >> (avail - take)) & ((1U << take) - 1));
            k -= take; bit += take;
        }
        return result;
    }
};
struct Huffman {
    std::array<int, 21> first{}, count{}, base{}; std::vector<int> syms;
    void init(const std::vector<int>& lengths) {
        for (int x : lengths) ++count.at(x);
        for (int h = 1; h <= 20; ++h) {
            first[h] = 2 * (first[h - 1] + count[h - 1]); base[h] = syms.size();
            for (int i = 0; i < int(lengths.size()); ++i) if (lengths[i] == h) syms.push_back(i);
        }
    }
    int read(Reader& in) const {
        int code = 0;
        for (int h = 1; h <= 20; ++h) {
            code = 2 * code + in.read(1); const int idx = code - first[h];
            if (idx >= 0 && idx < count[h]) return syms[base[h] + idx];
        }
        throw std::runtime_error("invalid Huffman code");
    }
};
std::vector<int> unpack(Reader& in) {
    std::vector<int> L;
    in.read(32);
    if (in.read(1)) throw std::runtime_error("randomized block");
    in.read(24);
    unsigned used = in.read(16); std::vector<int> mtf;
    for (int g = 0; g < 16; ++g) if ((used >> (15 - g)) & 1U) {
        unsigned mask = in.read(16);
        for (int j = 0; j < 16; ++j) if ((mask >> (15 - j)) & 1U) mtf.push_back(16 * g + j);
    }
    int alpha = mtf.size() + 2, groups = in.read(3), selectors = in.read(15);
    if (groups < 2 || groups > 6 || !selectors) throw std::runtime_error("invalid selectors");
    std::vector<int> order(groups), which;
    for (int i = 0; i < groups; ++i) order[i] = i;
    for (int i = 0; i < selectors; ++i) {
        int pos = 0; while (in.read(1)) ++pos;
        if (pos >= groups) throw std::runtime_error("invalid selector index");
        which.push_back(order[pos]); std::rotate(order.begin(), order.begin() + pos, order.begin() + pos + 1);
    }
    std::vector<Huffman> huff(groups);
    for (int g = 0; g < groups; ++g) {
        int h = in.read(5); std::vector<int> lengths;
        for (int s = 0; s < alpha; ++s) {
            while (in.read(1)) h += in.read(1) ? -1 : 1;
            if (h < 1 || h > 20) throw std::runtime_error("invalid code length");
            lengths.push_back(h);
        }
        huff[g].init(lengths);
    }
    auto append = [&](int c, int len) {
        if (int(L.size()) + len > 900000) throw std::runtime_error("oversized block");
        L.insert(L.end(), len, c);
    };
    int zeros = 0, mult = 1;
    for (int index = 0;; ++index) {
        if (index / 50 >= selectors) throw std::runtime_error("missing selector");
        int s = huff[which[index / 50]].read(in);
        if (s < 2) { if (mult > 900000) throw std::runtime_error("invalid zero run"); zeros += (s + 1) * mult; mult *= 2; continue; }
        if (zeros) append(mtf[0], zeros);
        zeros = 0; mult = 1;
        if (s == alpha - 1) break;
        int j = s - 1, c = mtf[j];
        std::rotate(mtf.begin(), mtf.begin() + j, mtf.begin() + j + 1);
        append(c, 1);
    }
    return L;
}

// ---------------------------------------------------------------- itinerary observable: (len, hash mod 2^61-1, base^len)
constexpr u64 MP = (1ULL << 61) - 1, HB = 0x1F3D5B79A2C4E681ULL % MP;
inline u64 mulm(u64 a, u64 b) { __uint128_t p = (__uint128_t)a * b; u64 lo = (u64)(p & MP), hi = (u64)(p >> 61); u64 s = lo + hi; return s >= MP ? s - MP : s; }
inline u64 addm(u64 a, u64 b) { u64 s = a + b; return s >= MP ? s - MP : s; }
struct Obs { long long len; u64 h, pw; };
inline bool same(const Obs& a, const Obs& b) { return a.len == b.len && a.h == b.h; }
inline Obs cat(const Obs& a, const Obs& b) { return {a.len + b.len, addm(mulm(a.h, b.pw), b.h), mulm(a.pw, b.pw)}; }

// ---------------------------------------------------------------- bipartition hash (identical in reference.py)
inline u64 mix(u64 z) { z += 0x9E3779B97F4A7C15ULL; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL; z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL; return z ^ (z >> 31); }

struct Round { char kind; int m, d; double mu; long long removed; };
struct Result { int R = 0; long long prods = 0; int fb = 0, sw = 0; std::vector<Round> rounds; bool capped = false; };

std::vector<int> lf_of(const std::vector<int>& L) {
    int n = L.size(); std::array<int, 257> C{};
    for (int c : L) ++C[c + 1];
    for (int c = 0; c < 256; ++c) C[c + 1] += C[c];
    std::vector<int> lf(n);
    for (int i = 0; i < n; ++i) lf[i] = C[L[i]]++;
    return lf;
}

constexpr int TRIES = 16;
Result run(const std::vector<int>& perm, const std::vector<int>& labels, double mustar, u64 seed, u64 block, int cap = 10000) {
    int m = perm.size(); std::vector<int> f(perm); std::vector<Obs> obs(m);
    for (int i = 0; i < m; ++i) obs[i] = {1, u64(labels[i] + 1) % MP, HB};
    Result res;
    std::vector<int> lab, finv, srcl, newidx; std::vector<char> removed, P;
    while (m > 1 && res.R < cap) {
        lab.assign(m, 0); int d = 1;
        for (int i = 1; i < m; ++i) { if (f[i] != f[i - 1] + 1 || !same(obs[i], obs[i - 1])) ++d; lab[i] = d - 1; }
        finv.assign(m, 0); for (int i = 0; i < m; ++i) finv[f[i]] = i;
        srcl.assign(m, 0); bool any_block = false;
        for (int y = 0; y < m; ++y) { srcl[y] = lab[finv[y]]; any_block |= srcl[y] == lab[y]; }
        removed.assign(m, 0); Round rd{'P', m, d, -1.0, 0};
        if (any_block) {
            rd.kind = 'B';
            for (int y = 0; y < m; ++y) removed[y] = srcl[y] == lab[y];
        } else {
            struct Atom { int lo, hi, s, t, c; };
            std::vector<Atom> atoms;
            auto corner = [&](int i) { return i == 0 || i == m || (lab[i] != lab[i - 1] && srcl[i] != srcl[i - 1]); };
            for (int y = 0; y < m; ++y)
                if (y == 0 || srcl[y] != srcl[y - 1] || lab[y] != lab[y - 1]) atoms.push_back({y, y + 1, srcl[y], lab[y], 0});
                else atoms.back().hi = y + 1;
            { std::vector<u64> keys; for (auto& a : atoms) keys.push_back(u64(a.s) << 32 | u64(a.t));
              std::sort(keys.begin(), keys.end());
              if (std::adjacent_find(keys.begin(), keys.end()) != keys.end()) throw std::runtime_error("non-contiguous atom"); }
            long long cmass = 0;
            for (auto& a : atoms) { a.c = corner(a.lo) + corner(a.hi); if (a.c >= 1) cmass += a.hi - a.lo; }
            rd.mu = double(cmass) / m;
            bool switched = mustar > 0 && rd.mu < mustar; res.sw += switched; if (switched) rd.kind = 'S';
            u64 base = mix(mix(mix(seed) ^ block) ^ u64(res.R));
            P.assign(d, 0);
            auto mass_of = [&](int t, bool full) {
                u64 h = mix(base ^ u64(t));
                for (int a = 0; a < d; ++a) P[a] = mix(h ^ u64(a)) & 1;
                long long s = 0;
                for (auto& a : atoms) if (P[a.s] && !P[a.t] && (full || a.c >= 1)) s += a.hi - a.lo;
                return s;
            };
            long long best = -1; int bt = 0; bool bfull = switched;
            for (int t = 0; t < TRIES; ++t) { long long s = mass_of(t, switched); if (s > best) { best = s; bt = t; } }
            if (best == 0) {
                ++res.fb;
                for (int t = TRIES; t < 2 * TRIES; ++t) { long long s = mass_of(t, true); if (s > best) { best = s; bt = t; bfull = true; } }
            }
            mass_of(bt, bfull);
            for (auto& a : atoms) if (P[a.s] && !P[a.t] && (bfull || a.c >= 1)) {
                ++res.prods; for (int y = a.lo; y < a.hi; ++y) removed[y] = 1;
            }
        }
        // induce
        newidx.assign(m, -1); int k = 0;
        for (int i = 0; i < m; ++i) if (!removed[i]) newidx[i] = k++;
        rd.removed = m - k;
        std::vector<int> g(k); std::vector<Obs> o(k);
        std::vector<std::pair<int, long long>> pk;
        for (int x = 0; x < m; ++x) if (!removed[x]) {
            int y = f[x]; Obs acc = obs[x];
            while (removed[y]) { acc = cat(acc, obs[y]); y = f[y]; }
            g[newidx[x]] = newidx[y]; o[newidx[x]] = acc;
            if (rd.kind == 'B' && removed[f[x]]) pk.push_back({lab[x], acc.len});
        }
        if (rd.kind == 'B') { std::sort(pk.begin(), pk.end()); res.prods += std::unique(pk.begin(), pk.end()) - pk.begin(); }
        res.rounds.push_back(rd); f.swap(g); obs.swap(o); m = k; ++res.R;
    }
    res.capped = m > 1;
    return res;
}

int floor_r2(const std::vector<int>& lf, const std::vector<int>& lab) {
    int n = lf.size(); std::vector<u64> pairs; pairs.reserve(n);
    int x = 0; for (int i = 0; i < n; ++i) { int y = lf[x]; pairs.push_back(u64(lab[x]) << 32 | u64(lab[y])); x = y; }
    if (x != 0) return -1;
    std::sort(pairs.begin(), pairs.end());
    return int(std::unique(pairs.begin(), pairs.end()) - pairs.begin()) - 1;
}
bool single_cycle(const std::vector<int>& lf) { int n = lf.size(), x = 0, c = 0; do { x = lf[x]; ++c; } while (x != 0 && c <= n); return c == n; }

std::vector<int> run_labels(const std::vector<int>& L) {
    std::vector<int> lab(L.size()); int b = 0;
    for (size_t i = 0; i < L.size(); ++i) { if (i && L[i] != L[i - 1]) ++b; lab[i] = b; }
    return lab;
}
const double MUSTARS[4] = {0.0, 0.05, 0.1, 0.25};
// Exploratory arms after freezing (README §11): T20_MUSTARS="1.01" replaces the frozen thresholds in --wikidata;
// mu* > 1 switches every pair round, i.e. the unrestricted (all P->Q atoms) policy.
std::vector<double> wikidata_mustars() {
    std::vector<double> v; const char* e = std::getenv("T20_MUSTARS");
    if (!e) return std::vector<double>(MUSTARS, MUSTARS + 4);
    std::stringstream ss(e); std::string tok; while (std::getline(ss, tok, ',')) v.push_back(std::stod(tok));
    return v;
}

void validation(const char* path) {
    std::ifstream in(path); std::string line; u64 b = 0;
    while (std::getline(in, line)) {
        auto tab = line.find('\t'); std::string name = line.substr(0, tab);
        std::istringstream ss(line.substr(tab + 1)); std::vector<int> L; int v; while (ss >> v) L.push_back(v);
        auto lf = lf_of(L); auto lab = run_labels(L);
        for (u64 seed = 1; seed <= 3; ++seed) for (double ms : MUSTARS) {
            auto r = run(lf, lab, ms, seed, b);
            std::printf("%s\t%llu\t%s\t%d\t%lld\t%d\t%d\t", name.c_str(), (unsigned long long)seed,
                        ms == 0 ? "0.0" : (ms == 0.05 ? "0.05" : (ms == 0.1 ? "0.1" : "0.25")), r.R, r.prods, r.fb, r.sw);
            for (auto& x : r.rounds) std::putchar(x.kind);
            std::putchar('\t');
            for (size_t i = 0; i < r.rounds.size(); ++i) std::printf(i ? " %d" : "%d", r.rounds[i].d);
            std::putchar('\t'); bool first = true;
            for (auto& x : r.rounds) if (x.kind != 'B') { std::printf(first ? "%.12f" : " %.12f", x.mu); first = false; }
            std::putchar('\n');
        }
        ++b;
    }
}

int main(int argc, char** argv) {
    if (argc >= 3 && std::string(argv[1]) == "--columns") { validation(argv[2]); return 0; }
    if (argc < 3 || std::string(argv[1]) != "--wikidata") { std::cerr << "usage\n"; return 2; }
    int seeds = std::getenv("T20_SEEDS") ? std::atoi(std::getenv("T20_SEEDS")) : 3;
    std::FILE* summ = std::fopen("summary.csv", "w"); std::FILE* tr = std::fopen("trace.csv", "w");
    std::fprintf(summ, "window,block,index,n,r,floor_r2m1,seed,mustar,R,pair_rounds,block_rounds,max_d_over_d0,sum_d_over_d0,productions,switched,fallbacks,min_mu,median_mu,C005,C010,C025,capped\n");
    std::fprintf(tr, "index,seed,mustar,round,kind,m,d,mu,removed\n");
    u64 index = 0;
    for (int file = 2; file < argc; ++file) {
        std::ifstream stream(argv[file], std::ios::binary); if (!stream) return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(stream)), {});
        Reader in{bytes, 0}; int nwhole = 0; u64 window = 0;
        constexpr u64 magic = 0x314159265359ULL, mask = (1ULL << 48) - 1;
        std::string wname = argv[file]; wname = wname.substr(wname.find_last_of('/') + 1);
        try {
            while (in.bit < bytes.size() * 8) {
                window = ((window << 1) | in.read(1)) & mask;
                if (window != magic) continue;
                auto L = unpack(in); int number = nwhole++; window = 0;
                if (L.size() < 65536) continue;
                auto lf = lf_of(L); auto lab = run_labels(L); int r = lab.back() + 1;
                if (!single_cycle(lf)) throw std::runtime_error("not a single cycle");
                int fl = floor_r2(lf, lab);
                for (int seed = 1; seed <= seeds; ++seed) for (double ms : wikidata_mustars()) {
                    auto res = run(lf, lab, ms, seed, index);
                    long long sumd = 0; int maxd = 0, pr = 0, br = 0; std::vector<double> mus; int C[3] = {0, 0, 0};
                    for (auto& x : res.rounds) {
                        sumd += x.d; maxd = std::max(maxd, x.d);
                        if (x.kind == 'B') ++br; else { ++pr; mus.push_back(x.mu);
                            C[0] += x.mu < 0.05; C[1] += x.mu < 0.1; C[2] += x.mu < 0.25; }
                    }
                    std::sort(mus.begin(), mus.end());
                    double mn = mus.empty() ? -1 : mus[0], med = mus.empty() ? -1 : (mus.size() % 2 ? mus[mus.size() / 2] : 0.5 * (mus[mus.size() / 2 - 1] + mus[mus.size() / 2]));
                    std::fprintf(summ, "%s,%d,%llu,%zu,%d,%d,%d,%g,%d,%d,%d,%.6f,%.6f,%lld,%d,%d,%.6f,%.6f,%d,%d,%d,%d\n",
                                 wname.c_str(), number, (unsigned long long)index, L.size(), r, fl, seed, ms, res.R, pr, br,
                                 double(maxd) / r, double(sumd) / r, res.prods, res.sw, res.fb, mn, med, C[0], C[1], C[2], int(res.capped));
                    for (size_t i = 0; i < res.rounds.size(); ++i) { auto& x = res.rounds[i];
                        std::fprintf(tr, "%llu,%d,%g,%zu,%c,%d,%d,%.6f,%lld\n", (unsigned long long)index, seed, ms, i, x.kind, x.m, x.d, x.mu, x.removed); }
                }
                std::fflush(summ); std::fflush(tr);
                std::fprintf(stderr, "%s block %d n=%zu r=%d\n", wname.c_str(), number, L.size(), r);
                ++index;
            }
        } catch (Incomplete&) {}
    }
    std::fclose(summ); std::fclose(tr);
    std::fprintf(stderr, "blocks %llu\n", (unsigned long long)index);
}
