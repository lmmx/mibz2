#pragma once
#include "clock_tiles.hpp"
namespace piece {
using namespace cone;
struct H {
    int to, val;
    bool operator==(const H &) const = default;
};
struct Arc {
    H l, r;
    bool operator==(const Arc &) const = default;
};
struct Machine {
    int E, W, Hmax, id[2][259], n[2], q[2][259], left[21]{}, base[21]{}, sz;
    Byte sym[259]{};
    Arc arc[259];
    int intern(Arc a) {
        for (int i = sz; i > 0; i--)
            if (arc[i] == a)
                return i;
        arc[++sz] = a;
        return sz;
    }
    H step(int index, int bit) const { return bit ? arc[index].r : arc[index].l; }
    void build(const V &l) {
        assert(l.size() >= 3 && l.size() <= 255);
        E = l.size() - 1;
        W = *max_element(l.begin(), l.end());
        int cnt[21]{}, dptr[21];
        for (int d : l)
            cnt[d]++;
        left[0] = 1;
        int k = 0;
        for (int d = 1; d <= W; d++) {
            left[d] = 2 * left[d - 1] - cnt[d];
            assert(left[d] >= 0 && left[d] <= E);
            dptr[d] = k;
            k += cnt[d];
            base[d] = k + left[d] - 1;
        }
        assert(left[W] == 0);
        for (int j = 0; j <= E; j++)
            sym[dptr[l[j]]++] = j;
        for (Hmax = W; Hmax > 0; Hmax--) {
            H buf[259];
            fill_n(buf, left[Hmax], H{-1, 0});
            sz = 0;
            for (int d = Hmax; d; --d) {
                auto get = [&](int a) -> H {
                    if (a < left[d])
                        return buf[a];
                    int c = sym[base[d] - a];
                    return c == E ? H{-1, 0} : H{0, c};
                };
                for (int i = 0; i < left[d - 1]; i++) {
                    H x = get(2 * i + 1), y = get(2 * i);
                    if (x.to < 0 && y.to < 0) {
                        buf[i] = {-1, 0};
                        continue;
                    }
                    int v = d == 1 ? 0 : x.to < 0 ? y.val : x.val;
                    if (x.to >= 0)
                        x.val = Byte(x.val - v);
                    if (y.to >= 0)
                        y.val = Byte(y.val - v);
                    buf[i] = {intern({x, y}), v};
                }
            }
            if (!sz)
                break;
            assert(buf[0].to == sz);
            bool ok = true;
            for (int u = 0; u < 2; u++) {
                int m = 0;
                fill_n(id[u], sz + 1, -1);
                auto add = [&](int p) {
                    if (p > 0 && id[u][p] < 0) {
                        id[u][p] = m;
                        q[u][m++] = p;
                    }
                };
                add(sz);
                for (int j = 1; j <= sz; j++)
                    add(step(j, u).to);
                n[u] = m;
                ok &= m <= 16;
            }
            if (ok)
                return;
        }
        throw logic_error("no fit");
    }
    // Full book spell at a known start, for any exception.
    pair<int, int> leaf(const Byte *p, int i) const {
        U u;
        memcpy(&u, p + (i >> 3), 8);
        u = __builtin_bswap64(u) << (i & 7);
        for (int d = 1; d <= W; d++) {
            int a = (~u) >> (64 - d);
            if (a >= left[d])
                return {d, int(sym[base[d] - a])};
        }
        throw logic_error("bad code");
    }
};
struct Dictionary {
    U y[128];
    void build(const Machine &m) {
        y[0] = 0;
        for (int z = 1; z < 128; z++) {
            int pending = 0, k = 1, s = m.sz;
            U body = 0;
            for (int j = __builtin_ctz(z) + 1; j < 7; j++) {
                auto [p, v] = m.step(s, (z >> j) & 1);
                if (p < 0) {
                    pending = 0;
                    break;
                }
                pending = Byte(pending + v);
                if (!p) {
                    body |= U(pending) << (8 * k++);
                    pending = 0;
                }
                s = p ? p : m.sz;
            }
            y[z] = body | U(pending) | (U(k) << 56);
        }
    }
};
struct Row {
    X next, mask, v;
    template <int d, bool last> void fuse(const Row &a, const Row &b) {
        X stop = _mm_and_si128(a.next, _mm_set1_epi8(-128));
        next = _mm_or_si128(stop, _mm_shuffle_epi8(b.next, a.next));
        mask = _mm_or_si128(a.mask, _mm_slli_epi16(_mm_shuffle_epi8(b.mask, a.next), d));
        if constexpr (last)
            mask = _mm_or_si128(mask, _mm_and_si128(next, _mm_set1_epi8(-128)));
        X e = _mm_cmpeq_epi8(a.mask, _mm_setzero_si128());
        v = _mm_add_epi8(a.v, _mm_and_si128(e, _mm_shuffle_epi8(b.v, a.next)));
    }
};
template <int d, int w, bool last = false> void join(Row *r, const Row *a, const Row *b) {
    for (int i = 0; i < (2 << d); i++)
        for (int j = 0; j < (1 << w); j++)
            r[(i << w) + j].fuse<d, last>(a[i], b[((i & 1) << w) + j]);
}
struct Packet {
    U z, v;
};
inline X reduce(X a, X b, X c, X d, X e, X f, X g, X h) {
    X i = _mm_unpacklo_epi16(_mm_unpacklo_epi8(a, b), _mm_unpacklo_epi8(c, d));
    X j = _mm_unpacklo_epi16(_mm_unpacklo_epi8(e, f), _mm_unpacklo_epi8(g, h));
    return _mm_unpacklo_epi32(i, j);
}
inline U flip(U x) {
    X a = _mm_cvtsi64_si128(__builtin_bswap64(x));
    X rev = _mm_setr_epi8(0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15);
    X r = _mm_shuffle_epi8(rev, _mm_and_si128(_mm_srli_epi16(a, 4), _mm_set1_epi8(15)));
    X l = _mm_shuffle_epi8(rev, _mm_and_si128(a, _mm_set1_epi8(15)));
    return _mm_cvtsi128_si64(_mm_or_si128(r, _mm_slli_epi16(l, 4)));
}
struct Script {
    alignas(64) Row rows[256];
    Machine m;
    void build(const V &l) {
        m.build(l);
        Row a[4], b[8], c[16], d[32];
        for (int j = 0; j < 4; j++) {
            int x = j >> 1, y = j & 1;
            Byte u[16]{}, w[16]{}, v[16]{};
            for (int i = 0; i < m.n[x]; i++) {
                auto [p, t] = m.step(m.q[x][i], y);
                u[i] = p < 0 ? 128 : p == 0 ? 0 : m.id[y][p];
                w[i] = p == 0;
                v[i] = t;
            }
            memcpy(&a[j].next, u, 16);
            memcpy(&a[j].mask, w, 16);
            memcpy(&a[j].v, v, 16);
        }
        join<1, 1>(b, a, a);
        join<2, 1>(c, b, a);
        join<2, 2>(d, b, b);
        join<3, 4, true>(rows, c, d);
    }
    struct Side {
        X mask, v;
    };
    template <int j> inline Side turn(U u, X &state) const {
        auto &r = rows[Byte(u >> (56 - 7 * j))];
        Side side{_mm_shuffle_epi8(r.mask, state), _mm_shuffle_epi8(r.v, state)};
        state = _mm_shuffle_epi8(r.next, state);
        return side;
    }
    inline U group(U u, X &state, Packet &out) const {
        Side a = turn<0>(u, state), b = turn<1>(u, state), c = turn<2>(u, state),
             d = turn<3>(u, state), e = turn<4>(u, state), f = turn<5>(u, state),
             g = turn<6>(u, state), h = turn<7>(u, state);
        X x = reduce(a.mask, b.mask, c.mask, d.mask, e.mask, f.mask, g.mask, h.mask);
        X v = reduce(a.v, b.v, c.v, d.v, e.v, f.v, g.v, h.v);
        X raw = _mm_cvtsi64_si128(_pdep_u64(flip(u) >> 1, ~fail));
        X t = _mm_and_si128(x, _mm_sub_epi8(_mm_setzero_si128(), x));
        t = _mm_and_si128(t, _mm_set1_epi8(127));
        X z = _mm_and_si128(_mm_sub_epi8(_mm_setzero_si128(), t), _mm_or_si128(t, raw));
        out = {U(_mm_cvtsi128_si64(z)), U(_mm_cvtsi128_si64(v))};
        return _mm_cvtsi128_si64(x);
    }
};

struct Dir {
    int through, words, g, extra;
};
struct Issue {
    int at, words, packets, cuts;
};
__attribute__((noinline)) inline Issue scan(const Byte *base, int i, const Script *books,
                                            const Stretch *runs, int n, Packet *buf,
                                            Dir *path) {
    int words = 0, k = 0, cuts = 0;
    for (int r = 0; r < n; r++) {
        int g = runs[r].book;
        auto &t = books[g];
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
                U result = t.group(__builtin_bswap64(bits) << off, state, buf[k++]);
                m = _pext_u64(result, ~fail);
                U excess = result & fail;
                if (__builtin_expect(excess != 0, 0)) {
                    m = _pext_u64(result & (excess - 1), ~fail);
                    break;
                }
                int cnt = __builtin_popcountll(m);
                if (cnt >= budget)
                    break;
                budget -= cnt;
                back = m;
                i += 56;
                ptr += 7;
            }
            int cnt = __builtin_popcountll(m);
            if (cnt >= budget) {
                path[cuts++] = {k, words, g, -1};
                i += selected(m, budget);
                break;
            }
            budget -= cnt;
            i += m ? 64 - __builtin_clzll(m) : back ? 8 - __builtin_clzll(back) : 0;
            auto [d, v] = t.m.leaf(base, i);
            path[cuts++] = {k, words - budget, g, v};
            i += d;
            budget--;
            if (v == t.m.E)
                return {i, words - budget, k, cuts};
            if (!budget)
                break;
        }
    }
    throw logic_error("no end");
}
template <class T> inline void push(T *&out, U y, int v, int &pending) {
    int h = Byte(pending + v);
    U vals = (y & ~U(255)) | unsigned(h);
    if constexpr (sizeof(T) == 1)
        memcpy(out, &vals, 8);
    else
        _mm_storeu_si128((X *)out, _mm_cvtepu8_epi16(_mm_cvtsi64_si128(vals)));
    int n = y >> 56;
    pending = Byte(y) | (n ? 0 : h);
    out += n;
}
template <class T>
__attribute__((noinline)) int spell(const Packet *buf, const Dir *path, int cuts, const Dictionary *dict,
                                    T *target) {
    int k = 0;
    T *p = target;
    for (int q = 0; q < cuts; q++) {
        auto [through, words, g, v] = path[q];
        auto &t = dict[g];
        int pending = 0;
        for (; k < through; k++) {
            auto [z, a] = buf[k];
#pragma GCC unroll 8
            for (int j = 0; j < 8; j++) {
                U y = t.y[Byte(z >> (8 * j))];
                push(p, y, Byte(a >> (8 * j)), pending);
            }
        }
        assert(p >= target + words && p <= target + words + 56);
        p = target + words;
        if (v >= 0)
            *p++ = v;
    }
    return p - target;
}
} // namespace piece
