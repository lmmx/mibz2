#pragma once
#include "clock_tiles.hpp"
#include "banks.hpp"
namespace ticket {
using namespace cone;
using bank::Mask;
constexpr U ones = 0x0101010101010101ULL;
constexpr int price[16] = {0, 0, 1, 1, 2, 1, 3, 1, 4, 1, 5, 2, 6, 2, 7, 3};
inline X countTable() {
    return _mm_setr_epi8(0, 0, 1, 1, 2, 1, 3, 1, 4, 1, 5, 2, 6, 2, 7, 3);
}
template <bool depth> inline U count(U states) {
    U fields = (states >> 3) & (ones * 15);
    if constexpr (!depth)
        return (fields >> 1) & (ones * 7);
    return _mm_cvtsi128_si64(_mm_shuffle_epi8(countTable(), _mm_cvtsi64_si128(fields)));
}
inline int scalarPrice(int response) {
    return price[(response >> 3) & 15];
}
struct Labels {
    int H, W, E, split[21], offset[21];
    Byte lex[259];
    void setup(const V &l, const Tree &t, int h) {
        H = h;
        W = t.width;
        E = l.size() - 1;
        copy_n(t.split, W + 1, split);
        int cnt[21]{};
        for (int v : l)
            cnt[v]++;
        int k = 0;
        for (int d = 1; d <= W; d++) {
            int n = cnt[d];
            cnt[d] = k;
            k += n;
            offset[d] = k + split[d] - 1;
        }
        for (int i = 0; i <= E; i++)
            lex[cnt[l[i]]++] = i;
    }
    inline pair<int, int> get(U bits) const {
        for (int d = 1; d <= W; d++) {
            int j = (~bits) >> (64 - d);
            if (j >= split[d])
                return {d, lex[offset[d] - j]};
        }
        throw logic_error("invalid code");
    }
    inline pair<int, int> escape(const Byte *base, int i) const {
        U x;
        memcpy(&x, base + (i >> 3), 8);
        return get(__builtin_bswap64(x) << (i & 7));
    }
};
struct Slots {
    int shape[2][16], start[2];
    Byte index[2][259], enddepth[2][128];
    // A decoded cell within a shape can use any column occupied by it.
    Byte name[2][16][8][8];
    template <bool depth> bool label(const Tree &t, int minLen) {
        int n[2] = {};
        for (int e = 0; e < 2; e++) {
            int k = 0;
            fill_n(index[e], t.states + 1, Byte(255));
            auto push = [&](int p) {
                if (p > 0 && index[e][p] == 255) {
                    if (k < 16)
                        shape[e][k] = p;
                    index[e][p] = k++;
                }
            };
            push(t.root);
            for (int j = 1; j <= t.states; j++)
                push(t.step(j, e));
            if (k > 16)
                return false;
            n[e] = k;
            fill(shape[e] + k, shape[e] + 16, 0);
            start[e] = 0;
        }
        if constexpr (!depth)
            return true;
        // All actual depths below seven, plus one bit for any deeper prefix.
        Byte seen[2][16]{};
        seen[0][0] = seen[1][0] = 1;
        auto walk = [&](auto &&f, int q, int d) -> void {
            for (int e = 0; e < 2; e++) {
                int y = t.branch[q][e];
                if (y <= 0)
                    continue;
                auto &z = seen[e][index[e][y]];
                int bit = 1 << min(7, d + 1);
                if (!(z & bit)) {
                    z |= bit;
                    f(f, y, d + 1);
                }
            }
        };
        walk(walk, t.root, 0);
        bank::Plan plan;
        plan.B = {1, 4, 2, 1, 0, 0, 0, 0};
        for (int e = 0; e < 2; e++) {
            vector<bank::Need> v(n[e]);
            for (int j = 0; j < n[e]; j++) {
                auto &a = v[j];
                a.q = shape[e][j];
                int x = seen[e][j];
                if (x & 128)
                    a.see(0, 0);
                for (int y = x & 127; y; y &= y - 1) {
                    int d = __builtin_ctz(y);
                    for (int c = 1; c <= 1 + (6 - d) / minLen; c++)
                        a.see(c, d);
                }
            }
            vector<pair<int, int>> path;
            if (plan.cost(v, &path) > 16)
                return false;
            int next[2] = {0, 8};
            fill_n(shape[e], 16, 0);
            for (int j = 0; j < n[e]; j++) {
                auto [x, y] = path[j];
                auto a = v[j];
                int q = a.q;
                int first = x ? next[0] : next[1];
                index[e][q] = first;
                if (j == 0)
                    start[e] = first;
                for (int i = 0; i < x + y; i++) {
                    int low = next[i >= x]++;
                    shape[e][low] = q;
                    for (int h = 0; h < 8; h++) {
                        int code = low + (h << 4), c = scalarPrice(code);
                        int &w = a.depths[c];
                        if (!w)
                            continue;
                        int d = __builtin_ctz(w);
                        w &= w - 1;
                        enddepth[e][code] = d;
                        name[e][first][c][d] = code;
                        if (!c)
                            assert(code == first);
                    }
                }
                for (int d : a.depths)
                    assert(!d);
            }
        }
        return true;
    }
};
struct Tags {
    X step[7][4];
    void build(const Tree &t, const Slots &s) {
        for (int a = 0; a < 2; a++)
            for (int e = 0; e < 2; e++) {
                Byte v[16]{}, hit[16]{};
                for (int i = 0; i < 16; i++) {
                    int p = s.shape[a][i];
                    int k = p ? t.branch[p][e] : -1;
                    v[i] = k < 0 ? 135 : k > 0 ? s.index[e][k] : 128;
                    hit[i] = k == 0;
                }
                X first, delta;
                memcpy(&first, v, 16);
                memcpy(&delta, hit, 16);
                for (int j = 0; j < 7; j++) {
                    step[j][2 * a + e] = first;
                    first = _mm_add_epi8(first, delta);
                }
            }
    }
    static inline X product(X a, X b) {
        X stop = _mm_cmpgt_epi8(_mm_setzero_si128(), a);
        return _mm_or_si128(_mm_and_si128(a, stop), _mm_shuffle_epi8(b, a));
    }
    template <int d, int h> static void words(X *out, const X *x, const X *y) {
        for (int u = 0; u < (2 << d); u++)
            for (int v = 0; v < (1 << h); v++)
                out[(u << h) | v] = product(x[u], y[((u & 1) << h) | v]);
    }
};
struct Program {
    alignas(64) X row[256];
    alignas(64) X masks[256];
    Slots slots;
    Labels letters;
    struct Outcome {
        int q, m;
    };
    template <bool depth> void install(const Tree &t) {
        // Build all root responses with an initial hit at position zero and 0..6 more bits.
        // Leaf mask origin follows the sentinel to the right position in the tile.
        Outcome y[128];
        y[1] = {t.root, 1};
        for (int v = 2; v < 128; v++) {
            auto [q, m] = y[v >> 1];
            if (q > 0) {
                int p = t.branch[q][v & 1];
                if (!p)
                    m |= 1 << (31 - __builtin_clz(v));
                q = p ? p : t.root;
            }
            y[v] = {q, m};
        }
        Tags z;
        z.build(t, slots);
        X ab[8], abc[16], de[8], fg[8], defg[32];
        Tags::words<1, 1>(ab, z.step[0], z.step[1]);
        Tags::words<2, 1>(abc, ab, z.step[2]);
        Tags::words<1, 1>(de, z.step[3], z.step[4]);
        Tags::words<1, 1>(fg, z.step[5], z.step[6]);
        Tags::words<2, 2>(defg, de, fg);
        for (int u = 0; u < 64; u++) {
            Byte answer[8], bound[8];
            answer[7] = 128;
            bound[7] = 0;
            for (int j = 0; j < 7; j++) {
                int depthLeft = 6 - j;
                int x = (1 << depthLeft) | (u & ((1 << depthLeft) - 1));
                auto [p, m] = y[x];
                int n = __builtin_popcount(m), e = u & 1;
                bound[j] = m << j;
                if (p < 0)
                    answer[j] = 128 + (n << 4);
                else {
                    int i = slots.index[e][p];
                    if constexpr (depth) {
                        int d = 6 - (31 - __builtin_clz(bound[j]));
                        answer[j] = slots.name[e][i][n][d];
                        assert(slots.shape[e][answer[j] & 15] == p &&
                               scalarPrice(answer[j]) == n);
                    } else
                        answer[j] = i + (n << 4);
                }
            }
            X a = _mm_loadl_epi64((X *)answer), b = _mm_loadl_epi64((X *)bound);
            for (int w = u; w < 256; w += 64) {
                X tag = Tags::product(abc[w >> 4], defg[w & 31]);
                X pick = _mm_xor_si128(tag, _mm_set1_epi8(-128));
                X stays = _mm_and_si128(tag, _mm_cmpgt_epi8(_mm_setzero_si128(), pick));
                row[w] = _mm_or_si128(stays, _mm_shuffle_epi8(a, pick));
                masks[w] = _mm_shuffle_epi8(b, pick);
            }
        }
    }
    template <bool depth> void build(const V &l) {
        int h = *max_element(l.begin(), l.end());
        for (; h > 0; h--) {
            Tree t(l, h, true);
            if (t.root < 0)
                break;
            int minLen = 21;
            for (int q = 0; q + 1 < (int)l.size(); q++)
                minLen = min(minLen, l[q]);
            if (slots.label<depth>(t, minLen)) {
                letters.setup(l, t, h);
                install<depth>(t);
                return;
            }
        }
        throw logic_error("no depth");
    }
    template <int j> inline X take(U u, X &v) const {
        return v = _mm_shuffle_epi8(row[Byte(u >> (56 - j * 7))], v);
    }
    inline U group(U u, X &v) const {
        X a = take<0>(u, v), b = take<1>(u, v), c = take<2>(u, v), d = take<3>(u, v);
        X e = take<4>(u, v), f = take<5>(u, v), g = take<6>(u, v), h = take<7>(u, v);
        X i = _mm_unpacklo_epi16(_mm_unpacklo_epi8(a, b), _mm_unpacklo_epi8(c, d));
        X j = _mm_unpacklo_epi16(_mm_unpacklo_epi8(e, f), _mm_unpacklo_epi8(g, h));
        return _mm_cvtsi128_si64(_mm_unpacklo_epi32(i, j));
    }
    inline int mask(int raw, int index) const {
        return ((const Byte *)masks)[raw * 16 + (index & 15)];
    }
};

struct Packet {
    U raw, state;
};
struct Dir {
    int book, through, words, extra;
};
struct Span {
    int at, words, packets, runs;
};
inline int start(const Program &t, U raw) {
    return t.slots.start[raw >> 63];
}
inline int atmask(const Program &t, const Packet &g, int before, int j) {
    int col = j ? int(g.state >> (8 * (j - 1))) : before;
    return t.mask(Byte(g.raw >> (56 - 7 * j)), col);
}
// All-ordinary groups can continue without another lookup.
// Store mask of a poisoned tile in spare seven bits.
template <bool depth>
__attribute__((noinline)) Span scan(const Byte *base, int i, const Program *books,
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
            int first = k;
            U u;
            memcpy(&u, p, 8);
            u = __builtin_bswap64(u) << off;
            int entry = start(t, u);
            X state = _mm_cvtsi32_si128(entry);
            U c = 0, excess;
            int tot;
            for (;;) {
                U b = t.group(u, state);
                c = count<depth>(b);
                excess = b & fail;
                buf[k++] = {u & ~U(127), b};
                if (__builtin_expect(excess != 0, 0)) {
                    c &= excess - 1;
                    int m = __builtin_ctzll(excess) >> 3;
                    int pre = k - 1 == first ? entry : int(buf[k - 2].state >> 56);
                    buf[k - 1].raw |= atmask(t, buf[k - 1], pre, m);
                    break;
                }
                tot = int((c * ones) >> 56);
                if (tot >= budget)
                    break;
                i += 56;
                p += 7;
                budget -= tot;
                memcpy(&u, p, 8);
                u = __builtin_bswap64(u) << off;
            }
            U sums = c * ones;
            tot = int(sums >> 56);
            int prev = k - 1 == first ? entry : int(buf[k - 2].state >> 56);
            if (tot >= budget) {
                int j = __builtin_ctzll((sums + ones * (128 - budget)) & fail) >> 3;
                int used = Byte((sums << 8) >> (j * 8));
                int m = atmask(t, buf[k - 1], prev, j);
                i += 7 * j + selected(m, budget - used);
                dir[cuts++] = {g, k, words, -1};
                break;
            }
            budget -= tot;
            int tile = __builtin_ctzll(excess) >> 3;
            for (int j = tile; j >= tile - 3; j--) {
                int z = k - 1 - (j < 0);
                if (z < first)
                    break;
                int before = z == first ? entry : int(buf[z - 1].state >> 56);
                int mask = atmask(t, buf[z], before, j & 7);
                if (mask) {
                    i += j * 7 + 32 - __builtin_clz(mask);
                    break;
                }
            }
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
} // namespace ticket
