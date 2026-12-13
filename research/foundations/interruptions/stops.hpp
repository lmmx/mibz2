#pragma once
#include "../choices/roulette.hpp"
namespace stops {
using namespace roulette;
struct Counts {
    long long asks = 0, bands = 0, base = 0, expanded = 0, lookups = 0, words = 0, spans = 0,
              copies = 0;
};
// A piece ends as soon as one input reaches P. The phase is zero
// for reading a new decision and 1+b for finishing a child-b cell.
struct Transducer {
    static constexpr int P = 4, K = 1 << P;
    struct Chunk {
        uint16_t cell = 0, flag = 0, choice = 0;
        uint8_t nc = 0, np = 0, j = 0, x = 0, y = 0, state = 0;
    };
    vector<Chunk> a;
    Transducer() : a(3 * K * K * K * K) {
        for (int st = 0; st < 3; st++)
            for (int i = 0; i < K * K * K * K; i++) {
                Chunk &s = a[i + st * K * K * K * K];
                s.state = st;
                unsigned u = i & (K - 1), t = (i >> P) & (K - 1), x = (i >> (2 * P)) & (K - 1),
                         y = i >> (3 * P);
                while (s.j < P && s.x < P && s.y < P) {
                    if (!s.state) {
                        if ((t >> s.j) & 1) {
                            s.cell |= 1u << s.nc;
                            s.flag |= 1u << s.nc++;
                        }
                        s.state = 1 + ((u >> s.j++) & 1);
                    } else {
                        bool b = s.state == 2;
                        int t = (b ? (y >> s.y++) : (x >> s.x++)) & 1;
                        s.choice |= int(b) << s.np++;
                        s.cell |= t << s.nc++;
                        if (!t)
                            s.state = 0;
                    }
                }
            }
    }
    int piece(const Tape &t, int start) const {
        if (start >= t.n)
            return 0;
        return t.first(start, min(P, t.n - start));
    }
    Tape lift(const Tape &split, const Tape &marks, const Tape &x, const Tape &y, Tape &flag,
              Tape &choice, Counts &w) const {
        int j = 0, l = 0, r = 0, st = 0;
        int z = x.n + y.n, n = z + marks.ones();
        Tape u;
        assert(split.n == marks.n && !flag.n && !choice.n);
        while (u.n < n) {
            int idx = piece(split, j) +
                      K * (piece(marks, j) + K * (piece(x, l) + K * (piece(y, r) + K * st)));
            auto h = a[idx];
            w.lookups++;
            int k = min<int>(n - u.n, h.nc);
            u.push(h.cell, k);
            flag.push(h.flag, k);
            choice.push(h.choice, min<int>(z - choice.n, h.np));
            l += h.x;
            r += h.y;
            j += h.j;
            st = h.state;
        }
        assert(u.n == n && flag.n == n && choice.n == z && j >= split.n && l >= x.n &&
               r >= y.n);
        return u;
    }
    // Each zero emits 0, each one 10 (low bits first).
    Tape leaf(const Tape &x, Counts &w) const {
        Tape t;
        for (int j = 0; j < x.n; j += 32) {
            int k = min(32, x.n - j);
            U a = x.first(j, k);
            w.words++;
            // A fixed small table instead of an instruction per occurrence.
            static const auto cells = []() {
                array<uint16_t, 256> b{};
                for (int i = 0; i < 256; i++) {
                    int k = 0;
                    for (int j = 0; j < 8; j++) {
                        int u = (i >> j) & 1;
                        b[i] |= u << k;
                        k += u + 1;
                    }
                }
                return b;
            }();
            for (int i = 0; i < k; i += 8) {
                U b = (a >> i) & 255;
                t.push(cells[b], min(8, k - i) + popcount(b));
            }
        }
        return t;
    }
};
inline const Transducer compiler;
struct Questions {
    vector<Tape> flag;
    vector<V> who;
    int n;
    Questions(const Tree &t, const vector<pair<int, int>> &q)
        : flag(t.cnt.size()), who(t.cnt.size()), n(q.size()) {
        vector<V> r(t.cnt.size());
        for (int u = 1; u < int(t.cnt.size()); u++) {
            auto &z = flag[u];
            z.n = t.cnt[u];
            z.b = measure::blank(z.n);
        }
        for (auto [u, k] : q) {
            assert(u > 0 && u < int(t.cnt.size()) && k >= 0 && k < t.cnt[u]);
            assert(!flag[u].bit(k));
            measure::mark(flag[u].b, k);
        }
        for (int u = 1; u < int(t.cnt.size()); u++) {
            int y = 0;
            for (U a : flag[u].b) {
                r[u].push_back(y);
                y += popcount(a);
            }
            who[u].resize(y, -1);
        }
        for (int i = 0; i < n; i++) {
            auto [u, k] = q[i];
            int s = r[u][k / 64] + popcount(flag[u].b[k / 64] & low(k % 64));
            assert(who[u][s] < 0);
            who[u][s] = i;
        }
    }
};
struct Band {
    int h, d, root;
    Tree t;
    V bases;
    vector<Tape> flag;
    vector<V> who;
    Band(const Tree &a, const Questions &q, int from, int len)
        : h(from), d(len), root(1 << h), t(len, a.r), bases(2 << h), flag(2 << len),
          who(2 << len) {
        // Combine all trees entering the band, preserving root order.
        t.cnt[1] = 0;
        for (int s = root; s < 2 * root; s++) {
            bases[s] = t.cnt[1];
            for (int e = 0; e <= d; e++) {
                for (int j = 0; j < (1 << e); j++) {
                    int u = (1 << e) + j, k = (s << e) + j;
                    t.cnt[u] += a.cnt[k];
                    if (e < d)
                        t.a[u].append(a.a[k]);
                    if (e < d || h + d == a.h) {
                        flag[u].append(q.flag[k]);
                        who[u].insert(who[u].end(), q.who[k].begin(), q.who[k].end());
                    } else
                        flag[u].run(0, a.cnt[k]);
                }
            }
        }
    }
    Tree build(Counts &w) const {
        int z = t.r;
        for (auto &a : who)
            z += a.size();
        Tree ext(2 * d + 1, z);
        auto visit = [&](auto &&self, int u, int v) -> Tape {
            if (u >= (1 << d)) {
                auto y = compiler.leaf(flag[u], w);
                ext.a[v] = y;
                return y;
            }
            auto a = self(self, u * 2, v * 4), b = self(self, u * 2 + 1, v * 4 + 1);
            return compiler.lift(t.a[u], flag[u], a, b, ext.a[v], ext.a[v * 2], w);
        };
        auto u = visit(visit, 1, 1);
        assert(u.n == z);
        w.bands++;
        w.base += int64_t(d) * t.r;
        w.expanded += int64_t(ext.h) * z;
        w.copies += z - t.r;
        for (int j = 1; j < (1 << ext.h); j++) {
            auto &a = ext.a[j];
            if (!a.n)
                a.run(0, ext.cnt[j]);
            assert(a.n == ext.cnt[j]);
            int k = a.ones();
            ext.cnt[j * 2 + 1] = k;
            ext.cnt[j * 2] = a.n - k;
        }
        return ext;
    }
    // This is the ONLY full wavelet decoder call in the short-band test.
    // The ordinary scalar decoder is used here; no packed-linear time claim.
    V decode(Counts &w, V &answers, const V &origin) const {
        auto z = build(w);
        auto b = z.direct();
        V seen(who.size()), out;
        for (int v : b) {
            int path = int(measure::extract(v, 0xaaaaaaaaU));
            unsigned stops = v & 0x55555555U;
            if (!stops)
                out.push_back(path);
            else {
                assert(has_single_bit(stops));
                int j = countr_zero(stops) / 2;
                int u = (1 << (d - j)) + (path >> j);
                int t = seen[u]++;
                assert(t < int(who[u].size()));
                int k = who[u][t];
                assert(answers[k] == -1);
                answers[k] = origin.at(out.size());
            }
        }
        for (int u = 1; u < (2 << d); u++)
            assert(seen[u] == int(who[u].size()));
        assert(int(out.size()) == t.r);
        return out;
    }
};
struct Answer {
    V word, root;
};
inline Answer recover(const Tree &t, const vector<pair<int, int>> &q, int span, Counts &w) {
    assert(1 <= span && span <= 9);
    Questions marks(t, q);
    w.asks += q.size();
    Answer z{V(t.r), V(q.size(), -1)};
    for (int h = 0;;) {
        int d = min(t.h - h, span);
        Band b(t, marks, h, d);
        V cur = b.bases, u(t.r, -1);
        for (int i = 0; i < t.r; i++) {
            int j = cur[b.root + z.word[i]]++;
            assert(j < t.r && u[j] == -1);
            u[j] = i;
        }
        auto part = b.decode(w, z.root, u);
        for (int i = 0; i < t.r; i++)
            z.word[u[i]] = (z.word[u[i]] << d) + part[i];
        h += d;
        if (h == t.h)
            break;
    }
    for (int i : z.root)
        assert(i >= 0 && i < t.r);
    return z;
}
} // namespace stops
