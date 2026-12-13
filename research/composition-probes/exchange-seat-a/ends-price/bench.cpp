// Price the delimiter reader's last stage: wiring, the edge walk with direct final writes,
// and the block CRC. Inputs are dumped by dump.py from the unchanged leap/forest prototype.
// Built with -O2 -DNDEBUG; correctness is checked by explicit comparisons, not asserts.
//
// Arms (per block, same table, same pool, same output buffer):
//   wire1   forward table: one 4-byte store per edge in the prototype's send order
//   wire2   XOR table: zero, then two read-modify-writes per edge (both endpoints)
//   one     one-ended walk, direct writes only
//   two     two-ended XOR walk, direct writes only (left up from 0, right down from N)
//   one+b   one-ended walk with the prototype's fused byte-serial CRC
//   two+b   two-ended walk with fused byte-serial CRC: forward on the left, inverse on the right
//   one+f   one-ended walk, words copied in 32-byte overcopy chunks
//   two+f   two-ended walk, the same chunks (right words right-aligned) while the gap exceeds both words + 64
//   c1, c2  the edge chain alone (no word, copy or CRC): one end, then two XOR ends
//   wire3   two plain tables: forward fw[i] and backward bw[j], one store each per edge, no zeroing
//   c3      two-ended chain on fw (left) and bw (right), no XOR
//   two+g   two-ended walk on fw/bw with the +f copies
//   s16     slice-by-16 CRC of the finished output [0,N) (production's portable kernel)
// Usage: bench FILE [reps]
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
using namespace std;

struct Word { uint32_t off, len; };
struct Block {
    uint32_t block, crc, m, bits, start, closed, ntable, N, nsends;
    Word prefix, suffix;
    uint64_t hash;
    vector<Word> table;
    string pool;
    vector<uint32_t> edges;
    vector<array<uint32_t, 4>> sends;
};

static uint32_t T[16][256];
static uint8_t INV[256];
static void tables() {
    for (unsigned i = 0; i < 256; i++) {
        uint32_t v = i << 24;
        for (int j = 0; j < 8; j++) v = v >> 31 ? (v << 1) ^ 0x04c11db7u : v << 1;
        T[0][i] = v;
    }
    for (int j = 1; j < 16; j++)
        for (int i = 0; i < 256; i++) T[j][i] = (T[j - 1][i] << 8) ^ T[0][T[j - 1][i] >> 24];
    bool seen[256] = {};
    for (unsigned i = 0; i < 256; i++) {
        uint8_t lo = T[0][i] & 0xff;
        if (seen[lo]) { fprintf(stderr, "low bytes not a permutation\n"); exit(2); }
        seen[lo] = true;
        INV[lo] = uint8_t(i);
    }
}
static inline uint32_t fwd(uint32_t s, const uint8_t* p, size_t n) {
    for (size_t i = 0; i < n; i++) s = (s << 8) ^ T[0][(s >> 24) ^ p[i]];
    return s;
}
// Inverse step over p[0..n) taken from the end: the state before p, given the state after.
static inline uint32_t back(uint32_t y, const uint8_t* p, size_t n) {
    for (size_t k = n; k-- > 0;) {
        uint32_t i = INV[y & 0xff];
        y = ((y ^ T[0][i]) >> 8) | (uint32_t(i ^ p[k]) << 24);
    }
    return y;
}
static uint32_t s16(uint32_t s, const uint8_t* c, size_t n) {
    while (n >= 16) {
        uint32_t hi = s ^ (uint32_t(c[0]) << 24 | uint32_t(c[1]) << 16 | uint32_t(c[2]) << 8 | c[3]);
        uint32_t a = (T[15][hi >> 24] ^ T[14][(hi >> 16) & 0xff]) ^ (T[13][(hi >> 8) & 0xff] ^ T[12][hi & 0xff]);
        uint32_t b = (T[11][c[4]] ^ T[10][c[5]]) ^ (T[9][c[6]] ^ T[8][c[7]]);
        uint32_t d = (T[7][c[8]] ^ T[6][c[9]]) ^ (T[5][c[10]] ^ T[4][c[11]]);
        uint32_t e = (T[3][c[12]] ^ T[2][c[13]]) ^ (T[1][c[14]] ^ T[0][c[15]]);
        s = (a ^ b) ^ (d ^ e);
        c += 16; n -= 16;
    }
    return fwd(s, c, n);
}

// Overcopy in 32-byte chunks: forward from d, or right-aligned so that d+n is exact.
static inline void up32(uint8_t* d, const uint8_t* s, uint32_t n) {
    for (uint32_t k = 0; k < n; k += 32) memcpy(d + k, s + k, 32);
}
static inline void down32(uint8_t* d, const uint8_t* s, uint32_t n) {
    for (int64_t k = n; k > 0; k -= 32) memcpy(d + k - 32, s + k - 32, 32);
}
static bool get(FILE* f, void* p, size_t n) { return fread(p, 1, n, f) == n; }
static bool load(FILE* f, Block& b) {
    uint32_t h[15];
    if (!get(f, h, sizeof h)) return false;
    if (h[0] != 0x454e4453) { fprintf(stderr, "bad magic\n"); exit(2); }
    b.block = h[1]; b.crc = h[2]; b.m = h[3]; b.bits = h[4]; b.start = h[5]; b.closed = h[6];
    b.prefix = {h[7], h[8]}; b.suffix = {h[9], h[10]};
    uint32_t pool = h[11]; b.ntable = h[12]; b.N = h[13]; b.nsends = h[14];
    get(f, &b.hash, 8);
    b.table.resize(b.ntable); get(f, b.table.data(), 8 * b.ntable);
    b.pool.resize(pool); get(f, &b.pool[0], pool);
    b.edges.resize(b.m); get(f, b.edges.data(), 4 * b.m);
    b.sends.resize(b.nsends); get(f, b.sends.data(), 16 * b.nsends);
    return true;
}

using Clock = chrono::steady_clock;
static const char* ONLY = getenv("ONLY_ARM");  // run the listed arms once (comma-separated), for instruction counts
template <class F> static double best(const char* name, int reps, F f) {
    if (ONLY) { string l = string(",") + ONLY + ","; if (l.find(string(",") + name + ",") != string::npos) f(); return 0; }
    double t = 1e30;
    for (int r = 0; r < reps; r++) {
        auto a = Clock::now(); f(); auto z = Clock::now();
        t = min(t, chrono::duration<double, nano>(z - a).count());
    }
    return t;
}
static volatile uint32_t sink;

int main(int argc, char** argv) {
    tables();
    FILE* f = fopen(argv[1], "rb");
    if (!f) return 2;
    int reps = argc > 2 ? atoi(argv[2]) : 7;
    printf("block,m,N,runs_hint,wire1,wire2,one,two,one_b,two_b,s16,one_f,two_f,c1,c2,pool,ntable,wire3,c3,two_g\n");
    Block b;
    int bad = 0;
    while (load(f, b)) {
        const uint32_t m = b.m, mask = (1u << b.bits) - 1;
        vector<uint8_t> padded(b.pool.size() + 128);
        memcpy(padded.data() + 64, b.pool.data(), b.pool.size());
        const uint8_t* pool = padded.data() + 64;
        const Word* tab = b.table.data();
        vector<uint32_t> fw(m), xr(m);
        vector<uint8_t> o1(b.N + 64), o2(b.N + 64);
        // Wiring. The sends give (dest, root, width, id) in the prototype's DFS order.
        double w1 = best("wire1", reps, [&] {
            for (auto& s : b.sends)
                for (uint32_t t = 0; t < s[2]; t++) fw[s[0] + t] = (s[3] << b.bits) | (s[1] + t);
        });
        if (fw != b.edges) { fprintf(stderr, "block %u: forward wiring differs\n", b.block); ++bad; }
        double w2 = best("wire2", reps, [&] {
            memset(xr.data(), 0, 4 * m);
            for (auto& s : b.sends)
                for (uint32_t t = 0; t < s[2]; t++) {
                    uint32_t i = s[0] + t, j = s[1] + t, h = s[3] << b.bits;
                    xr[i] ^= h | j;
                    xr[j] ^= h | i;
                }
        });
        vector<uint32_t> fw3(m), bw3(m);
        double w3 = best("wire3", reps, [&] {
            for (auto& s : b.sends)
                for (uint32_t t = 0; t < s[2]; t++) {
                    uint32_t i = s[0] + t, j = s[1] + t, h = s[3] << b.bits;
                    fw3[i] = h | j;
                    bw3[j] = h | i;
                }
        });
        if (fw3 != b.edges) { fprintf(stderr, "block %u: fw3 differs\n", b.block); ++bad; }
        const uint32_t* F = fw3.data();
        const uint32_t* B = bw3.data();
        // The seam edge closed -> start carries the split word.
        if ((b.edges[b.closed] & mask) != b.start) { fprintf(stderr, "block %u: seam\n", b.block); ++bad; }
        const uint32_t seam = b.edges[b.closed] >> b.bits;
        const uint32_t* E = b.edges.data();
        const uint32_t* X = xr.data();

        auto one = [&](uint8_t* out, bool crc) -> uint32_t {
            uint32_t c = ~0u;
            size_t at = 0;
            memcpy(out, pool + b.prefix.off, b.prefix.len);
            if (crc) c = fwd(c, out, b.prefix.len);
            at = b.prefix.len;
            uint32_t row = b.start;
            for (uint32_t j = 1; j < m; j++) {
                uint32_t e = E[row];
                Word w = tab[e >> b.bits];
                memcpy(out + at, pool + w.off, w.len);
                if (crc) c = fwd(c, pool + w.off, w.len);
                at += w.len;
                row = e & mask;
            }
            memcpy(out + at, pool + b.suffix.off, b.suffix.len);
            if (crc) c = fwd(c, pool + b.suffix.off, b.suffix.len);
            at += b.suffix.len;
            if (at != b.N || row != b.closed) { fprintf(stderr, "one: bad walk\n"); exit(3); }
            return ~c;
        };
        auto two = [&](uint8_t* out, bool crc) -> uint32_t {
            uint32_t L = ~0u, R = ~b.crc;
            size_t lo = 0, hi = b.N;
            memcpy(out, pool + b.prefix.off, b.prefix.len);
            if (crc) L = fwd(L, out, b.prefix.len);
            lo = b.prefix.len;
            hi -= b.suffix.len;
            memcpy(out + hi, pool + b.suffix.off, b.suffix.len);
            if (crc) R = back(R, out + hi, b.suffix.len);
            uint32_t lv = b.start, lop = (seam << b.bits) | b.closed;
            uint32_t rv = b.closed, rop = (seam << b.bits) | b.start;
            uint32_t left = m - 1;
            while (left >= 2) {
                uint32_t a = X[lv] ^ lop, z = X[rv] ^ rop;
                Word wa = tab[a >> b.bits], wz = tab[z >> b.bits];
                memcpy(out + lo, pool + wa.off, wa.len);
                hi -= wz.len;
                memcpy(out + hi, pool + wz.off, wz.len);
                if (crc) { L = fwd(L, pool + wa.off, wa.len); R = back(R, pool + wz.off, wz.len); }
                lo += wa.len;
                lop = (a & ~mask) | lv; lv = a & mask;
                rop = (z & ~mask) | rv; rv = z & mask;
                left -= 2;
            }
            if (left) {
                uint32_t a = X[lv] ^ lop;
                Word wa = tab[a >> b.bits];
                memcpy(out + lo, pool + wa.off, wa.len);
                if (crc) L = fwd(L, pool + wa.off, wa.len);
                lo += wa.len;
                lv = a & mask;
            }
            if (lo != hi || lv != rv) { fprintf(stderr, "two: ends do not meet\n"); exit(3); }
            return crc ? (L == R ? b.crc : ~b.crc) : 0;
        };
        auto onef = [&](uint8_t* out) {
            memcpy(out, pool + b.prefix.off, b.prefix.len);
            size_t at = b.prefix.len;
            uint32_t row = b.start;
            for (uint32_t j = 1; j < m; j++) {
                uint32_t e = E[row];
                Word w = tab[e >> b.bits];
                up32(out + at, pool + w.off, w.len);
                at += w.len;
                row = e & mask;
            }
            memcpy(out + at, pool + b.suffix.off, b.suffix.len);
            if (at + b.suffix.len != b.N || row != b.closed) { fprintf(stderr, "onef: bad walk\n"); exit(3); }
        };
        auto twof = [&](uint8_t* out) {
            size_t lo = 0, hi = b.N;
            memcpy(out, pool + b.prefix.off, b.prefix.len);
            lo = b.prefix.len;
            hi -= b.suffix.len;
            memcpy(out + hi, pool + b.suffix.off, b.suffix.len);
            uint32_t lv = b.start, lop = (seam << b.bits) | b.closed;
            uint32_t rv = b.closed, rop = (seam << b.bits) | b.start;
            uint32_t left = m - 1;
            while (left >= 2) {
                uint32_t a = X[lv] ^ lop, z = X[rv] ^ rop;
                Word wa = tab[a >> b.bits], wz = tab[z >> b.bits];
                if (hi - lo >= size_t(wa.len) + wz.len + 64) {
                    up32(out + lo, pool + wa.off, wa.len);
                    hi -= wz.len;
                    down32(out + hi, pool + wz.off, wz.len);
                } else {
                    memcpy(out + lo, pool + wa.off, wa.len);
                    hi -= wz.len;
                    memcpy(out + hi, pool + wz.off, wz.len);
                }
                lo += wa.len;
                lop = (a & ~mask) | lv; lv = a & mask;
                rop = (z & ~mask) | rv; rv = z & mask;
                left -= 2;
            }
            if (left) {
                uint32_t a = X[lv] ^ lop;
                Word wa = tab[a >> b.bits];
                memcpy(out + lo, pool + wa.off, wa.len);
                lo += wa.len;
                lv = a & mask;
            }
            if (lo != hi || lv != rv) { fprintf(stderr, "twof: ends do not meet\n"); exit(3); }
        };
        double tc1 = best("c1", reps, [&] {
            uint32_t row = b.start, acc = 0;
            for (uint32_t j = 1; j < m; j++) { uint32_t e = E[row]; acc += e >> b.bits; row = e & mask; }
            sink = acc + row;
        });
        double tc2 = best("c2", reps, [&] {
            uint32_t lv = b.start, lop = (seam << b.bits) | b.closed;
            uint32_t rv = b.closed, rop = (seam << b.bits) | b.start, acc = 0;
            for (uint32_t left = m - 1; left >= 2; left -= 2) {
                uint32_t a = X[lv] ^ lop, z = X[rv] ^ rop;
                acc += (a >> b.bits) + (z >> b.bits);
                lop = (a & ~mask) | lv; lv = a & mask;
                rop = (z & ~mask) | rv; rv = z & mask;
            }
            sink = acc + lv + rv;
        });
        double tc3 = best("c3", reps, [&] {
            uint32_t lv = b.start, rv = b.closed, acc = 0;
            for (uint32_t left = m - 1; left >= 2; left -= 2) {
                uint32_t a = F[lv], z = B[rv];
                acc += (a >> b.bits) + (z >> b.bits);
                lv = a & mask; rv = z & mask;
            }
            sink = acc + lv + rv;
        });
        auto twog = [&](uint8_t* out) {
            size_t lo = 0, hi = b.N;
            memcpy(out, pool + b.prefix.off, b.prefix.len);
            lo = b.prefix.len;
            hi -= b.suffix.len;
            memcpy(out + hi, pool + b.suffix.off, b.suffix.len);
            uint32_t lv = b.start, rv = b.closed, left = m - 1;
            while (left >= 2) {
                uint32_t a = F[lv], z = B[rv];
                Word wa = tab[a >> b.bits], wz = tab[z >> b.bits];
                if (hi - lo >= size_t(wa.len) + wz.len + 64) {
                    up32(out + lo, pool + wa.off, wa.len);
                    hi -= wz.len;
                    down32(out + hi, pool + wz.off, wz.len);
                } else {
                    memcpy(out + lo, pool + wa.off, wa.len);
                    hi -= wz.len;
                    memcpy(out + hi, pool + wz.off, wz.len);
                }
                lo += wa.len;
                lv = a & mask; rv = z & mask;
                left -= 2;
            }
            if (left) {
                uint32_t a = F[lv];
                Word wa = tab[a >> b.bits];
                memcpy(out + lo, pool + wa.off, wa.len);
                lo += wa.len;
                lv = a & mask;
            }
            if (lo != hi || lv != rv) { fprintf(stderr, "twog: ends do not meet\n"); exit(3); }
        };
        vector<uint8_t> o5(b.N + 64);
        double t2g = best("two_g", reps, [&] { twog(o5.data()); });
        vector<uint8_t> o3(b.N + 64), o4(b.N + 64);
        double t1f = best("one_f", reps, [&] { onef(o3.data()); });
        double t2f = best("two_f", reps, [&] { twof(o4.data()); });
        double t1 = best("one", reps, [&] { one(o1.data(), false); });
        double t2 = best("two", reps, [&] { two(o2.data(), false); });
        uint32_t c1 = 0, c2 = 0, c3 = 0;
        double t1b = best("one_b", reps, [&] { c1 = one(o1.data(), true); });
        double t2b = best("two_b", reps, [&] { c2 = two(o2.data(), true); });
        double ts = best("s16", reps, [&] { c3 = ~s16(~0u, o1.data(), b.N); });
        uint64_t h = 1469598103934665603ull;
        for (uint32_t i = 0; i < b.N; i++) { h ^= o1[i]; h *= 1099511628211ull; }
        if (!ONLY && (h != b.hash || memcmp(o1.data(), o2.data(), b.N) || memcmp(o1.data(), o3.data(), b.N) || memcmp(o1.data(), o4.data(), b.N) || memcmp(o1.data(), o5.data(), b.N) || c1 != b.crc || c2 != b.crc || c3 != b.crc)) {
            fprintf(stderr, "block %u: output or CRC mismatch\n", b.block);
            ++bad;
        }
        printf("%u,%u,%u,0,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%.0f,%zu,%u,%.0f,%.0f,%.0f\n", b.block, m, b.N, w1, w2, t1, t2, t1b, t2b, ts, t1f, t2f, tc1, tc2, b.pool.size(), b.ntable, w3, tc3, t2g);
    }
    if (bad) fprintf(stderr, "%d failures\n", bad);
    return bad ? 1 : 0;
}
