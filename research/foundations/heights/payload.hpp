#pragma once
#include "height.hpp"

namespace valley {

template <int T, class U>
closed::Reel form(const mono::Order &o, int p, const Scheme &s, const vector<U> &literal) {
    int r = s.r;
    closed::Reel a;
    a.n = s.n;
    a.k = T;
    struct Place {
        int id = -1, offset = 0;
    };
    vector<Place> pos(r);
    vector<Byte> start(r);
    start[p] = 1;
    int groups = 1;
    for (int i = 0; i < r; i++)
        if (s.b[i] > T && s.C[i] != p) {
            start[s.C[i]] = 1;
            groups++;
        }
    a.a.reserve(groups);
    vector<int> last;
    for (int i = 0; i < r; i++)
        if (start[i]) {
            int id = a.a.size(), j = i;
            if (i == p)
                a.first = id;
            int u = a.raw.size();
            while (true) {
                assert(pos[j].id < 0);
                pos[j] = {id, int(a.raw.size()) - u};
                a.raw.push_back(o.a[j].label - 1);
                int w = s.b[j] - 1;
                if (w >= T)
                    break;
                if (w > 0) {
                    if constexpr (T == 1)
                        abort();
                    auto n = a.raw.size();
                    a.raw.resize(n + w);
                    memcpy(a.raw.data() + n, &literal[j], w);
                }
                if (s.C[j] == p)
                    break;
                j = s.C[j];
            }
            last.push_back(j);
            a.a.push_back({uint64_t(u), 0});
        }
    for (int i = 0; i < groups; i++) {
        int j = last[i], w = s.b[j] - 1;
        auto &x = a.a[i];
        x.data = closed::Record::fields(x.begin(), pos[s.C[j]].id, w < T ? 0 : w);
        if (w >= T) {
            auto h = s.best[j];
            auto z = pos[h.mark];
            x.give(z.id, z.offset + 1 - h.step);
        }
    }
    return a;
}

} // namespace valley

// Carry arbitrary signed pieces using the cyclic shift action on T bytes.
// Only extract when geometry proves the length and a short positive word.
namespace lamp {
using namespace plateau;
template <int T> struct Element {
    static_assert(T == 8 || T == 16);
    using U = conditional_t<T == 8, uint64_t, __uint128_t>;
    U x = 0;
    int n = 0;
    static U shift(U u, int k) {
        unsigned a = (unsigned(k) & (T - 1)) * 8;
        return (u << a) | (u >> ((-a) & (T * 8 - 1)));
    }
    Element operator*(Element b) const { return {x ^ shift(b.x, n), n + b.n}; }
    Element inv() const { return {shift(x, -n), -n}; }
    Element power(int k) const {
        assert(k >= 0);
        int e = k % (2 * T);
        Element z{}, d = *this;
        for (; e; e >>= 1) {
            if (e & 1)
                z = z * d;
            d = d * d;
        }
        z.n = k * n;
        return z;
    }
};
struct Count {
    long long potentials = 0, late = 0, all = 0, shortGaps = 0, cancelled = 0;
    int most = 0;
};
template <int T> struct Word {
    using G = Element<T>;
    using U = typename G::U;
    const mono::Order &o;
    vector<U> F, B, stem, literal, f, b, s;
    Count stats;
    explicit Word(const mono::Order &o)
        : o(o), F(o.a.size()), B(F.size()), stem(F.size()), literal(F.size()) {
        for (int i = 0; i < int(F.size()); i++)
            F[i] = letter(i).x;
    }
    G letter(int i) const { return {U(o.a[i].label - 1), 1}; }
    void operator()(const Layer &g) {
        if (!stats.potentials)
            for (int j : g.B.order)
                B[j] = F[g.B.a[j].to];
    }
    void close(const Layer &g, int i) {
        auto u = g.v[i];
        int n = g.F.a[i].len;
        int d = n - u.span - 1;
        if (d > 0 && d < T) {
            G x = (G{stem[i], u.span} * letter(u.tail)).inv() * G{F[i], n};
            assert(x.n == d && !(x.x >> (8 * d)));
            literal[u.tail] = x.x;
            stats.shortGaps++;
            stats.cancelled += u.span + 1;
        }
    }

    void prepare(const Layer &g, const Layer &h, const Board &board, vector<U> &ff,
                 vector<U> &bb) {
        int q = h.n;
        f.assign(q, 0);
        b.assign(q, 0);
        s.resize(q);
        ff.resize(q);
        bb.resize(q);
        vector<G> prefix(g.n);
        // All representatives in a chain share the same origin. P[j] spells
        // up to the member j from there. Its inverse may have huge magnitude.
        int k = 0;
        for (int i = 0; i < g.n; i++)
            if (g.B.a[i].w) {
                int j = i;
                while (!g.F.a[j].rise) {
                    auto e = g.F.a[j];
                    prefix[e.to] = prefix[j] * G{F[j], e.len};
                    j = e.to;
                }
                auto z = prefix[j] * G{stem[j], g.v[j].span};
                assert(z.n == h.v[k].span);
                s[k++] = z.x;
            }
        assert(k == q);
        k = 0;
        for (int i = 0; i < g.n; i++)
            if (g.B.a[i].w) {
                int j = i;
                while (!g.F.a[j].rise)
                    j = g.F.a[j].to;
                auto d = g.F.a[j], e = g.B.a[i];
                auto y = prefix[j] * G{F[j], d.len} * prefix[d.to].inv();
                auto z = prefix[e.to] * G{B[i], e.len};
                assert(y.n == board.F[k].len && z.n == board.B[k].len);
                ff[k] = y.x;
                bb[k] = z.x;
                k++;
            }
    }

    void advance() {
        F.swap(f);
        B.swap(b);
        stem.swap(s);
    }
};

} // namespace lamp

namespace direct {
using namespace zeros;
template <int T> struct Word : lamp::Word<T> {
    using G = lamp::Element<T>;
    using U = typename G::U;
    using lamp::Word<T>::Word;
    using lamp::Word<T>::stats;
    vector<U> up, down;
    void before(const Layer &g, const Layer &h, const Board &board) {
        this->prepare(g, h, board, up, down);
    }
    // In place. Retain the link at the cut as the one exceptional value.
    G A(const Tree &t, int i) const {
        return {t.root[i] == i ? U(0) : (t.back ? down : up)[i], t.coord[i].t};
    }
    void enter(const Tree &t, int i, int c) {
        stats.potentials++;
        if (i == c)
            return;
        auto &x = (t.back ? down : up)[i];
        auto e = t.edge[i];
        auto b = A(t, e.to);
        G z = t.back ? b * G{x, e.len} : G{x, e.len} * b;
        assert(z.n == t.coord[i].t);
        x = z.x;
    }
    G startAt(const Tree &t, Pin x, int v) {
        stats.all++;
        auto a = A(t, x.i);
        if (x.laps) {
            int c = t.root[v];
            auto e = t.edge[c];
            G b = A(t, e.to), y = {(t.back ? down : up)[c], e.len};
            G z = (t.back ? b * y : y * b).power(x.laps);
            a = t.back ? z * a : a * z;
            stats.late++;
            stats.most = max(stats.most, x.laps);
        }
        return a;
    }
    void arc(const Tree &F, const Tree &B, int k, Pin x, Pin y, int L, int len) {
        int v = F.g.B[k].to;
        auto z = startAt(F, x, v) * (A(B, v) * A(F, v)).inv() * startAt(B, y, v);
        assert(z.n == len);
        (L ? this->b[y.i] : this->f[x.i]) = z.x;
    }
};
template <int T> closed::Reel acquire(const mono::Order &o, int p, lamp::Count *out = nullptr) {
    if constexpr (T == 1) {
        zeros::Sweep s(o);
        return valley::form<T>(o, p, s, vector<Byte>{});
    } else {
        Word<T> f(o);
        zeros::Sweep s(o, f);
        if (out)
            *out = f.stats;
        return valley::form<T>(o, p, s, f.literal);
    }
}
} // namespace direct
