// Attempt 2 receiver for the fixed-window boundary receipts (README.md). Same receipt
// semantics as recover.hpp; the words of each selector run are first flattened to their
// start bits, then mapped eight at a time by AVX2 gathers through a K-bit peek table built
// from bzip2's canonical code. Codes longer than K bits are flagged and mapped by
// recover.hpp's canonical rule. Trusted checked pin only; lab research fixture.
#pragma once
#include "recover.hpp"
#include <immintrin.h>

namespace through {
constexpr int K = 10;
constexpr uint32_t LONG = 0x10000;
struct Peek {
    alignas(64) uint32_t t[1 << K];
    void build(const Canon &c) {
        for (auto &x : t)
            x = LONG;
        int i = 0;
        for (int d = 1; d <= 20; d++)
            for (int j = 0; j < c.count[d]; j++, i++)
                if (d <= K) {
                    uint32_t code = uint32_t(c.first[d] + j);
                    uint32_t lo = code << (K - d), hi = (code + 1) << (K - d);
                    for (uint32_t v = lo; v < hi; v++)
                        t[v] = c.perm[i];
                }
    }
};

// Words k in [a, b) start at pos[k] and end at pos[k+1]. pos[b+1 .. b+8] must be readable
// valid bit addresses. Writes out[a .. b+8) (the 8 past b are scratch). Returns long count.
static inline int map_run(const uint8_t *base, const uint32_t *pos, int64_t a, int64_t b,
                          const Peek &pk, const Canon &c, uint16_t *out) {
    const __m256i rev = _mm256_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12,
                                         3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12);
    const __m256i seven = _mm256_set1_epi32(7), flag = _mm256_set1_epi32(LONG);
    int longs = 0;
    for (int64_t k = a; k < b; k += 8) {
        __m256i s = _mm256_loadu_si256((const __m256i *)(pos + k));
        __m256i w = _mm256_i32gather_epi32((const int *)base, _mm256_srli_epi32(s, 3), 1);
        w = _mm256_sllv_epi32(_mm256_shuffle_epi8(w, rev), _mm256_and_si256(s, seven));
        __m256i v = _mm256_i32gather_epi32((const int *)pk.t, _mm256_srli_epi32(w, 32 - K), 4);
        __m128i lo = _mm256_castsi256_si128(v), hi = _mm256_extracti128_si256(v, 1);
        __m128i p16 = _mm_packus_epi32(_mm_and_si128(lo, _mm_set1_epi32(0xffff)),
                                       _mm_and_si128(hi, _mm_set1_epi32(0xffff)));
        _mm_storeu_si128((__m128i *)(out + k), p16);
        if (__builtin_expect(!_mm256_testz_si256(v, flag), 0)) {
            unsigned f = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_slli_epi32(v, 15)));
            while (f) {
                int64_t j = k + __builtin_ctz(f);
                f &= f - 1;
                if (j >= b)
                    continue;
                int d = int(pos[j + 1] - pos[j]);
                if (d <= K || d > 20)
                    return -1;
                uint32_t x = take(base, pos[j], d);
                if (uint32_t(x - c.first[d]) >= uint32_t(c.count[d]))
                    return -1;
                out[j] = c.perm[int32_t(x) + c.delta[d]];
                longs++;
            }
        }
    }
    return longs;
}

// One block; arguments as recover.hpp's recover, plus per-book peek tables and a position
// buffer of at least words + 72 entries. Returns words written (EOB last) or -1.
static inline int64_t recover2(const uint8_t *base, int64_t start, const U *in, const U *end,
                               const Canon *canon, const Peek *peek, const int *run_book,
                               int n_runs, uint16_t *out, int64_t cap, int eob, uint32_t *pos,
                               int64_t *longs) {
    int64_t k = 0, a = 0; // pos[k] = end of word k-1 (start of word k)
    int r = 0;
    uint32_t group = uint32_t(start);
    pos[0] = uint32_t(start);
    for (const U *p = in; p != end; ++p) {
        U e = *p;
        U m = e & ((U(1) << 56) - 1);
        uint32_t g1 = group + 1;
        uint32_t *q = pos + k + 1;
        k += __builtin_popcountll(m);
        if (k + 9 >= cap)
            return -1;
        while (m) { // eight unconditional stores per round (flatten)
            for (int t = 0; t < 8; t++) {
                q[t] = g1 + __builtin_ctzll(m | (U(1) << 63));
                m &= m - 1;
            }
            q += 8;
        }
        unsigned top = unsigned(e >> 56);
        if (!top) {
            group += 56;
            continue;
        }
        int esc = top & 63;
        if (esc) {
            pos[k + 1] = pos[k] + esc;
            k++;
        }
        group = pos[k];
        if (top & 64) {
            for (int t = 1; t <= 8; t++)
                pos[k + t] = pos[k];
            const int bk = run_book[r];
            int l = map_run(base, pos, a, k, peek[bk], canon[bk], out);
            if (l < 0)
                return -1;
            *longs += l;
            a = k;
            if (esc && out[k - 1] == eob)
                return (p + 1 == end) ? k : -1;
            if (++r >= n_runs)
                return -1;
        }
    }
    return -1;
}
} // namespace through
