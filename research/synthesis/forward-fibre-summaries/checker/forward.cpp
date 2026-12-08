// Forward fibrewise evaluation: one RLE1/CRC summary per wavefront sub-piece.
// research/synthesis/forward-fibre-summaries/README.md (frozen protocol, sections 3 to 6).
//
// The reference is research/synthesis/interval-cut-position-census/checker/cut_census.cpp,
// included by path and unmodified: from_bytes, induce, read_L, bucket_grid.
//
// c++ -O2 -std=c++17 -mpclmul -Wall -Wextra forward.cpp -o forward
//   ./forward selftest                         C1
//   ./forward census COLS BLOCKS SPLIT RAW     C2 + C3 (RAW: assembly_open_prepare.py output)
//   ./forward price COLS BLOCKS SPLIT REPS     section 6 pricing
#define main cut_census_main
#include "../../interval-cut-position-census/checker/cut_census.cpp"
#undef main

#include <chrono>
#include <iomanip>
#include <immintrin.h>

namespace ff {

using u8 = std::uint8_t;
using u16 = std::uint16_t;
using u32 = std::uint32_t;
using u64 = std::uint64_t;

// ------------------------------------------------------------------ CRC arithmetic
// Registers are polynomials mod P, bit 31 = x^31, as bzip2's MSB-first CRC.
constexpr u32 POLY = 0x04C11DB7;
u32 T[4][256];        // T[k][v] = v * x^(32 + 8k) mod P; T[0][v] is R(v), the register of byte v
u32 RREP[256][258];   // RREP[c][k] = R(c^k)
u32 XP8[258];         // x^(8k) mod P

inline u32 mulx8(u32 v) { return (v << 8) ^ T[0][v >> 24]; }
inline u32 upd(u32 r, u8 x) { return (r << 8) ^ T[0][(r >> 24) ^ x]; }

inline u32 mulmod(u32 a, u32 b) {   // a * b mod P by one carry-less multiply
    __m128i p = _mm_clmulepi64_si128(_mm_cvtsi32_si128(int(a)), _mm_cvtsi32_si128(int(b)), 0);
    u64 v = u64(_mm_cvtsi128_si64(p));
    u32 hi = u32(v >> 32), lo = u32(v);
    return lo ^ T[0][hi & 255] ^ T[1][(hi >> 8) & 255] ^ T[2][(hi >> 16) & 255] ^ T[3][hi >> 24];
}

u32 mulmod_slow(u32 a, u32 b) {     // bitwise reference
    u32 r = 0;
    for (int i = 31; i >= 0; --i) {
        r = (r & 0x80000000u) ? (r << 1) ^ POLY : r << 1;
        if (b >> i & 1) r ^= a;
    }
    return r;
}

void init() {
    for (u32 v = 0; v < 256; ++v) {
        u32 r = v << 24;
        for (int k = 0; k < 8; ++k) r = (r & 0x80000000u) ? (r << 1) ^ POLY : r << 1;
        T[0][v] = r;
    }
    for (int k = 1; k < 4; ++k)
        for (u32 v = 0; v < 256; ++v) {
            u32 r = T[k - 1][v];
            T[k][v] = mulx8(r);
        }
    XP8[0] = 1;
    for (int k = 0; k < 257; ++k) XP8[k + 1] = mulx8(XP8[k]);
    for (int c = 0; c < 256; ++c) {
        RREP[c][0] = 0;
        for (int k = 0; k < 257; ++k) RREP[c][k + 1] = upd(RREP[c][k], u8(c));
    }
}

// ------------------------------------------------------------------ RLE1 states and summaries
// State: 0 = idle I; 1 + 4c + (k - 1) = (c, k), k = 1..4.
inline u16 code(int c, int k) { return u16(1 + 4 * c + (k - 1)); }
inline int st_byte(u16 s) { return (s - 1) >> 2; }
inline int st_k(u16 s) { return ((s - 1) & 3) + 1; }

struct SumR {          // first byte, five exit states, five decoded lengths
    u8 first;
    u16 st[5];
    u32 len[5];
};
struct SumC {          // five zero-seeded registers and shifts; case 4 is the rest Y after p^b
    u32 crc[5], xp[5], xpF4;
};

inline void unit(int c, SumR &q, SumC *qc) {     // h(c), the one-byte word c
    q.first = u8(c);
    for (int i = 0; i < 4; ++i) { q.st[i] = code(c, i + 1); q.len[i] = 1; }
    q.st[4] = 0;
    q.len[4] = u32(c);
    if (qc) {
        for (int i = 0; i < 4; ++i) { qc->crc[i] = T[0][c]; qc->xp[i] = XP8[1]; }
        qc->crc[4] = 0;
        qc->xp[4] = 1;
        qc->xpF4 = XP8[c];
    }
}

// q = h(c) . p. Cases 0..3 read c (one byte written) and enter p in case j; case 4 writes c
// copies of the pending byte and enters p idle.
template <bool CRC>
inline void prepend(int c, const SumR &p, const SumC *pc, SumR &q, SumC *qc) {
    const int b = p.first;
    q.first = u8(c);
    if (b == c) {
        for (int i = 0; i < 4; ++i) {
            const int j = i + 1;
            q.st[i] = p.st[j];
            q.len[i] = 1 + p.len[j];
            if constexpr (CRC) {
                if (j < 4) {
                    qc->crc[i] = mulmod(T[0][c], pc->xp[j]) ^ pc->crc[j];
                    qc->xp[i] = mulx8(pc->xp[j]);
                } else {     // c, then p's case 4 with pending byte c: c^(b+1) Y
                    qc->crc[i] = mulmod(RREP[c][b + 1], pc->xp[4]) ^ pc->crc[4];
                    qc->xp[i] = mulx8(pc->xpF4);
                }
            }
        }
    } else {
        q.st[0] = q.st[1] = q.st[2] = p.st[0];
        q.len[0] = q.len[1] = q.len[2] = 1 + p.len[0];
        q.st[3] = p.st[4];
        q.len[3] = 1 + p.len[4];
        if constexpr (CRC) {
            const u32 r0 = mulmod(T[0][c], pc->xp[0]) ^ pc->crc[0], x0 = mulx8(pc->xp[0]);
            qc->crc[0] = qc->crc[1] = qc->crc[2] = r0;
            qc->xp[0] = qc->xp[1] = qc->xp[2] = x0;
            // (c, 3) reads c and becomes (c, 4): p's case 4 with pending byte c.
            qc->crc[3] = mulmod(RREP[c][b + 1], pc->xp[4]) ^ pc->crc[4];
            qc->xp[3] = mulx8(pc->xpF4);
        }
    }
    q.st[4] = p.st[0];
    q.len[4] = u32(c) + p.len[0];
    if constexpr (CRC) {
        qc->crc[4] = pc->crc[0];
        qc->xp[4] = pc->xp[0];
        qc->xpF4 = mulmod(XP8[c], pc->xp[0]);
    }
}

// ------------------------------------------------------------------ direct reference
// Eager automaton (research/synthesis/cut-cocycle-decoder/cutglue.py step_bytes).
inline u16 step_bytes(u16 s, u8 x, std::vector<u8> &out) {
    if (s && st_k(s) == 4) {
        out.insert(out.end(), x, u8(st_byte(s)));
        return 0;
    }
    out.push_back(x);
    return (s && st_byte(s) == x) ? code(x, st_k(s) + 1) : code(x, 1);
}

u32 reg(u32 r, const u8 *a, size_t n) { for (size_t i = 0; i < n; ++i) r = upd(r, a[i]); return r; }
u32 shift(size_t n) { u32 v = 1; for (size_t i = 0; i < n; ++i) v = mulx8(v); return v; }

void direct(const std::vector<u8> &w, SumR &q, SumC &qc) {
    const int b = w[0];
    const u16 reps[5] = {0, code(b, 1), code(b, 2), code(b, 3), code(0, 4)};
    q.first = u8(b);
    std::vector<u8> out;
    for (int i = 0; i < 5; ++i) {
        out.clear();
        u16 s = reps[i];
        for (u8 x : w) s = step_bytes(s, x, out);
        q.st[i] = s;
        q.len[i] = u32(out.size());
        size_t skip = i == 4 ? size_t(b) : 0;
        require(out.size() >= skip, "case 4 shorter than its count");
        qc.crc[i] = reg(0, out.data() + skip, out.size() - skip);
        qc.xp[i] = shift(out.size() - skip);
        if (i == 4) qc.xpF4 = shift(out.size());
    }
}

// #2774 section 1: the five lengths are two counters plus bounded corrections.
bool two_counter(const std::vector<u8> &w, const SumR &q) {
    const int b = w[0], n = int(w.size());
    int m = 1;
    while (m < n && w[m] == b) ++m;
    if (m == n) {
        for (int i = 0; i < 5; ++i)
            if (q.len[i] != u32(m + (b - 1) * ((m + i) / 5))) return false;
        return true;
    }
    const int istar = ((4 - m) % 5 + 5) % 5, m5 = m % 5;
    long N = -1;
    for (int i = 0; i < 5; ++i) {
        if (i == istar) continue;
        long v = long(q.len[i]) - long(b - 1) * (m5 + i >= 5);
        if (N >= 0 && v != N) return false;
        N = v;
        if (q.st[i] != q.st[istar == 0 ? 1 : 0]) return false;   // track A shared
    }
    return true;
}

bool same(const SumR &a, const SumC *ac, const SumR &b, const SumC *bc) {
    if (a.first != b.first) return false;
    for (int i = 0; i < 5; ++i)
        if (a.st[i] != b.st[i] || a.len[i] != b.len[i]) return false;
    if (ac && bc) {
        for (int i = 0; i < 5; ++i)
            if (ac->crc[i] != bc->crc[i] || ac->xp[i] != bc->xp[i]) return false;
        if (ac->xpF4 != bc->xpF4) return false;
    }
    return true;
}

// ------------------------------------------------------------------ the payload wavefront
struct Piece { int x, w, origin, pay; };
struct Group { int origin, width, exit, step, pay; };

struct Out {
    std::vector<Group> groups;            // in exit order; sorted by origin on request
    std::vector<SumR> gr;                 // group payloads
    std::vector<SumC> gc;
    Count W = 0, subpieces = 0, compositions = 0, rows = 0, passes = 0, S = 0;
};

struct Work {                             // reused buffers
    std::vector<Piece> floor, next;
    std::vector<std::vector<Piece>> out_c = std::vector<std::vector<Piece>>(256);
    std::vector<SumR> curR, nextR;
    std::vector<SumC> curC, nextC;
};

template <bool RLE, bool CRC, bool CHECK>
void wavefront(const Column &C, int l, int h, Out &out, Work &wk) {
    static_assert(RLE || !CRC, "CRC rides on RLE");
    out.groups.clear();
    out.gr.clear();
    out.gc.clear();
    out.W = out.subpieces = out.compositions = out.rows = out.passes = out.S = 0;
    int first[256], stop[256];
    std::fill(first, first + 256, -1);
    std::fill(stop, stop + 256, -1);
    for (int i = l; i < h; ++i) {
        int c = C.sym[i];
        if (first[c] < 0) first[c] = C.lf[i];
        if constexpr (CHECK) require(stop[c] < 0 || C.lf[i] == stop[c], "LF not stable on I");
        stop[c] = C.lf[i] + 1;
    }
    auto &floor = wk.floor, &next = wk.next;
    auto &curR = wk.curR, &nextR = wk.nextR;
    auto &curC = wk.curC, &nextC = wk.nextC;
    floor.clear();
    curR.clear();
    curC.clear();
    auto cut = [&](const Piece &p, int step, std::vector<Piece> &dst, const std::vector<SumR> &R,
                   const std::vector<SumC> &CC) {
        int x = p.x, w = p.w, o = p.origin;
        while (w > 0) {
            int bound = x < l ? l : (x < h ? h : x + w);
            int take = std::min(w, bound - x);
            if (l <= x && x < h) {
                int g = -1;
                if constexpr (RLE) { g = int(out.gr.size()); out.gr.push_back(R[p.pay]); }
                if constexpr (CRC) out.gc.push_back(CC[p.pay]);
                out.groups.push_back({o, take, x, step, g});
            } else {
                dst.push_back({x, take, o, p.pay});
            }
            x += take; o += take; w -= take;
        }
    };
    for (int c = 0; c < 256; ++c)
        if (first[c] >= 0) {
            int pay = -1;
            if constexpr (RLE) {
                pay = int(curR.size());
                curR.emplace_back();
                if constexpr (CRC) curC.emplace_back();
                unit(c, curR.back(), CRC ? &curC.back() : nullptr);
                ++out.compositions;
            }
            cut({first[c], stop[c] - first[c], first[c], pay}, 0, floor, curR, curC);
        }
    for (int step = 0; !floor.empty(); ++step) {
        out.passes = step + 1;
        nextR.clear();
        nextC.clear();
        long last_end = -1;
        for (const Piece &p : floor) {
            if constexpr (CHECK) {
                require(p.x > last_end, "floor not strictly increasing");
                last_end = p.x + p.w - 1;
                out.rows += p.w;
            }
            ++out.W;
            int x = p.x, w = p.w, o = p.origin;
            while (w > 0) {                       // split at run boundaries
                int take = std::min(w, C.run_end[x] - x);
                int c = C.sym[x], pay = -1;
                if constexpr (RLE) {
                    pay = int(nextR.size());
                    nextR.emplace_back();
                    if constexpr (CRC) nextC.emplace_back();
                    prepend<CRC>(c, curR[p.pay], CRC ? &curC[p.pay] : nullptr, nextR.back(),
                                 CRC ? &nextC.back() : nullptr);
                    ++out.compositions;
                }
                wk.out_c[c].push_back({C.lf[x], take, o, pay});
                ++out.subpieces;
                x += take; o += take; w -= take;
            }
        }
        next.clear();
        for (int c = 0; c < 256; ++c) {           // stable partition by letter, buckets in order
            auto &lst = wk.out_c[c];
            if (lst.empty()) continue;
            for (const Piece &p : lst) cut(p, step + 1, next, nextR, nextC);
            lst.clear();
        }
        std::swap(floor, next);
        std::swap(curR, nextR);
        std::swap(curC, nextC);
    }
    if constexpr (CHECK)
        for (const Group &g : out.groups) out.S += g.step;
}

void sort_groups(Out &o) {
    std::sort(o.groups.begin(), o.groups.end(),
              [](const Group &a, const Group &b) { return a.origin < b.origin; });
}

const Group *group_of(const Out &o, int t) {
    auto it = std::upper_bound(o.groups.begin(), o.groups.end(), t,
                               [](int v, const Group &g) { return v < g.origin; });
    if (it == o.groups.begin()) return nullptr;
    --it;
    return t < it->origin + it->width ? &*it : nullptr;
}

// The clock-fibre comparison against induce()'s residual (fibres.cpp compare()).
Count compare(const Column &C, int l, int h, const Out &r, const Induced &ref) {
    Count bad = 0;
    if (Count(r.groups.size()) != ref.groups) ++bad;
    if (r.S != ref.strip_visits) ++bad;
    if (bad) return bad;
    for (size_t k = 1; k < r.groups.size(); ++k)
        if (r.groups[k - 1].origin + r.groups[k - 1].width > r.groups[k].origin) ++bad;
    const Ints &tok = ref.residual.sym, &lfD = ref.residual.lf;
    for (int i = l; i < h; ++i) {
        const Group *g = group_of(r, C.lf[i]);
        if (!g) { ++bad; continue; }
        if (tok[i - l] != int(g - r.groups.data())) ++bad;
        if (lfD[i - l] != g->exit + (C.lf[i] - g->origin) - l) ++bad;
    }
    return bad;
}

// Every base row's payload against the summary of its walked return word.
struct RowCheck { Count rows = 0, bad = 0, two_counter_bad = 0, letters = 0; };
RowCheck check_rows(const Column &C, int l, int h, const Out &r) {
    RowCheck rc;
    std::vector<u8> w;
    SumR d;
    SumC dc;
    for (int b = l; b < h; ++b) {
        w.clear();
        int x = b;
        do { w.push_back(u8(C.sym[x])); x = C.lf[x]; } while (!(l <= x && x < h));
        std::reverse(w.begin(), w.end());
        rc.letters += Count(w.size());
        direct(w, d, dc);
        const Group *g = group_of(r, C.lf[b]);
        ++rc.rows;
        if (!g || g->exit + (C.lf[b] - g->origin) != x || !same(r.gr[g->pay], &r.gc[g->pay], d, &dc)) ++rc.bad;
        if (!two_counter(w, d)) ++rc.two_counter_bad;
    }
    return rc;
}

// Glue in text order from primary p (section 4). Returns false if p's cycle misses B.
struct Glue { u16 state = 0; u64 len = 0; u32 reg = 0xFFFFFFFFu; Count steps = 0, walked = 0; };

inline void glue_one(Glue &g, const SumR &q, const SumC &qc) {
    int j = 0, pend = 0;
    if (g.state) {
        int c = st_byte(g.state), k = st_k(g.state);
        if (k == 4) { j = 4; pend = c; }
        else j = c == q.first ? k : 0;
    }
    if (j < 4) {
        g.reg = mulmod(g.reg, qc.xp[j]) ^ qc.crc[j];
    } else {
        // p^b Y after the register: R . x^(8 len4) ^ R(p^b) x^(8|Y|) ^ R(Y)
        g.reg = mulmod(g.reg, qc.xpF4) ^ mulmod(RREP[pend][q.first], qc.xp[4]) ^ qc.crc[4];
    }
    g.len += q.len[j];
    g.state = q.st[j];
    ++g.steps;
}

double chain_ns = 0;                       // diagnostic: time of the |B|-step chain alone
bool glue(const Column &C, int l, int h, const Out &r, int p, Glue &g) {
    const int n = int(C.sym.size());
    auto in = [&](int x) { return l <= x && x < h; };
    std::vector<u8> suffix, prefix;          // the straddling excursion, split at the origin
    int q = p, k = 0;
    while (!in(q)) { suffix.push_back(u8(C.sym[q])); q = C.lf[q]; if (++k > n) return false; }
    std::reverse(suffix.begin(), suffix.end());
    // owner[e - l] = base row whose excursion exits at e
    Ints owner(h - l, -1);
    std::vector<int> pay(h - l, -1);
    for (int b = l; b < h; ++b) {
        const Group *gr = group_of(r, C.lf[b]);
        require(gr != nullptr, "glue: row without group");
        int e = gr->exit + (C.lf[b] - gr->origin);
        owner[e - l] = b;
        pay[b - l] = gr->pay;
    }
    SumR d;
    SumC dc;
    if (k == 0) {                            // p in B: the excursions starting at p, in text order
        auto t0 = std::chrono::steady_clock::now();
        int s = p;
        do {
            int b = owner[s - l];
            glue_one(g, r.gr[pay[b - l]], r.gc[pay[b - l]]);
            s = b;
        } while (s != p);
        chain_ns = std::chrono::duration<double, std::nano>(std::chrono::steady_clock::now() - t0).count();
        return true;
    }
    const int b0 = owner[q - l];             // its excursion runs from q through the origin to b0
    for (int x = b0; x != p; x = C.lf[x]) prefix.push_back(u8(C.sym[x]));
    std::reverse(prefix.begin(), prefix.end());
    g.walked = Count(prefix.size() + suffix.size());
    if (!prefix.empty()) { direct(prefix, d, dc); glue_one(g, d, dc); }
    auto t0 = std::chrono::steady_clock::now();
    for (int s = b0; s != q;) {
        int b = owner[s - l];
        glue_one(g, r.gr[pay[b - l]], r.gc[pay[b - l]]);
        s = b;
    }
    chain_ns = std::chrono::duration<double, std::nano>(std::chrono::steady_clock::now() - t0).count();
    direct(suffix, d, dc);
    glue_one(g, d, dc);
    return true;
}

// Eager decode of p's cycle text from I: the glue's reference.
Glue serial(const Column &C, int p) {
    std::vector<u8> text;
    int x = p;
    do { text.push_back(u8(C.sym[x])); x = C.lf[x]; } while (x != p);
    std::reverse(text.begin(), text.end());
    Glue g;
    std::vector<u8> out;
    u16 s = 0;
    for (u8 c : text) s = step_bytes(s, c, out);
    g.state = s;
    g.len = out.size();
    g.reg = reg(0xFFFFFFFFu, out.data(), out.size());
    return g;
}

// ------------------------------------------------------------------ C1
int selftest() {
    Count cases = 0, bad_groups = 0, rows = 0, bad_rows = 0, bad_tc = 0, glues = 0, bad_glue = 0,
          straddles = 0, pending_end = 0, mm = 0, lean_bad = 0;
    std::mt19937 rng(20261208);
    for (int t = 0; t < 200000; ++t) {
        u32 a = rng(), b = rng();
        if (mulmod(a, b) != mulmod_slow(a, b)) ++mm;
    }
    Out o, lean;
    Work wk;
    auto one = [&](const std::vector<unsigned char> &L, int l, int h, const std::vector<int> &prims) {
        Column C = from_bytes(L, l);
        Induced ref = induce(C, l, h, true);
        require(ref.valid, "selftest: invalid reference");
        wavefront<true, true, true>(C, l, h, o, wk);
        sort_groups(o);
        ++cases;
        bad_groups += compare(C, l, h, o, ref) != 0;
        RowCheck rc = check_rows(C, l, h, o);
        rows += rc.rows;
        bad_rows += rc.bad;
        bad_tc += rc.two_counter_bad;
        // the lean variants give the same groups and payloads
        wavefront<true, true, false>(C, l, h, lean, wk);
        sort_groups(lean);
        bool lb = lean.groups.size() != o.groups.size();
        for (size_t k = 0; !lb && k < o.groups.size(); ++k) {
            const Group &x = o.groups[k], &y = lean.groups[k];
            lb = x.origin != y.origin || x.width != y.width || x.exit != y.exit ||
                 !same(o.gr[x.pay], &o.gc[x.pay], lean.gr[y.pay], &lean.gc[y.pay]);
        }
        lean_bad += lb;
        for (int p : prims) {
            Glue g;
            if (!glue(C, l, h, o, p, g)) continue;
            Glue s = serial(C, p);
            ++glues;
            straddles += !(l <= p && p < h);
            pending_end += s.state && st_k(s.state) == 4;
            if (g.state != s.state || g.len != s.len || g.reg != s.reg) ++bad_glue;
        }
    };
    const unsigned char maps[2][3] = {{0, 1, 2}, {0, 4, 255}};
    for (auto &mp : maps)
        for (int alpha : {2, 3}) {
            int top = alpha == 2 ? 9 : 6;
            for (int n = 1; n <= top; ++n) {
                Count total = 1;
                for (int k = 0; k < n; ++k) total *= alpha;
                for (Count cd = 0; cd < total; ++cd) {
                    std::vector<unsigned char> L(n);
                    Count v = cd;
                    for (int k = 0; k < n; ++k) { L[k] = mp[v % alpha]; v /= alpha; }
                    std::vector<int> prims(n);
                    for (int k = 0; k < n; ++k) prims[k] = k;
                    for (int l = 0; l < n; ++l)
                        for (int h = l + 1; h <= n; ++h) one(L, l, h, prims);
                }
            }
        }
    Count random_cases = 0;
    for (int t = 0; t < 2000; ++t) {
        int n = 2 + int(rng() % 2999), sigma = 2 + int(rng() % 30);
        std::vector<unsigned char> pal(sigma);
        for (auto &c : pal) c = u8(rng() % 256);
        std::vector<unsigned char> L;
        while (int(L.size()) < n) {
            unsigned char c = pal[rng() % sigma];
            int len = 1 + int(rng() % (1 + int(rng() % 24)));
            for (int k = 0; k < len && int(L.size()) < n; ++k) L.push_back(c);
        }
        int a = int(rng() % n), b = int(rng() % n);
        if (a > b) std::swap(a, b);
        std::vector<int> prims = {a, int(rng() % n), int(rng() % n), int(rng() % n)};
        one(L, a, b + 1, prims);
        ++random_cases;
    }
    std::cout << "C1 mulmod: 200000 random products, clmul vs bitwise mismatches " << mm << '\n';
    std::cout << "C1 cases " << cases << " (random " << random_cases << ")"
              << " group mismatches " << bad_groups << " lean-variant mismatches " << lean_bad << '\n';
    std::cout << "C1 base rows checked " << rows << " payload mismatches " << bad_rows
              << " two-counter identity failures " << bad_tc << '\n';
    std::cout << "C1 glues " << glues << " (primary outside base " << straddles << ", ending pending "
              << pending_end << ") mismatches " << bad_glue << '\n';
    return mm == 0 && bad_groups == 0 && lean_bad == 0 && bad_rows == 0 && bad_tc == 0 && bad_glue == 0 ? 0 : 1;
}

// ------------------------------------------------------------------ C2 + C3
std::vector<unsigned char> slurp(const std::string &path) {
    std::ifstream f(path, std::ios::binary);
    require(bool(f), "cannot open raw file");
    return std::vector<unsigned char>((std::istreambuf_iterator<char>(f)), {});
}

std::string name_of(const std::string &dir, int id) {
    std::ifstream f(dir + "/" + std::to_string(id) + ".name");
    std::string s;
    require(bool(f >> s), "missing name");
    return s;
}

void census(const std::string &dir, int blocks, const std::string &split, const std::string &raw) {
    std::cout << "split\tblock\tname\tn\tl\th\tgroups\tW\tsubpieces\tcompositions\trows\tpasses\tS"
                 "\tgroup_mismatch\tbase_rows\tpayload_mismatch\ttwo_counter_fail\treturn_letters"
                 "\tglue_steps\tglue_walked\tdecoded\tglue_len\tcrc_decoded\tcrc_stored\tcrc_glue\tend_pending\tok\n";
    Out o;
    Work wk;
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        auto gf = bucket_grid(L);
        const int l = gf[1], h = gf[4];
        std::string nm = name_of(dir, id);
        auto blk = slurp(raw + "/" + nm);
        std::string coded = nm.substr(0, nm.size() - 6) + ".coded";
        auto cod = slurp(raw + "/" + coded);
        require(blk.size() >= 4 && cod.size() >= 14, "short raw block");
        const u32 crc_dec = ~reg(0xFFFFFFFFu, blk.data() + 4, blk.size() - 4);
        const u32 crc_st = u32(cod[10]) << 24 | u32(cod[11]) << 16 | u32(cod[12]) << 8 | u32(cod[13]);
        Induced ref = induce(C, l, h, true);
        require(ref.valid, "census: invalid reference");
        wavefront<true, true, true>(C, l, h, o, wk);
        sort_groups(o);
        Count gm = compare(C, l, h, o, ref);
        RowCheck rc = check_rows(C, l, h, o);
        Glue g;
        require(glue(C, l, h, o, primary, g), "census: primary cycle misses base");
        const u32 crc_glue = ~g.reg;
        const bool pend = g.state && st_k(g.state) == 4;
        const bool ok = gm == 0 && rc.bad == 0 && rc.two_counter_bad == 0 && !pend &&
                        g.len == blk.size() - 4 && crc_glue == crc_dec && crc_glue == crc_st;
        std::cout << split << '\t' << id << '\t' << nm << '\t' << n << '\t' << l << '\t' << h << '\t'
                  << o.groups.size() << '\t' << o.W << '\t' << o.subpieces << '\t' << o.compositions << '\t'
                  << o.rows << '\t' << o.passes << '\t' << o.S << '\t' << gm << '\t' << rc.rows << '\t'
                  << rc.bad << '\t' << rc.two_counter_bad << '\t' << rc.letters << '\t' << g.steps << '\t'
                  << g.walked << '\t' << blk.size() - 4 << '\t' << g.len << '\t' << std::hex << crc_dec
                  << '\t' << crc_st << '\t' << crc_glue << std::dec << '\t' << pend << '\t' << ok << '\n';
        std::cout.flush();
    }
}

// ------------------------------------------------------------------ section 6 pricing
template <bool RLE, bool CRC>
double timed(const Column &C, int l, int h, Out &o, Work &wk) {
    auto t0 = std::chrono::steady_clock::now();
    wavefront<RLE, CRC, false>(C, l, h, o, wk);
    auto t1 = std::chrono::steady_clock::now();
    return std::chrono::duration<double, std::nano>(t1 - t0).count();
}

void price(const std::string &dir, int blocks, const std::string &split, int reps) {
    std::cout << "split\tblock\tW\tsubpieces\tcompositions\tgroups\tbase_rows\tplain_ns\trle_ns\tfull_ns\tglue_ns\tglue_chain_ns\n";
    Out ref, o;
    Work wk;
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        auto gf = bucket_grid(L);
        const int l = gf[1], h = gf[4];
        wavefront<true, true, true>(C, l, h, ref, wk);
        sort_groups(ref);
        // each lean variant reproduces the checked groups (and payloads where carried)
        auto agree = [&](bool rle, bool crc) {
            sort_groups(o);
            require(o.groups.size() == ref.groups.size(), "price: group count");
            for (size_t k = 0; k < o.groups.size(); ++k) {
                const Group &x = ref.groups[k], &y = o.groups[k];
                require(x.origin == y.origin && x.width == y.width && x.exit == y.exit, "price: group");
                if (rle) require(same(ref.gr[x.pay], crc ? &ref.gc[x.pay] : nullptr, o.gr[y.pay],
                                      crc ? &o.gc[y.pay] : nullptr), "price: payload");
            }
        };
        wavefront<false, false, false>(C, l, h, o, wk); agree(false, false);
        wavefront<true, false, false>(C, l, h, o, wk); agree(true, false);
        wavefront<true, true, false>(C, l, h, o, wk); agree(true, true);
        double best[3] = {1e30, 1e30, 1e30}, gbest = 1e30;
        for (int r = 0; r < reps; ++r) {
            best[0] = std::min(best[0], timed<false, false>(C, l, h, o, wk));
            best[1] = std::min(best[1], timed<true, false>(C, l, h, o, wk));
            best[2] = std::min(best[2], timed<true, true>(C, l, h, o, wk));
        }
        sort_groups(o);
        double cbest = 1e30;
        for (int r = 0; r < reps; ++r) {
            Glue g;
            auto t0 = std::chrono::steady_clock::now();
            glue(C, l, h, o, primary, g);
            auto t1 = std::chrono::steady_clock::now();
            gbest = std::min(gbest, std::chrono::duration<double, std::nano>(t1 - t0).count());
            cbest = std::min(cbest, chain_ns);
        }
        std::cout << split << '\t' << id << '\t' << ref.W << '\t' << ref.subpieces << '\t' << ref.compositions
                  << '\t' << ref.groups.size() << '\t' << h - l << '\t' << std::fixed << std::setprecision(0)
                  << best[0] << '\t' << best[1] << '\t' << best[2] << '\t' << gbest << '\t' << cbest << '\n';
        std::cout.unsetf(std::ios::fixed);
        std::cout.flush();
    }
}

}  // namespace ff

int main(int argc, char **argv) try {
    ff::init();
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return ff::selftest();
    if (mode == "census" && argc == 6) { ff::census(argv[2], std::stoi(argv[3]), argv[4], argv[5]); return 0; }
    if (mode == "price" && argc == 6) { ff::price(argv[2], std::stoi(argv[3]), argv[4], std::stoi(argv[5])); return 0; }
    std::cerr << "usage: forward selftest | census COLS BLOCKS SPLIT RAW | price COLS BLOCKS SPLIT REPS\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}
