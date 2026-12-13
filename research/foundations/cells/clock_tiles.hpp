#pragma once
#include "clock_tree.hpp"
#include <immintrin.h>
namespace cone {
using X = __m128i;
constexpr U fail = 0x8080808080808080ULL;
struct Row {
    X next, mask;
    template <int d, bool last> void product(const Row &a, const Row &b) {
        X keep = _mm_and_si128(a.next, _mm_set1_epi8(-128));
        next = _mm_or_si128(keep, _mm_shuffle_epi8(b.next, a.next));
        mask = _mm_or_si128(a.mask, _mm_slli_epi16(_mm_shuffle_epi8(b.mask, a.next), d));
        if constexpr (last)
            mask = _mm_or_si128(mask, _mm_and_si128(next, _mm_set1_epi8(-128)));
    }
};
template <int d, int h, bool last> void compose(Row *out, const Row *a, const Row *b) {
    for (int i = 0; i < (2 << d); i++)
        for (int j = 0; j < (1 << h); j++)
            out[(i << h) + j].product<d, last>(a[i], b[((i & 1) << h) + j]);
}
struct Book {
    alignas(64) Row tab[256];
    int ceiling;
    int split[21], E, width;
    int ids[2], label[2][259], live[2][259];
    void build(const V &lengths) {
        for (int h = *max_element(lengths.begin(), lengths.end());; --h) {
            assert(h > 0);
            Tree t(lengths, h, true);
            if (t.root < 0)
                throw logic_error("no accepted words");
            bool fit = true;
            for (int a = 0; a < 2; a++) {
                fill_n(label[a], t.states + 1, -1);
                int n = 0;
                auto push = [&](int r) {
                    if (r > 0 && label[a][r] < 0) {
                        label[a][r] = n;
                        live[a][n++] = r;
                    }
                };
                // Provide root for either possible preceding bit when starting.
                push(t.root);
                for (int s = 1; s <= t.states; s++)
                    push(t.step(s, a));
                ids[a] = n;
                if (n > 16)
                    fit = false;
            }
            if (!fit)
                continue;
            ceiling = h;
            E = t.E;
            width = t.width;
            copy_n(t.split, width + 1, split);
            Row one[4], two[8], three[16], four[32];
            for (int a = 0; a < 2; a++)
                for (int b = 0; b < 2; b++) {
                    alignas(16) Byte next[16] = {}, mask[16] = {};
                    for (int i = 0; i < ids[a]; i++) {
                        int p = t.branch[live[a][i]][b];
                        mask[i] = p == 0;
                        next[i] = p < 0 ? 128 : p == 0 ? 0 : label[b][p];
                        assert(p < 0 || next[i] < 16);
                    }
                    memcpy(&one[2 * a + b].next, next, 16);
                    memcpy(&one[2 * a + b].mask, mask, 16);
                }
            compose<1, 1, false>(two, one, one);
            compose<2, 1, false>(three, two, one);
            compose<2, 2, false>(four, two, two);
            compose<3, 4, true>(tab, three, four);
            return;
        }
    }
    // Full book, return minus length on EOB.
    inline int escape(const Byte *base, int i) const {
        U u;
        memcpy(&u, base + (i >> 3), 8);
        u = __builtin_bswap64(u) << (i & 7);
        for (int d = 1; d <= width; d++) {
            int j = (~u) >> (64 - d);
            if (j >= split[d])
                return d == E && j == split[d] ? -d : d;
        }
        throw logic_error("bad escape");
    }
    template <int j> inline X turn(U u, X &state) const {
        auto &r = tab[Byte(u >> (56 - 7 * j))];
        auto v = _mm_shuffle_epi8(r.mask, state);
        state = _mm_shuffle_epi8(r.next, state);
        return v;
    }
    inline U group(U u, X &state) const {
        X a = turn<0>(u, state), b = turn<1>(u, state), c = turn<2>(u, state),
          d = turn<3>(u, state);
        X e = turn<4>(u, state), f = turn<5>(u, state), g = turn<6>(u, state),
          h = turn<7>(u, state);
        auto i = _mm_unpacklo_epi16(_mm_unpacklo_epi8(a, b), _mm_unpacklo_epi8(c, d));
        auto j = _mm_unpacklo_epi16(_mm_unpacklo_epi8(e, f), _mm_unpacklo_epi8(g, h));
        return _mm_cvtsi128_si64(_mm_unpacklo_epi32(i, j));
    }
};
struct Stretch {
    int book, count;
};
struct Seen {
    int at, words;
    U *finish;
};
inline int selected(U m, int n) {
    return __builtin_ctzll(_pdep_u64(U(1) << (n - 1), m)) + 1;
}
// Trusted complete codes and enough zero padding. No selector or EOB hints.
template <bool Emit = true>
__attribute__((noinline)) Seen read_tiles(const Byte *base, int i, const Book *books,
                                          const Stretch *runs, int n, U *out) {
    int words = 0;
    for (int r = 0; r < n; r++) {
        auto &t = books[runs[r].book];
        int budget = runs[r].count;
        words += budget;
        for (;;) {
            X state = _mm_setzero_si128();
            U back = 0;
            int off = (i - 1) & 7;
            auto ptr = base + ((i - 1) >> 3);
            U m = 0;
            for (;;) {
                U bits;
                memcpy(&bits, ptr, 8);
                U result = t.group(__builtin_bswap64(bits) << off, state);
                m = _pext_u64(result, ~fail);
                U excess = result & fail;
                if (__builtin_expect(excess != 0, 0)) {
                    m = _pext_u64(result & (excess - 1), ~fail);
                    break;
                }
                int cnt = __builtin_popcountll(m);
                if (cnt >= budget)
                    break;
                if constexpr (Emit)
                    *out++ = m;
                budget -= cnt;
                back = m;
                i += 56;
                ptr += 7;
            }
            int cnt = __builtin_popcountll(m);
            if (cnt >= budget) {
                int p = selected(m, budget);
                if constexpr (Emit)
                    *out++ = _bzhi_u64(m, p) | (U(64) << 56);
                i += p;
                break;
            }
            // Stop. The exceptional word may have started in the preceding group.
            budget -= cnt;
            i += m ? 64 - __builtin_clzll(m) : back ? 8 - __builtin_clzll(back) : 0;
            int d = t.escape(base, i);
            i += abs(d);
            budget--;
            bool cut = !budget || d < 0;
            if constexpr (Emit)
                *out++ = m | (U(abs(d) + 64 * cut) << 56);
            if (d < 0)
                return {i, words - budget, out};
            if (cut)
                break;
        }
    }
    throw logic_error("no end");
}
inline vector<Stretch> coalesce(const Header &h) {
    vector<Stretch> a;
    for (int g : h.sel) {
        if (a.empty() || a.back().book != g)
            a.push_back({g, 0});
        a.back().count += 50;
    }
    return a;
}
} // namespace cone
