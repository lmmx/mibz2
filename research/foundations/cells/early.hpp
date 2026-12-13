#pragma once
#include "ticket.hpp"
namespace early {
using namespace ticket;
struct Dual {
    X state, mask;
};
template <int j> inline Dual read(const Program &t, U u, X &v) {
    int c = Byte(u >> (56 - 7 * j));
    X m = _mm_shuffle_epi8(t.masks[c], v);
    v = _mm_shuffle_epi8(t.row[c], v);
    return {v, m};
}
inline U gather(X a, X b, X c, X d, X e, X f, X g, X h) {
    X i = _mm_unpacklo_epi16(_mm_unpacklo_epi8(a, b), _mm_unpacklo_epi8(c, d));
    X j = _mm_unpacklo_epi16(_mm_unpacklo_epi8(e, f), _mm_unpacklo_epi8(g, h));
    return _mm_cvtsi128_si64(_mm_unpacklo_epi32(i, j));
}
inline pair<U, U> group(const Program &t, U u, X &v) {
    Dual a = read<0>(t, u, v), b = read<1>(t, u, v), c = read<2>(t, u, v), d = read<3>(t, u, v);
    Dual e = read<4>(t, u, v), f = read<5>(t, u, v), g = read<6>(t, u, v), h = read<7>(t, u, v);
    return {gather(a.state, b.state, c.state, d.state, e.state, f.state, g.state, h.state),
            gather(a.mask, b.mask, c.mask, d.mask, e.mask, f.mask, g.mask, h.mask)};
}
// Exactly the same builds, writes and segment policy as ticket::scan.
__attribute__((noinline)) inline Span scan(const Byte *base, int i, const Program *books,
                                           const Stretch *s, int many, Packet *buf, Dir *dir) {
    int words = 0, k = 0, cuts = 0;
    for (int r = 0; r < many; r++) {
        int g = s[r].book;
        auto &t = books[g];
        int budget = s[r].count;
        words += budget;
        for (;;) {
            int off = (i - 1) & 7;
            auto p = base + ((i - 1) >> 3);
            U u;
            memcpy(&u, p, 8);
            u = __builtin_bswap64(u) << off;
            int entry = start(t, u);
            X state = _mm_cvtsi32_si128(entry);
            U back = 0, m = 0;
            int tot;
            for (;;) {
                auto [b, a] = group(t, u, state);
                U excess = b & fail;
                buf[k++] = {u & ~U(127), b};
                if (__builtin_expect(excess != 0, 0)) {
                    a &= excess - 1;
                    int where = __builtin_ctzll(excess) & ~7;
                    buf[k - 1].raw = (u & ~U(127)) | Byte(a >> where);
                    m = _pext_u64(a, ~fail);
                    break;
                }
                m = _pext_u64(a, ~fail);
                tot = __builtin_popcountll(m);
                if (tot >= budget)
                    break;
                i += 56;
                p += 7;
                budget -= tot;
                back = m;
                memcpy(&u, p, 8);
                u = __builtin_bswap64(u) << off;
            }
            tot = __builtin_popcountll(m);
            if (tot >= budget) {
                i += selected(m, budget);
                dir[cuts++] = {g, k, words, -1};
                break;
            }
            budget -= tot;
            i += m ? 64 - __builtin_clzll(m) : back ? 8 - __builtin_clzll(back) : 0;
            auto [d, v] = t.letters.escape(base, i);
            dir[cuts++] = {g, k, words - budget, v};
            i += d;
            budget--;
            if (v == t.letters.E)
                return {i, words - budget, k, cuts};
            if (!budget)
                break;
        }
    }
    throw logic_error("no end");
}
} // namespace early
