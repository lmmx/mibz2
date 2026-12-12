#pragma once
#include "../choices/roulette.hpp"
#include "../choices/circulation.hpp"
namespace ladder {
using roulette::Binary;
using roulette::Tape;
using roulette::U;
using roulette::V;
using VV = vector<V>;
constexpr int nc = 7, alpha = 3 * nc, len = 13;
struct Code {
    int x[alpha]{}, z[alpha][len - 1]{};
    U packed[nc][16]{};
    int groups = 0;
    Code() {
        map<string, int> names;
        string all[alpha];
        for (int i = 0; i < alpha; i++) {
            string a = "001";
            for (int j = 4; j >= 0; j--) {
                a += char(48 + ((i >> j) & 1));
                a += '1';
            }
            all[i] = a;
            assert(int(a.size()) == len);
            for (int j = 0; j < len; j++) {
                x[i] = 2 * x[i] + a[j] - '0';
                if (j)
                    names[a.substr(j)] = 0;
            }
        }
        for (auto &[_, i] : names)
            i = groups++;
        for (int c = 0; c < nc; c++)
            for (int q = 0; q < 16; q++)
                for (int j = 0; j < 4; j++)
                    packed[c][q] |= U(x[3 * c + ((q >> j) & 1)]) << (j * len);
        for (int i = 0; i < alpha; i++)
            for (int j = 1; j < len; j++)
                z[i][j - 1] = names.at(all[i].substr(len - j));
    }
};
inline const Code alphabet;
struct Layers {
    int k, d, m, h, b, H, n;
    array<int, nc> depth, base;
    int primary = 0;
    V start;
    struct Node {
        int t, x;
        string key;
    };
    vector<Node> names;
    explicit Layers(int k)
        : k(k), d(bit_width(unsigned(k)) - 1), m(1 << k), h(1 << d), b(m / h),
          H(h + 4 * k - 2 * d + nc), n(m * H * len), depth{h, k - d, k - d, 1, k - 1, k - 1, 1},
          start(h, -1) {
        assert(8 <= k && k <= 19);
        for (int t = 0; t <= h; t++)
            for (int j = t - 1; j >= (t < h ? -1 : 0); j--) {
                int x = j < 0 ? 0 : 1 << j;
                string name;
                for (int i = t - 1; i >= 0; i--)
                    name += char('0' + ((x >> i) & 1));
                names.push_back({t, x, name + '2'});
            }
        sort(names.begin(), names.end(), [](auto &a, auto &c) { return a.key < c.key; });
        int p = 0;
        for (auto &a : names) {
            if (!a.x)
                start[a.t] = p;
            p += a.x ? b : b * (h - a.t);
        }
        assert(p == m * (h + 1));
        primary = start[0];
        for (int i = 0, j = 0; i < nc; j += depth[i++] + 1)
            base[i] = j;
    }
    static int mirror(int x, int k) {
        unsigned v = __builtin_bswap32(x);
        v = ((v & 0x55555555u) << 1) | ((v >> 1) & 0x55555555u);
        v = ((v & 0x33333333u) << 2) | ((v >> 2) & 0x33333333u);
        v = ((v & 0x0f0f0f0fu) << 4) | ((v >> 4) & 0x0f0f0f0fu);
        return v >> (32 - k);
    }
    template <class F> void build(const V &sw, F send) const {
        assert(int(sw.size()) == m / 2);
        auto sep = [&](int c) { return ((c + 1) % nc) * 3 + 2; };
        for (auto q : names) {
            int t = q.t;
            if (t == h) {
                send(t, sep(0), b);
                continue;
            }
            if (q.x) {
                send(t, 0, b);
                continue;
            }
            for (int j = 0; j < b; j++) {
                int a = (t & 1) ? 0 : sw[(j * h + t) / 2];
                send(t, 0, a);
                send(t, 1, 1);
                send(t, 0, h - t - a - 1);
            }
        }
        for (int c = 1; c < nc; c++) {
            int p = base[c], leaf = 0;
            auto descend = [&](auto &&self, int i) -> void {
                if (i == depth[c]) {
                    int z = m >> i;
                    if (c == 6)
                        z = leaf++ ? m - 1 : 1;
                    send(p + i, sep(c), z);
                    return;
                }
                self(self, i + 1);
                self(self, i + 1);
                auto add = [&](int bit, int z) { send(p + i, 3 * c + bit, z); };
                if (c == 3) {
                    for (int v : sw) {
                        add(v, 1);
                        add(1 - v, 1);
                    }
                } else if (c == 6) {
                    add(1, m - 1);
                    add(0, 1);
                } else {
                    int r = c == 1 ? h : c == 4 ? 2 : 1;
                    int s = (m >> i) / (2 * r);
                    for (int j = 0; j < r; j++) {
                        add(0, s);
                        add(1, s);
                    }
                }
            };
            descend(descend, 0);
        }
    }
    Binary column(const V &sw, int *count = nullptr, VV *phases = nullptr) const {
        vector<Tape> suf(alphabet.groups);
        int total = 0, r = 0, last = -1;
        if (phases)
            phases->resize(H);
        build(sw, [&](int phase, int c, int width) {
            if (!width)
                return;
            assert(width > 0);
            total += width;
            r += c != last;
            last = c;
            if (phases)
                (*phases)[phase].insert((*phases)[phase].end(), width, c);
            for (int v = 1; v < len; v++)
                suf[alphabet.z[c][v - 1]].run((alphabet.x[c] >> v) & 1, width);
        });
        assert(total == H * m);
        if (count)
            *count = r;
        if (phases)
            for (auto &z : *phases)
                assert(int(z.size()) == m);
        Binary answer{primary, {}};
        answer.col.run(1, total);
        for (auto &v : suf)
            answer.col.append(v);
        assert(answer.col.n == n);
        return answer;
    }
    template <class Get> V unpack(Get get, long long *words = nullptr) const {
        V answer(m, -1);
        Tape live;
        live.run(1, m);
        for (int t = 0; t < h; t++) {
            int pos = 0, removed = 0;
            for (int j = 0; j < live.words(); j++) {
                U u = live.b[j];
                int cnt = popcount(u);
                U death = circulation::put(get(t, pos, cnt), u);
                live.b[j] ^= death;
                for (U e = death; e; e &= e - 1) {
                    answer[j * 64 + countr_zero(e)] = t;
                    removed++;
                }
                pos += cnt;
                if (words)
                    (*words)++;
            }
            if (removed != b)
                return {};
            assert(pos == (h - t) * b);
        }
        return answer;
    }
    V recognize(const Binary &z, long long *words = nullptr) const {
        if (z.col.n != n || z.p != primary)
            return {};
        int low = n - z.col.ones();
        if (low + H * m > n)
            return {};
        V a = unpack([&](int t, int p, int r) { return z.col.first(low + start[t] + p, r); },
                     words);
        if (a.empty())
            return {};
        V sw;
        for (int i = 0; i < m; i += 2) {
            int s = a[i] ^ (i % h);
            if (s < 0 || s > 1 || (a[i + 1] ^ ((i + 1) % h)) != s)
                return {};
            sw.push_back(s);
        }
        if (column(sw).col.b != z.col.b)
            return {};
        return a;
    }
    Tape emit(const V &a) const {
        assert(int(a.size()) == m);
        Tape x;
        for (int i = 0; i < m; i++) {
            auto send = [&](int c, int y, int q) {
                for (int u = 0; u < q; u += 4)
                    x.push(alphabet.packed[c][(y >> u) & 15], len * min(4, q - u));
                x.push(alphabet.x[((c + 1) % nc) * 3 + 2], len);
            };
            int j = i / h, v = i / 2;
            send(0, 1 << a[i], h);
            send(1, mirror(j, k - d), k - d);
            send(2, j, k - d);
            send(3, i & 1, 1);
            send(4, mirror(v, k - 1), k - 1);
            send(5, v, k - 1);
            send(6, int(i + 1 < m), 1);
        }
        assert(x.n == n);
        return x;
    }
};
inline int runs(const Tape &t) {
    int r = 1;
    for (int i = 0; i < t.n - 1; i += 64) {
        int k = min(64, t.n - 1 - i);
        r += popcount(t.first(i, k) ^ t.first(i + 1, k));
    }
    return r;
}
} // namespace ladder
