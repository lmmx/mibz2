#pragma once
#include "history_index.hpp"
namespace unary {
using namespace history;
struct Bits {
    int len = 0;
    vector<U> x;
    explicit Bits(int n = 0) : len(n), x((n + 63) / 64) {}
    U get(int i) const {
        int u = i / 64, v = i % 64;
        if (u >= int(x.size()))
            return 0;
        return (x[u] >> v) | (u + 1 < int(x.size()) ? rise(x[u + 1], 64 - v) : 0);
    }
    void put(int i, U v, int n) {
        assert(i >= 0 && n >= 0 && n <= 64 && i + n <= len);
        if (!n)
            return;
        int u = i / 64, d = i % 64;
        v &= low(n);
        x[u] |= v << d;
        if (d + n > 64)
            x[u + 1] |= v >> (64 - d);
    }
    int select(bool one, int r) const {
        assert(r >= 0);
        for (int i = 0; i < int(x.size()); i++) {
            U a = one ? x[i] : ~x[i] & low(min(64, len - 64 * i));
            int d = popcount(a);
            if (r < d)
                return 64 * i + pick(a, r);
            r -= d;
        }
        abort();
    }
    int prefix(int cells) const { return cells ? select(false, cells - 1) + 1 - cells : 0; }
    void copy(int i, const Bits &v) {
        for (int j = 0; j < v.len; j += 64)
            put(i + j, v.get(j), min(64, v.len - j));
    }
};
// Sequential two-tape maps. Mode 0 adds counts, mode 1 marks occurrences
// belonging to a prefix. Phase 1 consumes the second stream alone.
template <int P = 5> struct Transducer {
    static_assert(P > 0 && P <= 7);
    static constexpr int N = 1 << P;
    struct Code {
        uint16_t z;
        uint8_t a, b, k, t;
    };
    Code v[2][2][N][N];
    Transducer() {
        for (int op : {0, 1})
            for (int turn : {0, 1})
                for (int x = 0; x < N; x++)
                    for (int y = 0; y < N; y++) {
                        auto &z = v[op][turn][x][y];
                        z = {0, 0, 0, 0, uint8_t(turn)};
                        while (z.a < P && z.b < P) {
                            bool a = (x >> z.a) & 1, b = (y >> z.b) & 1;
                            if (!z.t) {
                                z.a++;
                                if (!a) {
                                    z.t = 1;
                                    continue;
                                }
                                if (op) {
                                    if (!b) {
                                        z.t = 2;
                                        break;
                                    }
                                    z.b++;
                                }
                                z.z |= bit(z.k++);
                            } else {
                                z.b++;
                                if (!op) {
                                    z.z |= int(b) << z.k++;
                                } else if (b)
                                    z.k++;
                                if (!b)
                                    z.t = 0;
                            }
                        }
                    }
    }
    Bits run(bool mask, const Bits &x, const Bits &y, int S) const {
        Bits out(mask ? y.len - S : x.len + y.len - S);
        int a = 0, b = 0, i = 0, t = 0;
        while (b < y.len) {
            auto p = v[mask][t][x.get(a) & (N - 1)][y.get(b) & (N - 1)];
            assert(p.t < 2 && (p.a == P || p.b == P));
            int q = min(int(p.k), out.len - i);
            out.put(i, p.z, q);
            i += q;
            a += p.a;
            b += p.b;
            t = p.t;
        }
        assert(a >= x.len && i == out.len);
        return out;
    }
};
// Interleave complete cells, using parity of the number of earlier zeroes.
template <int P = 8> struct Parity {
    static constexpr int N = 1 << P;
    struct Code {
        uint16_t a, b;
        int x, y, t;
    };
    Code v[2][N];
    Parity() {
        for (int i : {0, 1})
            for (int j = 0; j < N; j++) {
                auto &c = v[i][j];
                c = {0, 0, 0, 0, i};
                for (int k = 0; k < P; k++) {
                    int b = (j >> k) & 1;
                    if (c.t)
                        c.b |= b << c.y++;
                    else
                        c.a |= b << c.x++;
                    c.t ^= b ^ 1;
                }
            }
    }
    Bits advance(const Bits &a) const {
        Bits z(a.len), y(a.len);
        int i = 0, j = 0, t = 0, p = 0;
        for (; p + P <= a.len; p += P) {
            auto c = v[t][a.get(p) & (N - 1)];
            z.put(i, c.a, c.x);
            i += c.x;
            y.put(j, c.b, c.y);
            j += c.y;
            t = c.t;
        }
        for (; p < a.len; p++) {
            bool b = a.get(p) & 1;
            if (t)
                y.put(j++, b, 1);
            else
                z.put(i++, b, 1);
            t ^= !b;
        }
        assert(i + j == a.len && !t);
        y.len = j;
        z.copy(i, y);
        return z;
    }
};
inline const Transducer<> mapping;
inline const Parity<> parity;
struct Frame {
    vector<Bits> prefix;
    vector<int> tags;
    Frame(span<const Byte> a, int S, int W, int K) : tags(a.size()) {
        prefix.emplace_back(S);
        for (int i = 0; i < int(a.size()); i += K) {
            int k = min(K, int(a.size()) - i);
            // The histogram would be a single lookup on a short key.
            vector<int> freq(S);
            for (int j = 0; j < k; j++)
                freq[a[i + j]]++;
            int d = 0;
            Bits local(S + k);
            for (int h : freq) {
                local.put(d, low(h), h);
                d += h + 1;
            }
            prefix.push_back(mapping.run(false, prefix.back(), local, S));
        }
        Tags t(W, W / K);
        Bits last(a.size());
        for (int j = 1; j < int(prefix.size()); j++) {
            auto part = mapping.run(true, prefix[j], prefix.back(), S);
            for (int i = 0; i < int(part.x.size()); i++) {
                assert(!(last.x[i] & ~part.x[i]));
                U add = last.x[i] ^ part.x[i];
                t.groups[j - 1].a[i] = add;
                t.groups.back().a[i] ^= add;
            }
            last = move(part);
        }
        t.finish(tags);
    }
};
// The reference stores explicit directory entries on the long unary stream.
struct Index {
    int S, W, K, n, F;
    vector<Byte> a;
    vector<Frame> frames;
    Bits global;
    vector<int> starts, group;
    Index(span<const Byte> v, int s, int w, int k)
        : S(s), W(w), K(k), n(v.size()), F((n + W - 1) / W), a(v.begin(), v.end()),
          global(n + F * S) {
        assert(1 <= K && K <= 64 && K <= W && W % K == 0 && has_single_bit(unsigned(S)) &&
               S <= 256);
        int p = 0;
        for (int j = 0; j < n; j += W) {
            auto &f = frames.emplace_back(v.subspan(j, min(n - j, W)), S, W, K);
            global.copy(p, f.prefix.back());
            p += f.prefix.back().len;
        }
        assert(global.len == p);
        for (int j = 1; j < S; j *= 2)
            global = parity.advance(global);
        starts.push_back(0);
        for (int q = 0; q < p; q++)
            if (global.get(q) & 1)
                group.push_back(starts.size() - 1);
            else
                starts.push_back(group.size());
        assert(int(starts.size()) == S * F + 1 && int(group.size()) == n);
    }
    int first(int c) const { return starts[c * F]; }
    int before(int x, int c) const {
        if (x == n)
            return first(c + 1);
        int f = x / W, j = x % W / K;
        auto &p = frames[f].prefix[j];
        return starts[c * F + f] + p.prefix(c + 1) - p.prefix(c) +
               count(a.begin() + f * W + j * K, a.begin() + x, c);
    }
    int rank(int x, int c) const { return before(x, c) - first(c); }
    int forward(int x) const { return before(x, a[x]); }
    int back(int y) const {
        int g = group[y], c = g / F, f = g % F, r = y - starts[g];
        auto &z = frames[f];
        int idx = z.prefix.back().prefix(c) + r;
        int j = z.tags.at(idx);
        const auto &p = z.prefix[j];
        r -= p.prefix(c + 1) - p.prefix(c);
        assert(r >= 0);
        int i = f * W + K * j;
        for (int h = i; h < min(n, i + K); h++)
            if (a[h] == c && r-- == 0)
                return h;
        abort();
    }
    int select(int c, int r) const { return back(first(c) + r); }
};
} // namespace unary
