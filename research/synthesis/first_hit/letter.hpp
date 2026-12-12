#pragma once
// Research on the checked pin. See README.md for the source of the exact tile clock.
#include "clock_tiles.hpp"
namespace arrive {
using namespace cone;
using P = uint32_t;
constexpr U low56 = (U(1) << 56) - 1;
static inline P peek(const Byte *base, int p) {
    P v;
    memcpy(&v, base + (p >> 3), 4);
    return __builtin_bswap32(v) << (p & 7);
}
static inline U load(const Byte *base, int p) {
    U v;
    memcpy(&v, base + (p >> 3), 8);
    return __builtin_bswap64(v) << (p & 7);
}
struct Alphabet {
    // At length d subtract the canonical lower bound, then add the
    // number of earlier leaves. Only low 8 bits of the sum are needed.
    Byte delta[64], perm[256];
    alignas(64) U more[128];
    void build(const Byte *len, int alpha, bool table) {
        if (alpha > 256) abort();
        P next[21] = {}, lower[21] = {}, n[21] = {};
        for (int i = 0; i < alpha; i++) ++n[len[i]];
        P count = 0, u = 0;
        fill_n(delta, 64, 0);
        fill_n(perm, 256, 0);
        for (int i = 1; i <= 20; i++) {
            u *= 2;
            lower[i] = u;
            next[i] = count;
            delta[i] = count - u;
            count += n[i];
            u += n[i];
        }
        assert(u == 1 << 20);
        for (int i = 0; i < alpha; i++)
            perm[next[len[i]]++] = i;
        if (!table) return;
        more[0] = 0;
        // A sentinel and up to 6 payload bits. Appending right to left
        // by prepending the first leaf uses a smaller suffix entry.
        for (int h = 0; h <= 6; h++) {
            P k = 0;
            for (int d = 1; d <= h; d++) {
                int r = h - d;
                for (P j = 0; j < n[d]; j++) {
                    U x = perm[Byte(delta[d] + lower[d] + j)];
                    for (int b = 1 << r; b < (2 << r); b++) {
                        U w = more[b];
                        // Count bits at 56, remaining unused length at 60.
                        more[(1 << h) + k++] =
                            ((w & 0xf000000000000000ULL) | ((w + (U(1) << 56)) & (U(15) << 56))) |
                            ((w & low56) << 8) | x;
                    }
                }
            }
            for (; k < P(1) << h; k++)
                more[(1 << h) + k] = U(h) << 60;
        }
    }
    inline Byte symbol(P code, int d) const {
        return perm[Byte(code + delta[d])];
    }
    inline Byte at(const Byte *base, int p, int d) const {
        return symbol(peek(base, p) >> (32 - d), d);
    }
    // D. The exact lengths are given by consecutive hits.
    inline void emit_d(const Byte *base, int p, U mask, int &last, Byte *&out) const {
        for (; mask; mask &= mask - 1) {
            int end = p + 1 + __builtin_ctzll(mask);
            *out++ = at(base, last, end - last);
            last = end;
        }
    }
    // H. Use just one observed hit per tile. The restart already tells
    // the final position. Limit the actual spelling in the very last tile.
    inline void emit_h(const Byte *base, int p, U mask, int &last, Byte *&out, int tail) const {
        U u = load(base, p);
        while (mask) {
            int d = __builtin_ctzll((mask & 127) | 128);
            if (d < 7) {
                int end = p + d + 1;
                out[0] = at(base, last, end - last);
                int high = std::min(p + 7, tail);
                int w = high - end;
                U s = more[(1 << w) | _bzhi_u32(P(u >> (64 - (high - p))), w)];
                memcpy(out + 1, &s, 8);
                out += 1 + (s >> 56 & 15);
                last = high - (s >> 60);
            }
            u <<= 7;
            p += 7;
            mask >>= 7;
        }
    }
    // B. Each of eight independent answers may overstore. Its successor
    // overwrites the speculative excess, even at a change of selector.
    template<int i>
    inline void tile(U bits, U mask, U back, Byte *out) const {
        constexpr int start = i * 7;
        P x = mask >> start;
        // Before and after this tile origin. For an empty tile we still
        // perform a safe lookup, whose result lies beyond the true output.
        U prev = (back >> start) | ((mask << 1) << (63 - start));
        int a = __builtin_clzll(prev | 1);
        int r = 6 - __builtin_ctz((x & 127) | 64);
        int d = 7 - r + a;
        P raw = bits >> (i < 4 ? 21 - start : 49 - start);
        U letters = more[(1 << r) | _bzhi_u32(raw, r)] << 8;
        letters |= symbol(_bzhi_u32(raw >> r, d), d & 63);
        int k = __builtin_popcountll(mask & ((U(1) << start) - 1));
        memcpy(out + k, &letters, 8);
    }
    template<size_t... I>
    inline void group(U hi, U lo, U mask, U back, Byte *out, index_sequence<I...>) const {
        (tile<I>(I < 4 ? hi : lo, mask, back, out), ...);
    }
    inline void emit_b(const Byte *base, int p, U mask, int &last, Byte *&out) const {
        // End-aligned 28-bit halves leave at least 29 bits of context.
        U hi = load(base, p - 28) >> 8;
        U lo = load(base, p) >> 8;
        U back = (U(1) << 63) >> (p - last);
        group(hi, lo, mask, back, out, make_index_sequence<8>{});
        out += __builtin_popcountll(mask);
        if (mask) last = p + 64 - __builtin_clzll(mask);
    }
};
template<char mode>
__attribute__((noinline)) Byte *recover(const Byte *base, int pos, const Alphabet *books,
                                      const Stretch *runs, const U *m, const U *end, Byte *out) {
    int last = pos;
    const Alphabet *book = &books[runs->book];
    for (; m != end; m++) {
        U u = *m;
        int top = u >> 56;
        U mask = u & low56;
        if constexpr (mode == 'D') book->emit_d(base, pos, mask, last, out);
        if constexpr (mode == 'H') {
            int tail = top && mask ? pos + 64 - __builtin_clzll(mask) : pos + 56;
            book->emit_h(base, pos, mask, last, out, tail);
        }
        if constexpr (mode == 'B') book->emit_b(base, pos, mask, last, out);
        if (!top) {
            pos += 56;
            continue;
        }
        if (int q = top & 63) {
            *out++ = book->at(base, last, q);
            last += q;
        }
        pos = last;
        if ((top & 64) && m + 1 < end)
            book = &books[(++runs)->book];
    }
    return out;
}
} // namespace arrive
